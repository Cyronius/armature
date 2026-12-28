/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs;

use embedder_traits::user_contents::RunAt;
use tempfile::TempDir;
use url::Url;

use crate::{Background, Extension, inner_file};

fn folder(files: &[(&str, &str)]) -> TempDir {
    let folder = TempDir::new().unwrap();
    for (path, content) in files {
        let path = folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    folder
}

fn load(files: &[(&str, &str)]) -> Result<Extension, String> {
    Extension::load_folder(folder(files).path(), "de-AT").map_err(|error| error.0)
}

fn load_manifest(manifest: &str) -> Result<Extension, String> {
    load(&[("manifest.json", manifest)])
}

#[test]
fn version_2() {
    let extension = load_manifest(
        "\u{feff}{
        // A comment, as many extensions have.
        \"manifest_version\": 2, \"name\": \"Test\", \"version\": \"1.0\",
        \"applications\": {\"gecko\": {\"id\": \"test@example.org\"}},
        \"permissions\": [\"storage\", \"*://*.example.org/*\", \"proxy\"],
        \"background\": {\"scripts\": [\"a.js\", \"b.js\"], \"persistent\": false},
        \"web_accessible_resources\": [\"img/*.png\"],
        \"content_scripts\": [{\"matches\": [\"https://a.test/*\"], \"js\": [\"c.js\"], \"run_at\": \"document_start\"}],
        \"sidebar_action\": {}
        }",
    )
    .unwrap();
    assert_eq!(extension.id, "test@example.org");
    let manifest = &extension.manifest;
    assert!(manifest.permissions.contains("storage"));
    assert!(manifest.hosts[0].matches(&Url::parse("https://www.example.org/").unwrap()));
    assert_eq!(
        manifest.background,
        Some(Background::Scripts {
            files: vec!["a.js".into(), "b.js".into()],
            module: false
        })
    );
    assert_eq!(manifest.content_scripts[0].run_at, RunAt::DocumentStart);
    let page = Url::parse("https://b.test/").unwrap();
    assert!(manifest.web_accessible[0].allows("/img/a.png", &page));
    assert!(!manifest.web_accessible[0].allows("/a.js", &page));
    assert!(!manifest.is_persistent);
    assert_eq!(extension.warnings.len(), 2, "{:?}", extension.warnings);
}

#[test]
fn version_3() {
    let extension = load_manifest(
        r#"{"manifest_version": 3, "name": "Test", "version": "1.01",
        "permissions": ["alarms", "*://a.test/*"], "host_permissions": ["*://b.test/*"],
        "background": {"service_worker": "sw.js", "type": "module"},
        "web_accessible_resources": [{"resources": ["x.js"], "matches": ["https://a.test/*"]}],
        "content_scripts": [
            {"matches": ["https://a.test/*"], "css": ["a.css"], "all_frames": true},
            {"matches": ["https://a.test/*"], "js": ["a.js"], "world": "MAIN"},
            {"matches": ["https://a.test/*"], "js": ["a.js"], "exclude_matches": ["wrong"]},
            {"matches": ["servo://*/*"], "js": ["a.js"]},
            {"matches": ["wrong"], "js": ["a.js"]}]}"#,
    )
    .unwrap();
    let manifest = &extension.manifest;
    // A pattern under `permissions` gives nothing in version 3.
    assert_eq!(manifest.hosts.len(), 1);
    assert_eq!(manifest.content_scripts.len(), 1);
    assert_eq!(manifest.content_scripts[0].run_at, RunAt::DocumentIdle);
    assert!(manifest.content_scripts[0].filter.all_frames);
    let [a, b] = ["https://a.test/", "https://b.test/"].map(|url| Url::parse(url).unwrap());
    assert!(manifest.web_accessible[0].allows("x.js", &a));
    assert!(!manifest.web_accessible[0].allows("x.js", &b));
    assert!(extension.id.ends_with("@temporary-addon"));
}

#[test]
fn mistakes() {
    for (manifest, message) in [
        ("[]", "object"),
        ("{", "JSON"),
        (r#"{"name": "a", "version": "1"}"#, "manifest_version"),
        (
            r#"{"manifest_version": 4, "name": "a", "version": "1"}"#,
            "2 and 3",
        ),
        (r#"{"manifest_version": 3, "version": "1"}"#, "name"),
        (
            r#"{"manifest_version": 3, "name": "a", "version": "1.x"}"#,
            "version",
        ),
        (
            r#"{"manifest_version": 3, "name": "a", "version": "1.2.3.4.5"}"#,
            "version",
        ),
    ] {
        let error = load_manifest(manifest).err().unwrap();
        assert!(error.contains(message), "{error}");
    }
    let odd = load_manifest(
        r#"{"manifest_version": 3, "name": "a", "version": "1", "permissions": "storage",
        "background": 1, "content_scripts": [1, {"matches": [1]}],
        "browser_specific_settings": {"gecko": {"id": "../../x"}}}"#,
    )
    .unwrap();
    assert!(odd.manifest.permissions.is_empty() && odd.manifest.content_scripts.is_empty());
    assert!(odd.id.ends_with("@temporary-addon"));
}

#[test]
fn messages() {
    let extension = load(&[
        (
            "manifest.json",
            r#"{"manifest_version": 3, "name": "__MSG_Name__ __MSG_none__", "version": "1", "default_locale": "en"}"#,
        ),
        (
            "_locales/en/messages.json",
            r#"{"name": {"message": "Name"}, "price": {"message": "$SUM$ costs $$$1, $rest$ $5 $",
            "placeholders": {"sum": {"content": "[$2]"}}}}"#,
        ),
        ("_locales/de/messages.json", r#"{"NAME": {"message": "Naam"}}"#),
    ])
    .unwrap();
    assert_eq!(extension.manifest.name, "Naam __MSG_none__");
    assert_eq!(
        extension.messages.texts()["price"],
        "[$2] costs $$$1,  $5 $"
    );
    assert_eq!(extension.messages.get("PRICE").unwrap(), "[] costs $,   $");
    assert_eq!(extension.messages.localize_text("__MSG_"), "__MSG_");
}

#[test]
fn files_stay_inside() {
    let outside = folder(&[("secret.txt", "x"), ("in/a.js", "a"), ("in/d/b.js", "b")]);
    let inside = outside.path().join("in").canonicalize().unwrap();
    for path in ["a.js", "/a.js", "./d/b.js", "d//b.js"] {
        assert!(inner_file(&inside, path).is_ok(), "{path}");
    }
    let absolute = outside.path().join("secret.txt");
    for path in [
        "../secret.txt",
        "d/../../secret.txt",
        "..\\secret.txt",
        "a.js:stream",
        "a.js::$DATA",
        "C:/Windows/win.ini",
        "//server/share",
        "d",
        "",
        "missing.js",
        absolute.to_str().unwrap(),
    ] {
        assert!(inner_file(&inside, path).is_err(), "{path}");
    }
}
