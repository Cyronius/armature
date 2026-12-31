/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use cookie::SameSite;
use http::Method;
use net::cookie::ServoCookie;
use net::cookie_storage::CookieStorage;
use net_traits::CookieSource;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::pub_domains::TopLevelPartition;
use net_traits::request::{
    InsecureRequestsPolicy, Origin, PreloadedResources, Referrer, RequestBuilder, RequestClient,
    RequestMode,
};
use net_traits::same_site::{CookieContext, LoadStarter, parse_cookie};
use servo_url::{ImmutableOrigin, ServoUrl};

const BANK: &str = "https://bank.example/pay";
const BANK_LOGIN: &str = "https://login.bank.example/";
const EVIL: &str = "https://evil.example/";

fn url(text: &str) -> ServoUrl {
    ServoUrl::parse(text).unwrap()
}

fn origin(text: &str) -> ImmutableOrigin {
    url(text).origin()
}

fn client(page: &str, partition: Option<TopLevelPartition>, nested: bool) -> RequestClient {
    RequestClient {
        preloaded_resources: PreloadedResources::default(),
        policy_container: Default::default(),
        origin: Origin::Origin(origin(page)),
        is_nested_browsing_context: nested,
        insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
        has_trustworthy_ancestor_origin: true,
        network_partition_key: partition,
    }
}

fn request(target: &str) -> RequestBuilder {
    RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(url(target)),
        Referrer::NoReferrer,
    )
}

fn whole_tab(starter: LoadStarter, method: Method) -> RequestBuilder {
    request(BANK)
        .mode(RequestMode::Navigate)
        .method(method)
        .client(client(EVIL, None, false))
        .load_starter(starter)
}

fn context(request: RequestBuilder) -> CookieContext {
    CookieContext::for_request(&request.build())
}

#[test]
fn test_load_of_the_whole_tab() {
    let from = |page: &str| LoadStarter::Origin(origin(page));
    for (starter, method, expected) in [
        (LoadStarter::User, Method::GET, CookieContext::SameSite),
        (from(BANK_LOGIN), Method::POST, CookieContext::SameSite),
        (from(EVIL), Method::GET, CookieContext::CrossSitePage),
        (from(EVIL), Method::POST, CookieContext::CrossSiteForm),
        (
            from("http://bank.example/"),
            Method::POST,
            CookieContext::CrossSiteForm,
        ),
        (
            LoadStarter::Origin(ImmutableOrigin::new_opaque()),
            Method::GET,
            CookieContext::CrossSitePage,
        ),
    ] {
        let description = format!("{starter:?} {method}");
        assert_eq!(
            context(whole_tab(starter, method)),
            expected,
            "{description}"
        );
    }
}

#[test]
fn test_redirect_through_another_site() {
    let list = |urls: &[&str]| {
        urls.iter()
            .map(|text| UrlWithBlobClaim::from_url_without_having_claimed_blob(url(text)))
            .collect()
    };
    let own = LoadStarter::Origin(origin(BANK));
    assert_eq!(
        context(whole_tab(own.clone(), Method::GET).url_list(list(&[BANK, BANK_LOGIN, BANK]))),
        CookieContext::SameSite
    );
    assert_eq!(
        context(whole_tab(own, Method::GET).url_list(list(&[BANK, EVIL, BANK]))),
        CookieContext::CrossSitePage
    );
}

#[test]
fn test_requests_of_pages_and_frames() {
    let top = |page: &str| TopLevelPartition::for_top_level(&origin(page));
    let of = |page: &str, partition| context(request(BANK).client(client(page, partition, true)));
    assert_eq!(of(BANK_LOGIN, Some(top(BANK))), CookieContext::SameSite);
    assert_eq!(of(EVIL, Some(top(EVIL))), CookieContext::CrossSite);
    // A frame of the bank in a page of another site, also with a third page between them.
    let framed = top(EVIL).for_descendant(&origin(BANK));
    assert_eq!(of(BANK, Some(framed)), CookieContext::CrossSite);
    let enclosed = top(BANK)
        .for_descendant(&origin(EVIL))
        .for_descendant(&origin(BANK));
    assert_eq!(of(BANK, Some(enclosed)), CookieContext::CrossSite);
    let sandboxed = top(BANK).for_descendant(&ImmutableOrigin::new_opaque());
    assert_eq!(of(BANK, Some(sandboxed)), CookieContext::CrossSite);
    assert_eq!(of(BANK, None), CookieContext::CrossSite);
    assert_eq!(context(request(BANK)), CookieContext::CrossSite);
}

#[test]
fn test_load_of_a_frame() {
    let frame = |starter: &str| {
        context(
            request(BANK)
                .mode(RequestMode::Navigate)
                .client(client(
                    starter,
                    Some(TopLevelPartition::for_top_level(&origin(BANK))),
                    true,
                ))
                .load_starter(LoadStarter::Origin(origin(starter))),
        )
    };
    assert_eq!(frame(BANK), CookieContext::SameSite);
    assert_eq!(frame(EVIL), CookieContext::CrossSite);
}

#[test]
fn test_which_cookies_go_along() {
    let (strict, lax, none) = (
        Some(SameSite::Strict),
        Some(SameSite::Lax),
        Some(SameSite::None),
    );
    for (context, rule, is_fresh, expected) in [
        (CookieContext::SameSite, strict, false, true),
        (CookieContext::CrossSitePage, strict, true, false),
        (CookieContext::CrossSitePage, lax, false, true),
        (CookieContext::CrossSitePage, None, false, true),
        (CookieContext::CrossSiteForm, strict, true, false),
        (CookieContext::CrossSiteForm, lax, true, false),
        (CookieContext::CrossSiteForm, None, true, true),
        (CookieContext::CrossSiteForm, None, false, false),
        (CookieContext::CrossSiteForm, none, false, true),
        (CookieContext::CrossSite, lax, true, false),
        (CookieContext::CrossSite, None, true, false),
        (CookieContext::CrossSite, none, false, true),
    ] {
        assert_eq!(
            context.sends(rule, is_fresh),
            expected,
            "{context:?} {rule:?} {is_fresh}"
        );
    }
}

#[test]
fn test_storage_follows_the_rule() {
    let bank = url(BANK);
    let mut storage = CookieStorage::new(5);
    let mut set = |text: &str, context| {
        let Some(cookie) = ServoCookie::from_cookie_string(text, &bank, CookieSource::HTTP) else {
            return;
        };
        storage.push(cookie, &bank, CookieSource::HTTP, context);
    };
    set("lax=1; SameSite=Lax", CookieContext::CrossSite);
    set("plain=1", CookieContext::CrossSite);
    set("open=1; SameSite=None; Secure", CookieContext::CrossSite);
    set("insecure=1; SameSite=None", CookieContext::SameSite);
    set("strict=1; SameSite=Strict", CookieContext::CrossSiteForm);
    let get = |storage: &mut CookieStorage, context| {
        storage.cookies_for_url(&bank, CookieSource::HTTP, context)
    };
    assert_eq!(
        get(&mut storage, CookieContext::SameSite).as_deref(),
        Some("open=1; strict=1")
    );
    assert_eq!(
        get(&mut storage, CookieContext::CrossSite).as_deref(),
        Some("open=1")
    );
}

#[test]
fn test_cookie_that_a_site_repeats_does_not_stay_fresh() {
    let bank = url(BANK);
    let mut storage = CookieStorage::new(5);
    let cookie = |text: &str, age: u64| {
        let mut cookie = ServoCookie::from_cookie_string(text, &bank, CookieSource::HTTP).unwrap();
        cookie.last_update -= std::time::Duration::from_secs(age);
        cookie
    };
    let form = CookieContext::CrossSiteForm;
    let source = CookieSource::HTTP;
    storage.push(cookie("a=1", 300), &bank, source, CookieContext::SameSite);
    assert_eq!(storage.cookies_for_url(&bank, source, form), None);
    storage.push(cookie("a=1", 0), &bank, source, CookieContext::SameSite);
    assert_eq!(storage.cookies_for_url(&bank, source, form), None);
    storage.push(cookie("a=2", 0), &bank, source, CookieContext::SameSite);
    assert_eq!(
        storage.cookies_for_url(&bank, source, form).as_deref(),
        Some("a=2")
    );
}

#[test]
fn test_last_attribute_decides() {
    let rule = |text| parse_cookie(text).unwrap().same_site();
    assert_eq!(
        rule("a=1; SameSite=None; SameSite=Lax"),
        Some(SameSite::Lax)
    );
    assert_eq!(rule("a=1; samesite=strict"), Some(SameSite::Strict));
    assert_eq!(rule("a=1; SameSite=None; SameSite=Unknown"), None);
    assert_eq!(rule("a=1; SameSite=None; SameSite"), None);
    assert_eq!(rule("SameSite=1"), None);
}
