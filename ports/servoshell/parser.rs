/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
use std::path::{Path, PathBuf};

use servo::{ServoUrl, is_reg_domain};
use url::form_urlencoded;

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub fn parse_url_or_filename(cwd: &Path, input: &str) -> Result<ServoUrl, ()> {
    match ServoUrl::parse(input) {
        Ok(url) => Ok(url),
        Err(url::ParseError::RelativeUrlWithoutBase) => {
            url::Url::from_file_path(&*cwd.join(input)).map(ServoUrl::from_url)
        },
        Err(_) => Err(()),
    }
}

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub fn get_default_url(
    url_opt: Option<&str>,
    cwd: impl AsRef<Path>,
    exists: impl FnOnce(&PathBuf) -> bool,
    preferences: &crate::prefs::ServoShellPreferences,
) -> ServoUrl {
    // If the url is not provided, we fallback to the homepage in prefs,
    // or a blank page in case the homepage is not set either.
    let mut new_url = None;
    let cmdline_url = url_opt.map(|s| s.to_string()).and_then(|url_string| {
        parse_url_or_filename(cwd.as_ref(), &url_string)
            .inspect_err(|&error| {
                log::warn!("URL parsing failed ({:?}).", error);
            })
            .ok()
    });

    if let Some(url) = cmdline_url.clone() {
        // Check if the URL path corresponds to a file
        match (url.scheme(), url.host(), url.to_file_path()) {
            ("file", None, Ok(ref path)) if exists(path) => {
                new_url = cmdline_url;
            },
            (scheme, None, Err(_)) if is_localhost(scheme) || is_domain_like(scheme) => {
                new_url = ServoUrl::parse(&format!("http://{}", url.as_str())).ok();
            },
            _ => {},
        }
    }

    #[allow(
        clippy::collapsible_if,
        reason = "let chains are not available in 1.85"
    )]
    if new_url.is_none() {
        if let Some(url_opt) = url_opt {
            new_url = location_bar_input_to_url(url_opt, &preferences.searchpage);
        }
    }

    let pref_url = parse_url_or_filename(cwd.as_ref(), &preferences.homepage).ok();
    let blank_url = ServoUrl::parse("about:blank").ok();

    new_url.or(pref_url).or(blank_url).unwrap()
}

/// The schemes without `//` that the engine can open.
const OPAQUE_SCHEMES: [&str; 6] = ["about", "blob", "data", "javascript", "resource", "servo"];

/// The kind of app that a link belongs to, for the links that Armature offers to open. Other
/// schemes stay closed, because some of them can run programs or change the system.
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub(crate) fn app_for_scheme(scheme: &str) -> Option<&'static str> {
    Some(match scheme {
        "mailto" => "mail",
        "tel" | "sms" | "callto" | "sip" | "sips" | "facetime" | "facetime-audio" => "phone",
        "msteams" | "zoommtg" | "zoomus" | "webex" | "webexteams" | "wbx" | "gotomeeting" |
        "gotoopener" | "skype" => "meeting",
        _ => return None,
    })
}

/// Whether the engine itself can load addresses of this kind.
pub(crate) fn can_open(scheme: &str) -> bool {
    matches!(
        scheme,
        "http" |
            "https" |
            "file" |
            "data" |
            "blob" |
            "about" |
            "javascript" |
            "resource" |
            "servo" |
            "ftp" |
            "ws" |
            "wss" |
            "view-source" |
            "chrome"
    )
}

/// Interpret an input URL.
///
/// If this is not a valid URL, try to "fix" it by adding a scheme or if all else fails,
/// interpret the string as a search term.
pub(crate) fn location_bar_input_to_url(request: &str, searchpage: &str) -> Option<ServoUrl> {
    let request = request.trim();
    // The interface shows the built-in pages with the name of the browser.
    if let Some((scheme, page)) = request.split_once(':') &&
        scheme.eq_ignore_ascii_case("armature") &&
        !page.is_empty() &&
        !page.contains(char::is_whitespace)
    {
        return ServoUrl::parse(&format!("servo:{page}")).ok();
    }
    if let Some(file) = try_as_file(request) {
        return Some(file);
    }
    let input_url = ServoUrl::parse(request).ok();
    if let Some(url) = input_url {
        match (url.scheme(), url.host(), url.to_file_path()) {
            (scheme, None, Err(_))
                if is_localhost(scheme) || is_domain_like(scheme) || is_host_and_port(request) =>
            {
                ServoUrl::parse(&format!("http://{request}")).ok()
            },
            // Words with a colon, such as "todo: milk", parse as an address that nothing can open.
            // One with an "@" can hold a password, which no search engine should get.
            (scheme, ..)
                if url.as_url().cannot_be_a_base() &&
                    !OPAQUE_SCHEMES.contains(&scheme) &&
                    !url.path().contains('@') =>
            {
                try_as_search_page(request, searchpage)
            },
            _ => Some(url),
        }
    } else if is_host_and_port(request) {
        // A name such as "my_nas" or "3dprinter" is no scheme, so the text is no address yet.
        ServoUrl::parse(&format!("http://{request}")).ok()
    } else {
        try_as_domain(request).or_else(|| try_as_search_page(request, searchpage))
    }
}

fn try_as_file(request: &str) -> Option<ServoUrl> {
    if request.starts_with('/') {
        return ServoUrl::parse(&format!("file://{}", request)).ok();
    }
    // A Windows path, such as C:\pages\index.html.
    if let [drive, b':', b'\\' | b'/', ..] = request.as_bytes() &&
        drive.is_ascii_alphabetic()
    {
        return ServoUrl::parse(&format!("file:///{}", request)).ok();
    }
    // A Windows share, such as \\\\server\\pages, which no search engine should get.
    if let Some(share) = request.strip_prefix(r"\\") {
        return ServoUrl::parse(&format!("file://{share}")).ok();
    }
    None
}

/// The name to save a download under, from the last part of its address.
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub(crate) fn download_file_name(segment: &str) -> String {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let decoded = (first == b'%')
            .then(|| std::str::from_utf8(after.get(..2)?).ok())
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        bytes.push(decoded.unwrap_or(first));
        rest = if decoded.is_some() {
            &after[2..]
        } else {
            after
        };
    }
    safe_file_name(&String::from_utf8_lossy(&bytes))
}

/// A name from the web, without what a file system or a person could take for something else.
#[cfg(not(any(target_os = "android", target_env = "ohos")))]
pub(crate) fn safe_file_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            // Characters that turn the text direction can make a program look like a document.
            '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let name = name.trim_matches([' ', '.']);
    // The ending says what the file is, so a long name is cut in front of it.
    let (stem, ending) = match name.rfind('.') {
        Some(at) if name.len() - at <= 12 => name.split_at(at),
        _ => (name, ""),
    };
    let stem: String = stem.chars().take(100).collect();
    let device = stem
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") ||
        (device.len() == 4 &&
            (device.starts_with("COM") || device.starts_with("LPT")) &&
            device.ends_with(|c: char| c.is_ascii_digit()));
    match (stem.is_empty(), reserved) {
        (true, _) => format!("download{ending}"),
        (false, true) => format!("_{stem}{ending}"),
        (false, false) => format!("{stem}{ending}"),
    }
}

fn try_as_domain(request: &str) -> Option<ServoUrl> {
    if !request.chars().any(char::is_whitespace) &&
        (is_reg_domain(request) || is_domain_like(request))
    {
        // A bare IPv4 address is nearly always a device or server without a certificate.
        let host = request.split([':', '/']).next().unwrap_or_default();
        let is_address = host.parse::<std::net::Ipv4Addr>().is_ok();
        let scheme = if is_address { "http" } else { "https" };
        return ServoUrl::parse(&format!("{scheme}://{request}")).ok();
    }
    None
}

pub(crate) fn try_as_search_page(request: &str, searchpage: &str) -> Option<ServoUrl> {
    if request.is_empty() {
        return None;
    }
    let encoded: String = form_urlencoded::byte_serialize(request.as_bytes()).collect();
    ServoUrl::parse(&searchpage.replace("%s", &encoded.replace('+', "%20"))).ok()
}

fn is_domain_like(s: &str) -> bool {
    !s.starts_with('/') && s.contains('/') ||
        (!s.contains(' ') && !s.starts_with('.') && s.split('.').count() > 1)
}

/// A computer on the local network, such as "nas:5000/files".
fn is_host_and_port(s: &str) -> bool {
    let Some((host, rest)) = s.split_once(':') else {
        return false;
    };
    let port = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !host.is_empty() &&
        host.chars().all(is_name) &&
        !host.chars().all(|c| c.is_ascii_digit()) &&
        !OPAQUE_SCHEMES.contains(&host.to_ascii_lowercase().as_str()) &&
        port.chars().all(|c| c.is_ascii_digit()) &&
        port.parse::<u16>().is_ok_and(|port| port > 0)
}

fn is_localhost(s: &str) -> bool {
    s == "localhost"
}
