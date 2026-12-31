/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The `SameSite` rule of cookies.
//! <https://www.ietf.org/archive/id/draft-ietf-httpbis-rfc6265bis-15.html#name-same-site-and-cross-site-re>

use cookie::{Cookie, SameSite};
use malloc_size_of_derive::MallocSizeOf;
use serde::{Deserialize, Serialize};
use servo_config::pref;
use servo_url::ImmutableOrigin;

use crate::pub_domains::{Site, TopLevelPartition};
use crate::request::{Initiator, Request, RequestMode};

/// Who started a load, as far as the `SameSite` rule is concerned.
#[derive(Clone, Debug, Default, Deserialize, MallocSizeOf, PartialEq, Serialize)]
pub enum LoadStarter {
    /// The client of the request.
    #[default]
    Client,
    /// The user, for example with a typed address or a bookmark.
    User,
    /// A page of this origin.
    Origin(ImmutableOrigin),
}

/// How a use of cookies relates to the site that the cookies belong to.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum CookieContext {
    /// Everything that takes part is of the same site, or the user started the load.
    SameSite,
    /// Another site opens a page in the whole tab with a method that changes nothing.
    CrossSitePage,
    /// Another site sends a form in the whole tab.
    CrossSiteForm,
    /// Another site embeds or requests something.
    CrossSite,
}

impl CookieContext {
    /// The context of `document.cookie` and `cookieStore` in a page or worker.
    pub fn for_script(partition: &TopLevelPartition, origin: &ImmutableOrigin) -> Self {
        if !pref!(network_cookie_same_site_enabled) || partition.is_same_site(origin) {
            CookieContext::SameSite
        } else {
            CookieContext::CrossSite
        }
    }

    pub fn for_request(request: &Request) -> Self {
        if !pref!(network_cookie_same_site_enabled) {
            return CookieContext::SameSite;
        }
        let origin = request.current_url().origin();
        let site = Site::from_origin(&origin);
        let is_of_site = |other: &ImmutableOrigin| Site::from_origin(other) == site;
        let client = request.client.as_ref();
        let is_download = request.initiator == Initiator::Download;
        let is_whole_tab = is_download ||
            request.mode == RequestMode::Navigate &&
                !client.is_some_and(|client| client.is_nested_browsing_context);

        let redirects_stay_on_site = request.url_list.iter().all(|url| is_of_site(&url.origin()));
        let ancestors_are_of_site = is_whole_tab ||
            match client {
                Some(client) => client
                    .network_partition_key
                    .as_ref()
                    .is_some_and(|partition| partition.is_same_site(&origin)),
                None => request.load_starter != LoadStarter::Client,
            };
        let starter_is_of_site = match &request.load_starter {
            LoadStarter::User => true,
            LoadStarter::Origin(starter) => is_of_site(starter),
            // The partition of the client has decided already, except for a download.
            LoadStarter::Client if !is_whole_tab => true,
            LoadStarter::Client => client.is_some_and(|client| match &client.origin {
                crate::request::Origin::Origin(starter) => is_of_site(starter),
                crate::request::Origin::Client => false,
            }),
        };

        if redirects_stay_on_site && ancestors_are_of_site && starter_is_of_site {
            CookieContext::SameSite
        } else if !is_whole_tab {
            CookieContext::CrossSite
        } else if request.method.is_safe() {
            CookieContext::CrossSitePage
        } else {
            CookieContext::CrossSiteForm
        }
    }

    /// Whether a cookie goes along. `is_fresh` says that it was set a moment ago: sign-ins that
    /// come back with a form need such a cookie, also when it does not name a rule.
    pub fn sends(self, same_site: Option<SameSite>, is_fresh: bool) -> bool {
        match self {
            CookieContext::SameSite => true,
            CookieContext::CrossSitePage => same_site != Some(SameSite::Strict),
            CookieContext::CrossSiteForm => {
                same_site == Some(SameSite::None) || same_site.is_none() && is_fresh
            },
            CookieContext::CrossSite => same_site == Some(SameSite::None),
        }
    }

    /// Whether an answer or a script can store a cookie.
    pub fn stores(self, same_site: Option<SameSite>) -> bool {
        self != CookieContext::CrossSite || same_site == Some(SameSite::None)
    }
}

/// Parse a cookie. Unlike in cookie-rs, a last `SameSite` with an unknown value removes the ones before it.
pub fn parse_cookie(text: &str) -> Option<Cookie<'static>> {
    let mut cookie = Cookie::parse(text.to_owned()).ok()?;
    let last = text.split(';').skip(1).filter_map(|attribute| {
        let (name, value) = attribute.split_once('=').unwrap_or((attribute, ""));
        name.trim()
            .eq_ignore_ascii_case("samesite")
            .then(|| value.trim())
    });
    if let Some(value) = last.last() &&
        !["strict", "lax", "none"]
            .iter()
            .any(|known| value.eq_ignore_ascii_case(known))
    {
        cookie.set_same_site(None);
    }
    Some(cookie)
}
