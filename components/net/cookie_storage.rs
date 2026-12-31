/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Implementation of cookie storage as specified in
//! <http://tools.ietf.org/html/rfc6265>

use std::cmp::Ordering;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::net::IpAddr;
use std::time::SystemTime;

use cookie::Cookie;
use hyper_serde::Serde;
use itertools::Itertools;
use log::{info, warn};
use malloc_size_of_derive::MallocSizeOf;
use net_traits::pub_domains::reg_suffix;
use net_traits::same_site::CookieContext;
use net_traits::{CookieAsyncResponse, CookieChange, CookieData, CookieSource, SiteDescriptor};
use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::GenericCallback;
use servo_base::id::CookieStoreId;
use servo_url::ServoUrl;

use crate::cookie::ServoCookie;

#[derive(Clone, Debug, Deserialize, Serialize, MallocSizeOf)]
pub struct CookieStorage {
    version: u32,
    cookies_map: HashMap<String, Vec<ServoCookie>>,
    max_per_host: usize,
}

#[derive(Debug)]
pub enum RemoveCookieError {
    Overlapping,
    NonHTTP,
}

/// A registered cookie change listener. Each `CookieStore` DOM object registers one,
/// keyed by its [`CookieStoreId`], together with the creation URL used to filter
/// which changes are observable from it.
pub struct CookieStoreListener {
    pub callback: GenericCallback<CookieAsyncResponse>,
    pub url: ServoUrl,
    pub context: CookieContext,
}

/// The observable result of a [`CookieStorage::push`] or
/// [`CookieStorage::delete_cookie_with_name`] operation, per
/// <https://cookiestore.spec.whatwg.org/#cookie-change>.
#[derive(Default)]
pub struct PushOutcome {
    /// Cookies newly stored that are observable as changes.
    pub changed: Vec<ServoCookie>,
    /// Cookies removed that are observable as deletions.
    pub deleted: Vec<ServoCookie>,
}

impl PushOutcome {
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.deleted.is_empty()
    }
}

/// Notify all registered listeners about a cookie change, filtered to the cookies
/// observable from each listener's URL. "Observable changes for url" uses the
/// non-HTTP retrieval rules, i.e. HttpOnly cookies are never observable:
/// <https://cookiestore.spec.whatwg.org/#observable-changes-for-url>.
pub fn broadcast_cookie_change(
    listeners: &FxHashMap<CookieStoreId, CookieStoreListener>,
    outcome: &PushOutcome,
) {
    if outcome.is_empty() {
        return;
    }
    for listener in listeners.values() {
        let changed: Vec<Serde<Cookie<'static>>> = outcome
            .changed
            .iter()
            .filter(|cookie| {
                cookie.appropriate_for_url(&listener.url, CookieSource::NonHTTP, listener.context)
            })
            .map(|cookie| Serde(cookie.cookie.clone()))
            .collect();
        let deleted: Vec<Serde<Cookie<'static>>> = outcome
            .deleted
            .iter()
            .filter(|cookie| {
                cookie.appropriate_for_url(&listener.url, CookieSource::NonHTTP, listener.context)
            })
            .map(|cookie| Serde(cookie.cookie.clone()))
            .collect();
        if changed.is_empty() && deleted.is_empty() {
            continue;
        }
        if listener
            .callback
            .send(CookieAsyncResponse {
                data: CookieData::Change(CookieChange { changed, deleted }),
            })
            .is_err()
        {
            warn!("Unable to send cookie change notification to script thread");
        }
    }
}

/// Whether re-storing `old` as `new` is an observable cookie change. A cookie whose
/// value and attributes are all unchanged is not observable, while changing only an
/// attribute (expiry, SameSite, Secure, ...) is:
/// <https://github.com/httpwg/http-extensions/issues/3501>.
fn is_observable_change(old: &ServoCookie, new: &ServoCookie) -> bool {
    old.cookie.value() != new.cookie.value() ||
        old.cookie.secure() != new.cookie.secure() ||
        old.cookie.http_only() != new.cookie.http_only() ||
        old.cookie.same_site() != new.cookie.same_site() ||
        old.cookie.partitioned() != new.cookie.partitioned() ||
        old.host_only != new.host_only ||
        old.expiry_time != new.expiry_time
}

impl CookieStorage {
    pub fn new(max_cookies: usize) -> CookieStorage {
        CookieStorage {
            version: 1,
            cookies_map: HashMap::new(),
            max_per_host: max_cookies,
        }
    }

    // http://tools.ietf.org/html/rfc6265#section-5.3
    pub fn remove(
        &mut self,
        cookie: &ServoCookie,
        url: &ServoUrl,
        source: CookieSource,
    ) -> Result<Option<ServoCookie>, RemoveCookieError> {
        let domain = reg_host(cookie.cookie.domain().as_ref().unwrap_or(&""));
        let cookies = self.cookies_map.entry(domain).or_default();

        // https://www.ietf.org/id/draft-ietf-httpbis-cookie-alone-01.txt Step 2
        if !cookie.cookie.secure().unwrap_or(false) && !url.is_secure_scheme() {
            let new_domain = cookie.cookie.domain().as_ref().unwrap().to_owned();
            let new_path = cookie.cookie.path().as_ref().unwrap().to_owned();

            let any_overlapping = cookies.iter().any(|c| {
                let existing_domain = c.cookie.domain().as_ref().unwrap().to_owned();
                let existing_path = c.cookie.path().as_ref().unwrap().to_owned();

                c.cookie.name() == cookie.cookie.name() &&
                    c.cookie.secure().unwrap_or(false) &&
                    (ServoCookie::domain_match(new_domain, existing_domain) ||
                        ServoCookie::domain_match(existing_domain, new_domain)) &&
                    ServoCookie::path_match(new_path, existing_path)
            });

            if any_overlapping {
                return Err(RemoveCookieError::Overlapping);
            }
        }

        // Step 11.1
        // The host-only flag is part of the identity: a host-only cookie and a
        // cookie explicitly given the request host as its domain are distinct.
        let position = cookies.iter().position(|c| {
            c.cookie.domain() == cookie.cookie.domain() &&
                c.cookie.path() == cookie.cookie.path() &&
                c.cookie.name() == cookie.cookie.name() &&
                c.host_only == cookie.host_only
        });

        if let Some(ind) = position {
            // Step 11.4
            let c = cookies.remove(ind);

            // http://tools.ietf.org/html/rfc6265#section-5.3 step 11.2
            if c.cookie.http_only().unwrap_or(false) && source == CookieSource::NonHTTP {
                // Undo the removal.
                cookies.push(c);
                Err(RemoveCookieError::NonHTTP)
            } else {
                Ok(Some(c))
            }
        } else {
            Ok(None)
        }
    }

    pub fn delete_cookies_for_sites(&mut self, sites: &Vec<String>) {
        // Note: We assume the number of sites is smaller than the number of
        // entries in the cookies map. If this assumption stops holding in
        // practice, this implementation can be revised to use `retain`
        // together with a temporary `HashSet` of sites.
        for site in sites {
            // TODO: We currently mark cookies as expired instead of removing
            // them immediately (same behavior as in the functions below).
            // This is safe because higher-level cookie accessors always call
            // `remove_expired_cookies_for_url` / `remove_all_expired_cookies`.
            // Consider whether we should instead delete the entries directly.
            if let Some(cookies) = self.cookies_map.get_mut(site) {
                for cookie in cookies.iter_mut() {
                    cookie.set_expiry_time_in_past();
                }
            }
        }
    }

    pub fn clear_session_cookies(&mut self) {
        self.cookies_map
            .values_mut()
            .flat_map(|cookies| cookies.iter_mut())
            .filter(|cookie| !cookie.persistent)
            .for_each(|cookie| cookie.set_expiry_time_in_past());
    }

    pub fn clear_storage(&mut self, url: Option<&ServoUrl>) {
        if let Some(url) = url {
            let domain = reg_host(url.host_str().unwrap_or(""));
            if let Some(cookies) = self.cookies_map.get_mut(&domain) {
                for cookie in cookies.iter_mut() {
                    cookie.set_expiry_time_in_past();
                }
            }
        } else {
            self.cookies_map.clear();
        }
    }

    pub fn delete_cookie_with_name(
        &mut self,
        url: &ServoUrl,
        name: String,
        respect_http_only: bool,
    ) -> Option<ServoCookie> {
        let domain = reg_host(url.host_str().unwrap_or(""));
        let mut deleted = None;
        if let Some(cookies) = self.cookies_map.get_mut(&domain) {
            for cookie in cookies.iter_mut() {
                if cookie.cookie.name() == name {
                    // A non-HTTP API cannot delete HttpOnly cookies.
                    if respect_http_only && cookie.cookie.http_only().unwrap_or(false) {
                        continue;
                    }
                    // An already-expired cookie is effectively gone; only a live
                    // cookie's removal is an observable change.
                    if !is_cookie_expired(cookie) && deleted.is_none() {
                        deleted = Some(cookie.clone());
                    }
                    cookie.set_expiry_time_in_past();
                }
            }
        }
        deleted
    }

    // http://tools.ietf.org/html/rfc6265#section-5.3
    pub fn push(
        &mut self,
        mut cookie: ServoCookie,
        url: &ServoUrl,
        source: CookieSource,
        context: CookieContext,
    ) -> PushOutcome {
        if !context.stores(cookie.cookie.same_site()) {
            return PushOutcome::default();
        }

        // https://www.ietf.org/id/draft-ietf-httpbis-cookie-alone-01.txt Step 1
        if cookie.cookie.secure().unwrap_or(false) && !url.is_secure_scheme() {
            return PushOutcome::default();
        }

        let old_cookie = match self.remove(&cookie, url, source) {
            Ok(old_cookie) => old_cookie,
            Err(_) => {
                // This new cookie is not allowed to overwrite an existing one.
                return PushOutcome::default();
            },
        };

        // Step 11
        if let Some(old_cookie) = &old_cookie {
            // Step 11.3
            cookie.creation_time = old_cookie.creation_time;
            // A site that repeats the same cookie in each answer must not keep it fresh.
            if cookie.cookie.value() == old_cookie.cookie.value() {
                cookie.last_update = old_cookie.last_update;
            }
        }

        // Step 12
        let domain = reg_host(cookie.cookie.domain().as_ref().unwrap_or(&""));
        let cookies = self.cookies_map.entry(domain).or_default();

        if cookies.len() == self.max_per_host {
            let old_len = cookies.len();
            cookies.retain(|c| !is_cookie_expired(c));
            let new_len = cookies.len();

            // https://www.ietf.org/id/draft-ietf-httpbis-cookie-alone-01.txt
            if new_len == old_len &&
                !evict_one_cookie(cookie.cookie.secure().unwrap_or(false), cookies)
            {
                return PushOutcome::default();
            }
        }

        // Classify the observable cookie change before storing the new cookie:
        // a cookie removed due to an insertion of another cookie with the same
        // name, domain, and path is ignored; a deletion cookie (max-age=0 or an
        // expiry in the past) is not itself observable, but the live cookie it
        // removes is considered deleted; any other newly-created cookie is
        // considered changed, unless it is identical to the cookie it replaces.
        // <https://cookiestore.spec.whatwg.org/#cookie-change>
        let outcome = if is_cookie_expired(&cookie) {
            match &old_cookie {
                Some(old) if !is_cookie_expired(old) => PushOutcome {
                    changed: vec![],
                    deleted: vec![old.clone()],
                },
                _ => PushOutcome::default(),
            }
        } else {
            let is_change = match &old_cookie {
                Some(old) => is_observable_change(old, &cookie),
                None => true,
            };
            if is_change {
                PushOutcome {
                    changed: vec![cookie.clone()],
                    deleted: vec![],
                }
            } else {
                PushOutcome::default()
            }
        };

        cookies.push(cookie);
        outcome
    }

    pub fn cookie_comparator(a: &ServoCookie, b: &ServoCookie) -> Ordering {
        let a_path_len = a.cookie.path().as_ref().map_or(0, |p| p.len());
        let b_path_len = b.cookie.path().as_ref().map_or(0, |p| p.len());
        match a_path_len.cmp(&b_path_len) {
            Ordering::Equal => a.creation_time.cmp(&b.creation_time),
            // Ensure that longer paths are sorted earlier than shorter paths
            Ordering::Greater => Ordering::Less,
            Ordering::Less => Ordering::Greater,
        }
    }

    pub fn remove_expired_cookies_for_url(&mut self, url: &ServoUrl) {
        let domain = reg_host(url.host_str().unwrap_or(""));
        if let Entry::Occupied(mut entry) = self.cookies_map.entry(domain) {
            let cookies = entry.get_mut();
            cookies.retain(|c| !is_cookie_expired(c));
            if cookies.is_empty() {
                entry.remove_entry();
            }
        }
    }

    pub fn remove_all_expired_cookies(&mut self) {
        self.cookies_map.retain(|_, cookies| {
            cookies.retain(|c| !is_cookie_expired(c));
            !cookies.is_empty()
        });
    }

    // http://tools.ietf.org/html/rfc6265#section-5.4
    pub fn cookies_for_url(
        &mut self,
        url: &ServoUrl,
        source: CookieSource,
        context: CookieContext,
    ) -> Option<String> {
        // Let cookie-list be the set of cookies from the cookie store
        let cookie_list = self.cookies_data_for_url(url, source, context);

        let reducer = |acc: String, cookie: Cookie<'static>| -> String {
            // Serialize the cookie-list into a cookie-string by processing each cookie in the cookie-list in order:
            // If the cookies' name is not empty, output the cookie's name followed by the %x3D ("=") character.
            // If the cookies' value is not empty, output the cookie's value.
            // If there is an unprocessed cookie in the cookie-list, output the characters %x3B and %x20 ("; ").
            // Security: the above steps allow for "nameless" cookies which have proved to be a security footgun
            // especially with the new cookie name prefix proposals
            (match acc.len() {
                0 => acc,
                _ => acc + "; ",
            }) + cookie.name() +
                "=" +
                cookie.value()
        };

        // Serialize the cookie-list into a cookie-string by processing each cookie in the cookie-list in order
        let result = cookie_list.fold(String::new(), reducer);

        info!(" === COOKIES SENT: {}", result);
        match result.len() {
            0 => None,
            _ => Some(result),
        }
    }

    /// <https://cookiestore.spec.whatwg.org/#query-cookies>
    pub fn query_cookies(
        &mut self,
        url: &ServoUrl,
        name: Option<String>,
        context: CookieContext,
    ) -> Vec<Cookie<'static>> {
        // 1. Retrieve cookie-list given request-uri and "non-HTTP" source
        let cookie_list = self.cookies_data_for_url(url, CookieSource::NonHTTP, context);

        // 3. For each cookie in cookie-list, run these steps:
        // 3.2. If name is given, then run these steps:
        if let Some(name) = name {
            // Let cookieName be the result of running UTF-8 decode without BOM on cookie’s name.
            // If cookieName does not equal name, then continue.
            cookie_list.filter(|cookie| cookie.name() == name).collect()
        } else {
            cookie_list.collect()
        }

        // Note: we do not convert the list into CookieListItem's here, we do that in script to not not have to define
        // the binding types in net.

        // Return list
    }

    pub fn cookies_data_for_url<'a>(
        &'a mut self,
        url: &'a ServoUrl,
        source: CookieSource,
        context: CookieContext,
    ) -> impl Iterator<Item = cookie::Cookie<'static>> + 'a {
        let domain = reg_host(url.host_str().unwrap_or(""));
        let cookies = self.cookies_map.entry(domain).or_default();

        cookies
            .iter_mut()
            .filter(move |c| c.appropriate_for_url(url, source, context))
            .sorted_by(|a: &&mut ServoCookie, b: &&mut ServoCookie| {
                // The user agent SHOULD sort the cookie-list
                CookieStorage::cookie_comparator(a, b)
            })
            .map(|c| {
                // Update the last-access-time of each cookie in the cookie-list to the current date and time
                c.touch();
                c.cookie.clone()
            })
    }

    pub fn cookie_site_descriptors(&self) -> Vec<SiteDescriptor> {
        self.cookies_map
            .keys()
            .cloned()
            .map(SiteDescriptor::new)
            .collect()
    }
}

fn reg_host(url: &str) -> String {
    let host_for_ip_parse = url
        .strip_prefix('[')
        .and_then(|url| url.strip_suffix(']'))
        .unwrap_or(url);
    if let Ok(address) = host_for_ip_parse.parse::<IpAddr>() {
        debug_assert!(address.to_string() == address.to_string().to_lowercase());
        return address.to_string();
    }

    reg_suffix(url).to_lowercase()
}

fn is_cookie_expired(cookie: &ServoCookie) -> bool {
    matches!(cookie.expiry_time, Some(date_time) if date_time <= SystemTime::now())
}

fn evict_one_cookie(is_secure_cookie: bool, cookies: &mut Vec<ServoCookie>) -> bool {
    // Remove non-secure cookie with oldest access time
    let oldest_accessed = get_oldest_accessed(false, cookies);

    if let Some((index, _)) = oldest_accessed {
        cookies.remove(index);
    } else {
        // All secure cookies were found
        if !is_secure_cookie {
            return false;
        }
        let oldest_accessed = get_oldest_accessed(true, cookies);
        if let Some((index, _)) = oldest_accessed {
            cookies.remove(index);
        }
    }
    true
}

fn get_oldest_accessed(
    is_secure_cookie: bool,
    cookies: &mut [ServoCookie],
) -> Option<(usize, SystemTime)> {
    let mut oldest_accessed = None;
    for (i, c) in cookies.iter().enumerate() {
        if (c.cookie.secure().unwrap_or(false) == is_secure_cookie) &&
            oldest_accessed
                .as_ref()
                .is_none_or(|(_, current_oldest_time)| c.last_access < *current_oldest_time)
        {
            oldest_accessed = Some((i, c.last_access));
        }
    }
    oldest_accessed
}
