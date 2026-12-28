/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Match patterns: the notation in which an extension names the addresses that it works on.
//!
//! <https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Match_patterns>

use std::str::FromStr;

use malloc_size_of_derive::MallocSizeOf;
use serde::{Deserialize, Serialize};
use url::Url;

/// The schemes that `<all_urls>` stands for.
const ALL_SCHEMES: [&str; 7] = ["http", "https", "ws", "wss", "ftp", "file", "data"];
/// The schemes that `*` stands for.
const WEB_SCHEMES: [&str; 4] = ["http", "https", "ws", "wss"];

#[derive(Clone, Debug, Deserialize, Eq, MallocSizeOf, PartialEq, Serialize)]
enum Schemes {
    Web,
    One(String),
}

#[derive(Clone, Debug, Deserialize, Eq, MallocSizeOf, PartialEq, Serialize)]
enum Hosts {
    Any,
    /// A domain and everything below it.
    Below(String),
    One(String),
}

/// A pattern such as `https://*.example.org/shop/*`.
#[derive(Clone, Debug, Deserialize, Eq, MallocSizeOf, PartialEq, Serialize)]
pub enum MatchPattern {
    /// `<all_urls>`
    All,
    #[doc(hidden)]
    Parts(MatchPatternParts),
}

#[doc(hidden)]
#[derive(Clone, Debug, Deserialize, Eq, MallocSizeOf, PartialEq, Serialize)]
pub struct MatchPatternParts {
    schemes: Schemes,
    hosts: Hosts,
    port: Option<u16>,
    path: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidMatchPattern;

impl FromStr for MatchPattern {
    type Err = InvalidMatchPattern;

    fn from_str(pattern: &str) -> Result<Self, Self::Err> {
        if pattern == "<all_urls>" {
            return Ok(Self::All);
        }
        let (scheme, rest) = pattern.split_once("://").ok_or(InvalidMatchPattern)?;
        let schemes = match scheme {
            "*" => Schemes::Web,
            "" => return Err(InvalidMatchPattern),
            scheme
                if scheme
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || b"-+.".contains(&byte)) =>
            {
                Schemes::One(scheme.to_owned())
            },
            _ => return Err(InvalidMatchPattern),
        };

        let (host, path) = rest.split_at(rest.find('/').ok_or(InvalidMatchPattern)?);
        let (host, port) = match host.rsplit_once(':') {
            Some((host, "*")) => (host, None),
            Some((host, port)) if !port.ends_with(']') => {
                (host, Some(port.parse().map_err(|_| InvalidMatchPattern)?))
            },
            _ => (host, None),
        };
        let hosts = match host {
            "*" => Hosts::Any,
            // Only the addresses of files have no host.
            "" if scheme == "file" => Hosts::Any,
            "" => return Err(InvalidMatchPattern),
            host => match host.strip_prefix("*.") {
                Some(domain) => Hosts::Below(normal_host(domain)?),
                None => Hosts::One(normal_host(host)?),
            },
        };
        Ok(Self::Parts(MatchPatternParts {
            schemes,
            hosts,
            port,
            path: path.to_owned(),
        }))
    }
}

/// The host in the form that a parsed address has.
fn normal_host(host: &str) -> Result<String, InvalidMatchPattern> {
    if host.is_empty() || host.contains('*') {
        return Err(InvalidMatchPattern);
    }
    url::Host::parse(host)
        .map(|host| host.to_string())
        .map_err(|_| InvalidMatchPattern)
}

impl MatchPattern {
    pub fn matches(&self, url: &Url) -> bool {
        let parts = match self {
            Self::All => return ALL_SCHEMES.contains(&url.scheme()),
            Self::Parts(parts) => parts,
        };
        let scheme = match &parts.schemes {
            Schemes::Web => WEB_SCHEMES.contains(&url.scheme()),
            Schemes::One(scheme) => scheme == url.scheme(),
        };
        let host = url.host_str().unwrap_or_default();
        let host = match &parts.hosts {
            Hosts::Any => true,
            Hosts::One(one) => one == host,
            Hosts::Below(domain) => host
                .strip_suffix(domain.as_str())
                .is_some_and(|below| below.is_empty() || below.ends_with('.')),
        };
        let port = parts
            .port
            .is_none_or(|port| url.port_or_known_default() == Some(port));
        // The part after `#` does not count.
        let path = match url.query() {
            Some(query) => format!("{}?{}", url.path(), query),
            None => url.path().to_owned(),
        };
        scheme && host && port && matches_glob(&parts.path, &path, false)
    }
}

/// Whether a text fits a pattern where `*` stands for any text and, with `single`, `?` for one character.
pub fn matches_glob(pattern: &str, text: &str, single: bool) -> bool {
    let (pattern, text): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), text.chars().collect());
    let (mut at, mut position) = (0, 0);
    // Where the last `*` was, and the text that it covers so far.
    let mut star = None;
    while position < text.len() {
        match pattern.get(at) {
            Some('*') => {
                star = Some((at, position));
                at += 1;
            },
            Some(&expected) if expected == text[position] || (single && expected == '?') => {
                at += 1;
                position += 1;
            },
            _ => {
                let Some((star_at, covered)) = star else {
                    return false;
                };
                star = Some((star_at, covered + 1));
                at = star_at + 1;
                position = covered + 1;
            },
        }
    }
    pattern[at..].iter().all(|rest| *rest == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, url: &str) -> bool {
        pattern
            .parse::<MatchPattern>()
            .unwrap()
            .matches(&Url::parse(url).unwrap())
    }

    #[test]
    fn schemes() {
        assert!(matches("<all_urls>", "https://example.org/a"));
        assert!(matches("<all_urls>", "file:///c:/a.html"));
        assert!(!matches("<all_urls>", "about:blank"));
        assert!(!matches("<all_urls>", "servo:preferences"));
        assert!(matches("*://*/*", "http://example.org/"));
        assert!(!matches("*://*/*", "file:///a"));
        assert!(!matches("https://*/*", "http://example.org/"));
        assert!(matches("file:///*", "file:///c:/a.html"));
    }

    #[test]
    fn hosts() {
        assert!(matches("*://*.example.org/*", "https://example.org/"));
        assert!(matches("*://*.example.org/*", "https://a.b.example.org/"));
        assert!(!matches("*://*.example.org/*", "https://badexample.org/"));
        assert!(!matches(
            "*://example.org/*",
            "https://example.org.evil.test/"
        ));
        assert!(!matches("*://example.org/*", "https://www.example.org/"));
        assert!(!matches(
            "*://example.org/*",
            "https://example.org@evil.test/"
        ));
        assert!(matches("*://EXAMPLE.org/*", "https://example.org/"));
        assert!(matches("*://bücher.example/*", "https://bücher.example/"));
        assert!(matches("http://[::1]/*", "http://[::1]:8080/"));
        assert!(matches("http://localhost:81/*", "http://localhost:81/"));
        assert!(!matches("http://localhost:81/*", "http://localhost/"));
        assert!(matches("https://example.org:443/*", "https://example.org/"));
    }

    #[test]
    fn paths() {
        assert!(matches("*://*/shop/*", "https://a.test/shop/x?y=1"));
        assert!(!matches("*://*/shop/*", "https://a.test/shop"));
        assert!(matches("*://*/*.pdf", "https://a.test/a/b.pdf"));
        assert!(!matches("*://*/*.pdf", "https://a.test/a/b.pdf?x"));
        assert!(matches("*://a.test/x", "https://a.test/x#part"));
        assert!(!matches("*://a.test/x", "https://a.test/x?q"));
    }

    #[test]
    fn invalid() {
        for pattern in [
            "",
            "*",
            "http",
            "https://example.org",
            "://example.org/*",
            "https:///*",
            "https://*foo/*",
            "https://a.*.b/*",
            "https://a.test:x/*",
            "HTTP://a.test/*",
        ] {
            assert!(pattern.parse::<MatchPattern>().is_err(), "{pattern}");
        }
    }

    #[test]
    fn globs() {
        assert!(matches_glob("*a*b", "xxaxxbxb", false));
        assert!(!matches_glob("*a*b", "xxaxxbxc", false));
        assert!(matches_glob("a?c*", "abcd", true));
        assert!(!matches_glob("a?c", "abc", false));
        let long = "a".repeat(20_000);
        assert!(!matches_glob("*a*a*a*a*a*b", &long, false));
    }
}
