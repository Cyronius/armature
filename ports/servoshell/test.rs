/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::path::Path;

use crate::parser::{get_default_url, location_bar_input_to_url, parse_url_or_filename};

#[cfg(not(target_os = "windows"))]
const FAKE_CWD: &str = "/fake/cwd";

#[cfg(target_os = "windows")]
const FAKE_CWD: &'static str = "C:/fake/cwd";

#[test]
fn test_argument_parsing() {
    let fake_cwd = Path::new(FAKE_CWD);
    assert!(parse_url_or_filename(fake_cwd, "http://example.net:invalid").is_err());

    let url = parse_url_or_filename(fake_cwd, "http://example.net").unwrap();
    assert_eq!(url.scheme(), "http");

    let url = parse_url_or_filename(fake_cwd, "file:///foo/bar.html").unwrap();
    assert_eq!(url.scheme(), "file");
    assert_eq!(
        url.path_segments().unwrap().collect::<Vec<_>>(),
        ["foo", "bar.html"]
    );
}

#[test]
#[cfg(not(target_os = "windows"))]
fn test_file_path_parsing() {
    let fake_cwd = Path::new(FAKE_CWD);

    let url = parse_url_or_filename(fake_cwd, "bar.html").unwrap();
    assert_eq!(url.scheme(), "file");
    assert_eq!(
        url.path_segments().unwrap().collect::<Vec<_>>(),
        ["fake", "cwd", "bar.html"]
    );
}

#[test]
#[cfg(target_os = "windows")]
fn test_file_path_parsing() {
    let fake_cwd = Path::new(FAKE_CWD);

    let url = parse_url_or_filename(fake_cwd, "bar.html").unwrap();
    assert_eq!(url.scheme(), "file");
    assert_eq!(
        url.path_segments().unwrap().collect::<Vec<_>>(),
        ["C:", "fake", "cwd", "bar.html"]
    );
}

#[test]
#[cfg(not(target_os = "windows"))]
// Windows file paths can't contain ?
fn test_argument_parsing_special() {
    let fake_cwd = Path::new(FAKE_CWD);

    // '?' and '#' have a special meaning in URLs...
    let url = parse_url_or_filename(fake_cwd, "file:///foo/bar?baz#buzz.html").unwrap();
    assert_eq!(&*url.to_file_path().unwrap(), Path::new("/foo/bar"));
    assert_eq!(url.scheme(), "file");
    assert_eq!(
        url.path_segments().unwrap().collect::<Vec<_>>(),
        ["foo", "bar"]
    );
    assert_eq!(url.query(), Some("baz"));
    assert_eq!(url.fragment(), Some("buzz.html"));

    // but not in file names.
    let url = parse_url_or_filename(fake_cwd, "./bar?baz#buzz.html").unwrap();
    assert_eq!(
        &*url.to_file_path().unwrap(),
        Path::new("/fake/cwd/bar?baz#buzz.html")
    );
    assert_eq!(url.scheme(), "file");
    assert_eq!(
        url.path_segments().unwrap().collect::<Vec<_>>(),
        ["fake", "cwd", "bar%3Fbaz%23buzz.html"]
    );
    assert_eq!(url.query(), None);
    assert_eq!(url.fragment(), None);
}

// Helper function to test url
fn test_url(input: &str, location: &str, cmdline_if_exists: &str, cmdline_otherwise: &str) {
    assert_eq!(
        location_bar_input_to_url(input, "https://duckduckgo.com/html/?q=%s")
            .unwrap()
            .into_string(),
        location
    );
    assert_eq!(
        get_default_url(Some(input), FAKE_CWD, |_| true, &Default::default()).into_string(),
        cmdline_if_exists
    );
    assert_eq!(
        get_default_url(Some(input), FAKE_CWD, |_| false, &Default::default()).into_string(),
        cmdline_otherwise
    );
}

#[test]
#[cfg(not(target_os = "windows"))]
fn test_cmdline_and_location_bar_url() {
    test_url(
        "data:text/html,a",
        "data:text/html,a",
        "data:text/html,a",
        "data:text/html,a",
    );
    test_url(
        "servo:config",
        "servo:config",
        "servo:config",
        "servo:config",
    );
    test_url(
        "README.md",
        "https://readme.md/",
        "file:///fake/cwd/README.md",
        "https://readme.md/",
    );
    test_url(
        "nic.md",
        "https://nic.md/",
        "file:///fake/cwd/nic.md",
        "https://nic.md/",
    );
    test_url(
        "nic.md/ro",
        "https://nic.md/ro",
        "file:///fake/cwd/nic.md/ro",
        "https://nic.md/ro",
    );
    test_url(
        "foo.txt",
        "https://foo.txt/",
        "file:///fake/cwd/foo.txt",
        "https://foo.txt/",
    );
    test_url(
        "foo.txt/ro",
        "https://foo.txt/ro",
        "file:///fake/cwd/foo.txt/ro",
        "https://foo.txt/ro",
    );
    test_url(
        "resources/public_domains.txt",
        "https://resources/public_domains.txt",
        "file:///fake/cwd/resources/public_domains.txt",
        "https://resources/public_domains.txt",
    );
    test_url(
        "dragonfruit",
        "https://duckduckgo.com/html/?q=dragonfruit",
        "file:///fake/cwd/dragonfruit",
        "https://duckduckgo.com/html/?q=dragonfruit",
    );
    test_url(
        "localhost:8000",
        "http://localhost:8000/",
        "http://localhost:8000/",
        "http://localhost:8000/",
    )
}

#[test]
#[cfg(target_os = "windows")]
fn test_cmdline_and_location_bar_url() {
    test_url(
        "data:text/html,a",
        "data:text/html,a",
        "data:text/html,a",
        "data:text/html,a",
    );
    test_url(
        "servo:config",
        "servo:config",
        "servo:config",
        "servo:config",
    );
    test_url(
        "README.md",
        "https://readme.md/",
        "file:///C:/fake/cwd/README.md",
        "https://readme.md/",
    );
    test_url(
        "nic.md",
        "https://nic.md/",
        "file:///C:/fake/cwd/nic.md",
        "https://nic.md/",
    );
    test_url(
        "nic.md/ro",
        "https://nic.md/ro",
        "file:///C:/fake/cwd/nic.md/ro",
        "https://nic.md/ro",
    );
    test_url(
        "foo.txt",
        "https://foo.txt/",
        "file:///C:/fake/cwd/foo.txt",
        "https://foo.txt/",
    );
    test_url(
        "foo.txt/ro",
        "https://foo.txt/ro",
        "file:///C:/fake/cwd/foo.txt/ro",
        "https://foo.txt/ro",
    );
    test_url(
        "resources/public_domains.txt",
        "https://resources/public_domains.txt",
        "file:///C:/fake/cwd/resources/public_domains.txt",
        "https://resources/public_domains.txt",
    );
    test_url(
        "dragonfruit",
        "https://duckduckgo.com/html/?q=dragonfruit",
        "file:///C:/fake/cwd/dragonfruit",
        "https://duckduckgo.com/html/?q=dragonfruit",
    );
    test_url(
        "localhost:8000",
        "http://localhost:8000/",
        "http://localhost:8000/",
        "http://localhost:8000/",
    )
}

#[cfg(target_os = "linux")]
#[test]
fn test_cmd_and_location_bar_url() {
    test_url(
        "/dev/null",
        "file:///dev/null",
        "file:///dev/null",
        "file:///dev/null",
    );
}

/// Like [test_url] but will produce test for Windows or non Windows using `#[cfg(target_os)]` internally.
#[cfg(not(target_os = "windows"))]
fn test_url_any_os(
    input: &str,
    location: &str,
    if_exists: &str,
    _if_exists_windows: &str,
    otherwise: &str,
) {
    test_url(input, location, if_exists, otherwise);
}

#[cfg(target_os = "windows")]
fn test_url_any_os(
    input: &str,
    location: &str,
    _if_exists: &str,
    if_exists_windows: &str,
    otherwise: &str,
) {
    test_url(input, location, if_exists_windows, otherwise);
}

// https://github.com/servo/servo/issues/35754
#[test]
fn test_issue_35754() {
    test_url_any_os(
        "leah.chromebooks.lol",
        "https://leah.chromebooks.lol/",
        "file:///fake/cwd/leah.chromebooks.lol",
        "file:///C:/fake/cwd/leah.chromebooks.lol",
        "https://leah.chromebooks.lol/",
    );

    // ends with dot
    test_url_any_os(
        "leah.chromebooks.lol.",
        "https://leah.chromebooks.lol./",
        "file:///fake/cwd/leah.chromebooks.lol.",
        "file:///C:/fake/cwd/leah.chromebooks.lol.",
        "https://leah.chromebooks.lol./",
    );

    // starts with dot
    test_url_any_os(
        ".leah.chromebooks.lol",
        "https://duckduckgo.com/html/?q=.leah.chromebooks.lol",
        "file:///fake/cwd/.leah.chromebooks.lol",
        "file:///C:/fake/cwd/.leah.chromebooks.lol",
        "https://duckduckgo.com/html/?q=.leah.chromebooks.lol",
    );

    // contains spaces
    test_url_any_os(
        "3.5 kg in lb",
        "https://duckduckgo.com/html/?q=3.5%20kg%20in%20lb",
        "file:///fake/cwd/3.5%20kg%20in%20lb",
        "file:///C:/fake/cwd/3.5%20kg%20in%20lb",
        "https://duckduckgo.com/html/?q=3.5%20kg%20in%20lb",
    );

    // user-local domain
    test_url_any_os(
        "foo/bar",
        "https://foo/bar",
        "file:///fake/cwd/foo/bar",
        "file:///C:/fake/cwd/foo/bar",
        "https://foo/bar",
    );
}

#[test]
fn search_terms_stay_in_one_query_parameter() {
    let terms = "C++ & Rust #1 / 50%";
    let result = location_bar_input_to_url(terms, "https://search.example/?q=%s").unwrap();
    assert_eq!(
        result.as_url().query_pairs().collect::<Vec<_>>(),
        vec![("q".into(), terms.into())]
    );
    assert_eq!(result.as_url().fragment(), None);
}

#[cfg(not(any(target_os = "android", target_env = "ohos")))]
mod web_chrome {
    use serde_json::json;

    use crate::desktop::chrome::{AltTap, MAX_REGIONS, Surface, base64, parse_hex_color};
    use crate::prefs::{ArgumentParsingResult, parse_command_line_arguments};

    fn chrome_and_web_features(arguments: &[&str]) -> (bool, bool, bool) {
        let ArgumentParsingResult::ChromeProcess(_, preferences, shell_preferences) =
            parse_command_line_arguments(arguments)
        else {
            panic!("the arguments should parse");
        };
        (
            shell_preferences.web_chrome,
            preferences.dom_adoptedstylesheet_enabled,
            preferences.dom_intersection_observer_enabled,
        )
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_missing_file_does_not_open() {
        let (sender, receiver) = std::sync::mpsc::channel();
        let missing = std::env::temp_dir().join("armature-missing/no-such-file");
        crate::desktop::chrome::shell_open(missing.as_os_str(), move |opened| {
            sender.send(opened).unwrap();
        });
        let limit = std::time::Duration::from_secs(30);
        assert_eq!(receiver.recv_timeout(limit), Ok(false));
    }

    #[test]
    fn privacy_mode_keeps_web_chrome() {
        assert_eq!(
            chrome_and_web_features(&["--privacy-mode"]),
            (true, true, true)
        );
    }

    #[test]
    fn desktop_windows_always_use_web_chrome() {
        for arguments in [
            &[][..],
            &["https://example.org"],
            &["--web-chrome"],
            &["--webdriver=7000"],
            &["--pref", "devtools_server_enabled=true"],
        ] {
            assert_eq!(chrome_and_web_features(arguments), (true, true, true));
        }
        #[cfg(feature = "devtools")]
        assert_eq!(
            chrome_and_web_features(&["--devtools=127.0.0.1:7000"]),
            (true, true, true)
        );
    }

    #[test]
    fn pages_get_their_own_processes_unless_the_profile_says_no() {
        let folder = tempfile::tempdir().unwrap();
        let config = format!("--config-dir={}", folder.path().display());
        let runs = |argument: &[&str]| {
            let arguments = [&[config.as_str()], argument].concat();
            let ArgumentParsingResult::ChromeProcess(opts, ..) =
                parse_command_line_arguments(&*arguments)
            else {
                panic!("the arguments should parse");
            };
            opts.multiprocess
        };
        let save = |text| std::fs::write(folder.path().join("armature-chrome.json"), text);
        let default = cfg!(all(windows, feature = "multiprocess"));
        assert_eq!(runs(&[]), default);
        assert!(!runs(&["--headless"]));
        assert!(!runs(&["--single-process"]));
        assert!(runs(&["--headless", "-M"]));
        save(r#"{"settings":{"theme":"slate"}}"#).unwrap();
        assert_eq!(runs(&[]), default);
        save(r#"{"settings":{"pageProcesses":false}}"#).unwrap();
        assert!(!runs(&[]));
        assert!(runs(&["-M"]));
        save("not JSON").unwrap();
        assert_eq!(runs(&[]), default);
    }

    #[test]
    fn headless_runs_skip_web_chrome() {
        assert_eq!(
            chrome_and_web_features(&["--headless"]),
            (false, false, false)
        );
        assert!(matches!(
            parse_command_line_arguments(&["--web-chrome", "--headless"]),
            ArgumentParsingResult::ErrorParsing
        ));
    }

    #[test]
    fn a_pref_argument_still_wins_over_the_web_chrome_defaults() {
        assert_eq!(
            chrome_and_web_features(&["--pref", "dom_adoptedstylesheet_enabled=false"]),
            (true, false, true)
        );
    }

    #[test]
    fn base64_pads_as_the_standard_says() {
        // The test vectors from RFC 4648.
        for (plain, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), encoded);
        }
    }

    #[test]
    fn a_lone_alt_is_a_tap() {
        let tap = AltTap::default();
        assert!(!tap.key(true, true, false, false));
        assert!(tap.key(true, false, false, false));
        // The tap is spent once it has been reported.
        assert!(!tap.key(true, false, false, false));
    }

    #[test]
    fn alt_used_as_a_modifier_is_not_a_tap() {
        let tap = AltTap::default();
        // Alt+Left: another key goes down while Alt is held.
        tap.key(true, true, false, false);
        tap.key(false, true, false, false);
        tap.key(false, false, false, false);
        assert!(!tap.key(true, false, false, false));

        // Ctrl+Alt: another modifier is already down.
        tap.key(true, true, false, true);
        assert!(!tap.key(true, false, false, false));

        // Alt held long enough to repeat.
        tap.key(true, true, false, false);
        tap.key(true, true, true, false);
        assert!(!tap.key(true, false, false, false));

        // A click or losing the window while Alt is down.
        tap.key(true, true, false, false);
        tap.cancel();
        assert!(!tap.key(true, false, false, false));
    }

    #[test]
    fn surface_requests_are_read_defensively() {
        let bar = Surface::from_request(&json!({"anchor": "center", "width": 640, "height": 473}));
        assert_eq!(
            bar,
            Surface {
                centered: true,
                at: None,
                width: 640.0,
                height: Some(473.0),
                ..Surface::default()
            }
        );

        let drawer =
            Surface::from_request(&json!({"width": 280, "height": "full", "reserve": true}));
        assert_eq!(
            drawer,
            Surface {
                centered: false,
                at: None,
                width: 280.0,
                height: None,
                reserve: true,
                ..Surface::default()
            }
        );

        // Nothing to show, and nonsense from the page, both leave the page the whole window.
        assert_eq!(Surface::from_request(&json!({})), Surface::default());
        let hostile = Surface::from_request(&json!({"width": -5, "height": 1e12}));
        assert_eq!(hostile.width, 0.0);
        assert_eq!(hostile.height, Some(8192.0));

        let classic = Surface::from_request(&json!({
            "width": 1280, "height": "full",
            "regions": [{"x": 0, "y": 0, "width": 1280, "height": 40}, {"x": -3, "width": "wide"}],
            "inset": {"top": 40, "left": 1e12},
        }));
        assert_eq!(classic.regions[0], Some((0.0, 0.0, 1280.0, 40.0)));
        assert_eq!(classic.regions[1], Some((0.0, 0.0, 0.0, 0.0)));
        assert_eq!(classic.regions[2], None);
        assert_eq!(classic.inset, (40.0, 8192.0));

        let many: Vec<_> = (0..20)
            .map(|x| json!({"x": x, "width": 1, "height": 1}))
            .collect();
        let many = Surface::from_request(&json!({"width": 100, "height": 100, "regions": many}));
        assert_eq!(many.regions.len(), MAX_REGIONS);
        assert_eq!(many.regions[MAX_REGIONS - 1], Some((7.0, 0.0, 1.0, 1.0)));
        for nonsense in [json!("all"), json!([]), json!({"x": 1})] {
            let surface = Surface::from_request(&json!({"width": 100, "regions": nonsense}));
            assert_eq!(surface.regions, Surface::default().regions);
        }
    }

    #[test]
    fn regions_are_clipped_to_their_surface() {
        let whole =
            Surface::from_request(&json!({"anchor": "center", "width": 640, "height": 400}));
        assert_eq!(
            whole.regions_in(1280.0, 800.0),
            [(320.0, 0.0, 640.0, 400.0)]
        );
        assert!(Surface::default().regions_in(1280.0, 800.0).is_empty());

        let classic = Surface::from_request(&json!({
            "width": 1280, "height": "full",
            "regions": [
                {"x": 0, "y": 0, "width": 1280, "height": 40},
                {"x": 0, "y": 40, "width": 240, "height": 2000},
                {"x": 1200, "y": 700, "width": 200, "height": 200},
                {"x": 1300, "y": 0, "width": 50, "height": 50},
                {"x": 10, "y": 10, "width": 0, "height": 50},
            ],
        }));
        assert_eq!(classic.rect_in(1280.0, 800.0), (0.0, 0.0, 1280.0, 800.0));
        assert_eq!(
            classic.regions_in(1280.0, 800.0),
            [
                (0.0, 0.0, 1280.0, 40.0),
                (0.0, 40.0, 240.0, 760.0),
                (1200.0, 700.0, 80.0, 100.0),
            ]
        );

        // Regions that all fall outside the surface draw nothing, not the whole surface.
        let outside = Surface::from_request(&json!({
            "width": 100, "height": 100, "regions": [{"x": 200, "y": 0, "width": 5, "height": 5}],
        }));
        assert!(outside.regions_in(1280.0, 800.0).is_empty());

        // Regions move with a surface that is not at the window's corner.
        let popup = Surface::from_request(&json!({
            "anchor": "at", "x": 100, "y": 50, "width": 200, "height": 280,
            "regions": [{"x": 10, "y": 20, "width": 30, "height": 40}],
        }));
        assert_eq!(popup.regions_in(1280.0, 800.0), [(110.0, 70.0, 30.0, 40.0)]);
    }

    #[test]
    fn the_page_starts_past_the_insets() {
        assert_eq!(Surface::default().page_origin_in(1280.0, 800.0), (0.0, 0.0));
        let overlay = Surface::from_request(&json!({"width": 280, "height": "full"}));
        assert_eq!(overlay.page_origin_in(1280.0, 800.0), (0.0, 0.0));
        let drawer =
            Surface::from_request(&json!({"width": 280, "height": "full", "reserve": true}));
        assert_eq!(drawer.page_origin_in(1280.0, 800.0), (280.0, 0.0));
        assert_eq!(drawer.page_origin_in(200.0, 800.0), (200.0, 0.0));

        let classic = Surface::from_request(&json!({
            "width": 1280, "height": "full", "inset": {"top": 40, "left": 240},
        }));
        assert_eq!(classic.page_origin_in(1280.0, 800.0), (240.0, 40.0));
        assert_eq!(classic.page_origin_in(100.0, 30.0), (100.0, 30.0));
        let toolbar = Surface::from_request(&json!({"inset": {"top": 40}}));
        assert_eq!(toolbar.page_origin_in(1280.0, 800.0), (0.0, 40.0));
    }

    #[test]
    fn a_surface_never_leaves_the_window() {
        let bar = Surface {
            centered: true,
            at: None,
            width: 640.0,
            height: Some(473.0),
            ..Surface::default()
        };
        assert_eq!(bar.rect_in(1280.0, 800.0), (320.0, 0.0, 640.0, 473.0));
        // A window narrower and shorter than the bar clips it to the window.
        assert_eq!(bar.rect_in(500.0, 300.0), (0.0, 0.0, 500.0, 300.0));

        let drawer = Surface {
            centered: false,
            at: None,
            width: 280.0,
            height: None,
            reserve: true,
            ..Surface::default()
        };
        assert_eq!(drawer.rect_in(1280.0, 800.0), (0.0, 0.0, 280.0, 800.0));

        assert_eq!(
            Surface::default().rect_in(1280.0, 800.0),
            (0.0, 0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn a_popup_opens_at_its_point_and_stays_inside_the_window() {
        let menu = Surface::from_request(
            &json!({"anchor": "at", "x": 100, "y": 50, "width": 200, "height": 280}),
        );
        assert_eq!(menu.at, Some((100.0, 50.0)));
        assert_eq!(menu.rect_in(1280.0, 800.0), (100.0, 50.0, 200.0, 280.0));
        // Opened near the bottom-right corner, it moves up and left to fit.
        let corner = Surface {
            at: Some((1200.0, 700.0)),
            ..menu
        };
        assert_eq!(corner.rect_in(1280.0, 800.0), (1080.0, 520.0, 200.0, 280.0));
        // Without a point it falls back to the left edge.
        let pointless =
            Surface::from_request(&json!({"anchor": "at", "width": 200, "height": 280}));
        assert_eq!(pointless.at, None);
    }

    #[test]
    fn colour_answers_are_read_strictly() {
        let color = parse_hex_color("#c0ffee").unwrap();
        assert_eq!((color.red, color.green, color.blue), (0xc0, 0xff, 0xee));
        for bad in ["c0ffee", "#c0ffe", "#c0ffeee", "#gg0000", "#ééé", ""] {
            assert!(parse_hex_color(bad).is_none(), "{bad}");
        }
    }
}

#[test]
fn test_url_ipv4_address_uses_http() {
    let result = location_bar_input_to_url("my_nas:5000", "").unwrap();
    assert_eq!(result.as_str(), "http://my_nas:5000/");
    let result = location_bar_input_to_url("3dprinter:80/a", "").unwrap();
    assert_eq!(result.as_str(), "http://3dprinter/a");
    let result = location_bar_input_to_url("12:30", "https://s.test/?q=%s").unwrap();
    assert_eq!(result.as_str(), "https://s.test/?q=12%3A30");

    let result = location_bar_input_to_url("nas:5000/files?a=1", "").unwrap();
    assert_eq!(result.as_str(), "http://nas:5000/files?a=1");
    let result = location_bar_input_to_url("python:3.12", "https://search.example/?q=%s").unwrap();
    assert_eq!(result.as_str(), "https://search.example/?q=python%3A3.12");
    let result = location_bar_input_to_url("192.168.1.1:8080/setup", "").unwrap();
    assert_eq!(result.as_str(), "http://192.168.1.1:8080/setup");
    let result = location_bar_input_to_url("1.example.com/a", "").unwrap();
    assert_eq!(result.as_str(), "https://1.example.com/a");
}

#[test]
fn test_url_host_and_port_keep_query() {
    let opened = |input| {
        location_bar_input_to_url(input, "https://search.example/?q=%s")
            .unwrap()
            .as_str()
            .to_owned()
    };
    assert_eq!(
        opened("localhost:8000/a?b=1#c"),
        "http://localhost:8000/a?b=1#c"
    );
    assert_eq!(
        opened("nas.example.com:81/?q"),
        "http://nas.example.com:81/?q"
    );
}

#[test]
fn test_download_file_names() {
    let name = crate::parser::download_file_name;
    assert_eq!(name("report.pdf"), "report.pdf");
    assert_eq!(name("R%C3%A9sum%C3%A9%20(final).pdf"), "Résumé (final).pdf");
    assert_eq!(name("100%25%zz.txt"), "100%%zz.txt");
    assert_eq!(name("..%2F..%5Cevil.exe"), "_.._evil.exe");
    assert_eq!(name("fdp.%E2%80%AEexe"), "fdp._exe");
    assert_eq!(name("nul.txt"), "_nul.txt");
    assert_eq!(name("%2E%2E"), "download");
    let long = name(&format!("{}.pdf", "a".repeat(300)));
    assert_eq!((long.len(), long.ends_with(".pdf")), (104, true));
}

#[test]
fn test_url_words_with_colon_are_searched() {
    let searched = |input| {
        let url = location_bar_input_to_url(input, "https://search.example/?q=%s").unwrap();
        url.as_str().starts_with("https://search.example/")
    };
    assert!(searched("foo:bar"));
    assert!(searched("todo: buy milk"));
    assert!(!searched("user:secret@example.com"));
    let path = location_bar_input_to_url(r"C:\pages\a b.html", "https://search.example/?q=%s");
    assert_eq!(path.unwrap().as_str(), "file:///C:/pages/a%20b.html");
    let share = location_bar_input_to_url(r"\\server\pages\a.html", "https://search.example/?q=%s");
    assert_eq!(share.unwrap().as_str(), "file://server/pages/a.html");
    assert!(!searched("servo:newtab"));
    assert!(!searched("data:text/html,hi"));
    assert!(!searched("localhost:8000"));
}

#[test]
fn test_built_in_pages_have_the_name_of_the_browser() {
    let load = |input: &str| {
        location_bar_input_to_url(input, "https://search.example/?q=%s")
            .map(|url| url.into_string())
    };
    for input in ["armature:preferences#ai", " Armature:preferences#ai "] {
        assert_eq!(load(input).as_deref(), Some("servo:preferences#ai"));
    }
    assert_eq!(load("servo:config").as_deref(), Some("servo:config"));
    let searched = load("armature: a sculpture").unwrap();
    assert!(
        searched.starts_with("https://search.example/"),
        "{searched}"
    );
}
