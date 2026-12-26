/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Local network access: a page needs permission to reach a more private place than its own.
//! <https://wicg.github.io/local-network-access/>

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use embedder_traits::AllowOrDeny;
use net_traits::NetworkError;
use net_traits::policy_container::{IpAddressSpace, RequestPolicyContainer};
use net_traits::request::{Destination, Origin, Request, RequestMode};
use parking_lot::RwLock;
use rustc_hash::FxHashMap;
use servo_config::pref;
use servo_url::{Host, ImmutableOrigin, ServoUrl};
use tokio::net::lookup_host;

use crate::embedder::NetToEmbedderMsg;
use crate::hosts::replace_host;
use crate::http_loader::HttpState;

/// <https://wicg.github.io/local-network-access/#determine-the-ip-address-space>
pub(crate) fn space_of_address(address: SocketAddr) -> IpAddressSpace {
    // Tests have only this computer, so a pref can give an address another space.
    let overrides = pref!(network_address_spaces_for_tests);
    for entry in overrides.split(',').filter(|entry| !entry.is_empty()) {
        if let Some((tested, space)) = entry.split_once('=') &&
            tested.trim().parse() == Ok(address)
        {
            match space.trim() {
                "public" => return IpAddressSpace::Public,
                "local" => return IpAddressSpace::Local,
                _ => {},
            }
        }
    }
    match address.ip() {
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => space_of_ip(ip.into()),
            None => space_of_ip(ip.into()),
        },
        ip => space_of_ip(ip),
    }
}

fn space_of_ip(ip: IpAddr) -> IpAddressSpace {
    let (loopback, local) = match ip {
        IpAddr::V4(ip) => {
            let [first, second, ..] = ip.octets();
            (
                // The system sends 0.0.0.0 to this computer.
                first == 127 || first == 0,
                ip.is_private() ||
                    ip.is_link_local() ||
                    ip.is_broadcast() ||
                    (first == 100 && second & 0xc0 == 64),
            )
        },
        IpAddr::V6(ip) => (
            ip.is_loopback() || ip.is_unspecified(),
            ip.is_unique_local() ||
                ip.is_unicast_link_local() ||
                ip.segments()[0] & 0xffc0 == 0xfec0,
        ),
    };
    if loopback {
        IpAddressSpace::Loopback
    } else if local {
        IpAddressSpace::Local
    } else {
        IpAddressSpace::Public
    }
}

/// The space that the address itself tells, without a question to the name server.
fn space_of_literal(host: &str, port: u16) -> Option<IpAddressSpace> {
    match Host::parse(host).ok()? {
        Host::Ipv4(ip) => Some(space_of_address((ip, port).into())),
        Host::Ipv6(ip) => Some(space_of_address((ip, port).into())),
        Host::Domain(name) => {
            let name = name.trim_end_matches('.');
            (name == "localhost" || name.ends_with(".localhost"))
                .then(|| space_of_address(([127, 0, 0, 1], port).into()))
        },
    }
}

/// The computer can move to another network, so a name is looked up again after this time.
const LOOKUP_HOLDS: Duration = Duration::from_secs(60);

/// Where each host was reached in this run.
#[derive(Default)]
pub struct AddressSpaces(RwLock<FxHashMap<(String, u16), Reached>>);

#[derive(Clone, Copy)]
struct Reached {
    now: IpAddressSpace,
    since: Instant,
    /// A host that was public once stays public as the source of a request, because its owner can
    /// point the name to a private address later.
    most_public: IpAddressSpace,
}

impl AddressSpaces {
    fn record(&self, host: &str, port: u16, space: IpAddressSpace) {
        self.0
            .write()
            .entry((host.to_owned(), port))
            .and_modify(|reached| {
                reached.now = space;
                reached.since = Instant::now();
                reached.most_public = reached.most_public.min(space);
            })
            .or_insert(Reached {
                now: space,
                since: Instant::now(),
                most_public: space,
            });
    }

    /// The space of a page that came from this host.
    fn of_source(&self, host: &str, port: u16) -> IpAddressSpace {
        self.0
            .read()
            .get(&(host.to_owned(), port))
            .map(|reached| reached.most_public)
            .or_else(|| space_of_literal(&replace_host(host), port))
            .unwrap_or(IpAddressSpace::Public)
    }

    pub(crate) fn of_response(&self, url: &ServoUrl) -> Option<IpAddressSpace> {
        Some(self.of_source(url.host_str()?, url.port_or_known_default()?))
    }

    /// The space of the host that a request goes to. With `again`, the name is looked up again.
    async fn of_target(&self, state: &HttpState, url: &ServoUrl, again: bool) -> IpAddressSpace {
        let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
            return IpAddressSpace::Public;
        };
        let reached = self.0.read().get(&(host.to_owned(), port)).copied();
        if let Some(reached) =
            reached.filter(|reached| !again && reached.since.elapsed() < LOOKUP_HOLDS)
        {
            return reached.now;
        }
        let real_host = replace_host(host);
        let space = match space_of_literal(&real_host, port) {
            Some(space) => space,
            // The proxy finds the address, so nobody here can know it.
            None if state.client.uses_proxy(url) => IpAddressSpace::Public,
            None => match lookup_host((&*real_host, port)).await {
                Ok(addresses) => addresses
                    .map(space_of_address)
                    .min()
                    .unwrap_or(IpAddressSpace::Public),
                Err(_) => return IpAddressSpace::Public,
            },
        };
        self.record(host, port, space);
        space
    }
}

/// Give a request the space of its page, if the page did not say it.
pub(crate) fn set_source_space(request: &mut Request, state: &HttpState) {
    // A request without a client comes from the browser and not from a page.
    if request.client.is_none() {
        return;
    }
    let space = match &request.origin {
        Origin::Origin(ImmutableOrigin::Tuple(scheme, host, port)) => match scheme.as_str() {
            "http" | "https" => state.address_spaces.of_source(&host.to_string(), *port),
            _ => IpAddressSpace::Loopback,
        },
        Origin::Origin(origin) if origin.is_potentially_trustworthy() => IpAddressSpace::Loopback,
        _ => IpAddressSpace::Public,
    };
    if let RequestPolicyContainer::PolicyContainer(container) = &mut request.policy_container &&
        container.ip_address_space.is_none()
    {
        Arc::make_mut(container).ip_address_space = Some(space);
    }
}

/// Find where a request goes, and ask the person if its page may reach that place.
/// <https://wicg.github.io/local-network-access/#local-network-access-check>
pub(crate) async fn check(
    request: &Request,
    state: &HttpState,
) -> Result<IpAddressSpace, NetworkError> {
    let url = request.current_url();
    let of_tab = is_navigation_of_tab(request);
    let target = state.address_spaces.of_target(state, &url, of_tab).await;
    ask(request, state, &url, target).await?;
    Ok(target)
}

/// Whether a public page names a private address itself, so that the check asks about it.
pub(crate) fn asks_for_private_address(request: &Request, url: &ServoUrl) -> bool {
    let source = request
        .policy_container
        .policy_container()
        .and_then(|container| container.ip_address_space);
    source == Some(IpAddressSpace::Public) &&
        matches!(url.host(), Some(Host::Ipv4(_) | Host::Ipv6(_))) &&
        url.host_str()
            .zip(url.port_or_known_default())
            .and_then(|(host, port)| space_of_literal(host, port))
            .is_some_and(|space| space != IpAddressSpace::Public)
}

/// The same for a response from the cache, which needs no connection.
pub(crate) async fn check_cached(request: &Request, state: &HttpState) -> Result<(), NetworkError> {
    let url = request.current_url();
    match state.address_spaces.of_response(&url) {
        Some(target) => ask(request, state, &url, target).await,
        None => Ok(()),
    }
}

/// The address of the tab itself is no secret way to a local server: the person sees where it goes.
fn is_navigation_of_tab(request: &Request) -> bool {
    request.mode == RequestMode::Navigate &&
        request.destination == Destination::Document &&
        request
            .client
            .as_ref()
            .is_none_or(|client| !client.is_nested_browsing_context)
}

async fn ask(
    request: &Request,
    state: &HttpState,
    url: &ServoUrl,
    target: IpAddressSpace,
) -> Result<(), NetworkError> {
    let Some(source) = request
        .policy_container
        .policy_container()
        .and_then(|container| container.ip_address_space)
    else {
        return Ok(());
    };
    if target <= source || is_navigation_of_tab(request) {
        return Ok(());
    }
    // Anybody on the way can change a page without HTTPS, so its name means nothing.
    let origin = match &request.origin {
        Origin::Origin(origin) if origin.is_potentially_trustworthy() => origin,
        _ => return Err(NetworkError::LocalNetworkAccess),
    };
    let Some(webview) = request.target_webview_id else {
        return Err(NetworkError::LocalNetworkAccess);
    };
    let host = &url[url::Position::BeforeHost..url::Position::AfterPort];
    let (sender, receiver) = tokio::sync::oneshot::channel();
    state
        .embedder_proxy
        .send(NetToEmbedderMsg::RequestLocalNetworkAccess(
            webview,
            origin.ascii_serialization().into_owned(),
            host.to_owned(),
            target,
            sender,
        ));
    match receiver.await {
        Ok(AllowOrDeny::Allow) => Ok(()),
        _ => Err(NetworkError::LocalNetworkAccess),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_have_a_space() {
        for (address, space) in [
            ("127.0.0.1:80", IpAddressSpace::Loopback),
            ("0.0.0.0:80", IpAddressSpace::Loopback),
            ("[::1]:80", IpAddressSpace::Loopback),
            ("[::]:80", IpAddressSpace::Loopback),
            ("[::ffff:127.0.0.1]:80", IpAddressSpace::Loopback),
            ("[::ffff:10.1.2.3]:80", IpAddressSpace::Local),
            ("10.1.2.3:80", IpAddressSpace::Local),
            ("172.31.0.1:80", IpAddressSpace::Local),
            ("192.168.1.1:80", IpAddressSpace::Local),
            ("169.254.169.254:80", IpAddressSpace::Local),
            ("100.64.0.1:80", IpAddressSpace::Local),
            ("[fd00::1]:80", IpAddressSpace::Local),
            ("[fe80::1]:80", IpAddressSpace::Local),
            ("100.128.0.1:80", IpAddressSpace::Public),
            ("172.32.0.1:80", IpAddressSpace::Public),
            ("93.184.216.34:80", IpAddressSpace::Public),
            ("[2606:4700::1]:80", IpAddressSpace::Public),
        ] {
            assert_eq!(
                space_of_address(address.parse().unwrap()),
                space,
                "{address}"
            );
        }
    }

    #[test]
    fn a_name_that_was_public_stays_public_as_a_source() {
        let spaces = AddressSpaces::default();
        spaces.record("moves.example", 443, IpAddressSpace::Public);
        spaces.record("moves.example", 443, IpAddressSpace::Loopback);
        assert_eq!(
            spaces.of_source("moves.example", 443),
            IpAddressSpace::Public
        );
        spaces.record("printer.example", 80, IpAddressSpace::Local);
        assert_eq!(
            spaces.of_source("printer.example", 80),
            IpAddressSpace::Local
        );
        assert_eq!(spaces.of_source("new.example", 80), IpAddressSpace::Public);
        assert_eq!(
            spaces.of_source("app.localhost", 80),
            IpAddressSpace::Loopback
        );
        assert_eq!(spaces.of_source("[::1]", 80), IpAddressSpace::Loopback);
    }
}
