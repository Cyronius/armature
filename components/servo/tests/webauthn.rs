/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

mod common;

use std::future::{Future, ready};
use std::pin::Pin;
use std::rc::Rc;
use std::time::{Duration, Instant};

use http::{HeaderName, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::protocol_handler::{
    DoneChannel, FetchContext, ProtocolHandler, ProtocolRegistry, Request, ResourceFetchTiming,
    Response, ResponseBody,
};
use servo::{
    EmbedderControl, JSValue, MouseButton, Preferences, WebAuthnOperation, WebAuthnPrompt,
    WebAuthnRequest, WebAuthnResponse, WebView, WebViewBuilder,
};
use webrender_api::units::DevicePoint;

use crate::common::{
    ServoTest, WebViewDelegateImpl, click_at_point, evaluate_javascript,
    show_webview_and_wait_for_rendering_to_be_ready,
};

struct PreferencesProtocol;

impl ProtocolHandler for PreferencesProtocol {
    fn privileged_paths(&self) -> &'static [&'static str] {
        &["preferences"]
    }

    fn is_fetchable(&self) -> bool {
        true
    }

    fn load(
        &self,
        request: &mut Request,
        _: &mut DoneChannel,
        _: &FetchContext,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        let url = request.current_url();
        let (body, content_type): (&[u8], _) = match url.path() {
            "preferences" => (
                include_bytes!("../../../resources/resource_protocol/preferences.html"),
                "text/html",
            ),
            "experimental-preferences" => (b"[]", "application/json"),
            "default-user-agent" => (br#""Armature test""#, "application/json"),
            _ => (b"", "text/plain"),
        };
        let mut response = Response::new(url, ResourceFetchTiming::new(request.timing_type()));
        response.headers.insert(
            HeaderName::from_static("content-type"),
            HeaderValue::from_static(content_type),
        );
        *response.body.lock() = ResponseBody::Done(body.to_vec());
        Box::pin(ready(response))
    }
}

fn wait_for_prompt(test: &ServoTest, delegate: &WebViewDelegateImpl) -> WebAuthnPrompt {
    let deadline = Instant::now() + Duration::from_secs(10);
    test.spin(|| {
        assert!(
            Instant::now() < deadline,
            "WebAuthn prompt was not delivered"
        );
        delegate.controls_shown.borrow().is_empty()
    });
    match delegate.controls_shown.borrow_mut().remove(0) {
        EmbedderControl::WebAuthn(prompt) => prompt,
        _ => panic!("expected a WebAuthn prompt"),
    }
}

fn eval(test: &ServoTest, webview: &WebView, script: &str) -> JSValue {
    evaluate_javascript(test, webview.clone(), script).unwrap()
}

fn wait_for_value(test: &ServoTest, webview: &WebView, expected: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    test.spin(|| {
        let result = eval(test, webview, "globalThis.authResult");
        assert!(
            Instant::now() < deadline,
            "Unexpected WebAuthn result: {result:?}"
        );
        result != JSValue::String(expected.into())
    });
}

#[test]
fn webauthn_ceremonies_route_to_the_embedder_and_preserve_abort_reason() {
    let test = ServoTest::new_with_builder(|builder| {
        let mut protocols = ProtocolRegistry::default();
        protocols.register("servo", PreferencesProtocol).unwrap();
        builder
            .protocol_registry(protocols)
            .preferences(Preferences {
                dom_credential_management_enabled: true,
                dom_webauthn_platform_available: true,
                network_http_proxy_uri: String::new(),
                network_https_proxy_uri: String::new(),
                ..Preferences::default()
            })
    });
    let delegate = Rc::new(WebViewDelegateImpl::default());
    let (server, url) = make_server(
        |_: HyperRequest<Incoming>, response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            response.headers_mut().insert(
                HeaderName::from_static("content-type"),
                HeaderValue::from_static("text/html"),
            );
            *response.body_mut() =
                make_body(b"<!doctype html><title>Passkey test</title>".to_vec());
        },
    );
    let mut url = url.url().into_url();
    url.set_host(Some("localhost")).unwrap();
    let webview = WebViewBuilder::new(test.servo(), test.rendering_context.clone())
        .delegate(delegate.clone())
        .url(url.clone())
        .build();
    let deadline = Instant::now() + Duration::from_secs(10);
    test.spin(|| {
        assert!(Instant::now() < deadline, "Test page did not load");
        !delegate.load_status_changed.get() || webview.url().as_ref() != Some(&url)
    });

    eval(
        &test,
        &webview,
        r#"
        globalThis.registration = {
          rp: { id: "localhost", name: "Test" },
          user: { id: Uint8Array.of(2), name: "Account", displayName: "Account" },
          challenge: Uint8Array.of(1),
          pubKeyCredParams: [{ type: "public-key", alg: -7 }],
          authenticatorSelection: { residentKey: "required" },
          extensions: { credProps: true },
        };
        navigator.credentials.create({ publicKey: registration }).then(
          credential => globalThis.authResult = [
            credential instanceof PublicKeyCredential,
            credential.response instanceof AuthenticatorAttestationResponse,
            credential.rawId === credential.rawId,
            credential.type, credential.id,
            credential.getClientExtensionResults().credProps.rk,
            JSON.parse(new TextDecoder().decode(credential.response.clientDataJSON)).type,
          ].join(","),
          error => globalThis.authResult = error.name,
        );
        undefined;
    "#,
    );
    let prompt = wait_for_prompt(&test, &delegate);
    match prompt.request() {
        WebAuthnRequest::Credential {
            origin,
            rp_id,
            operation:
                WebAuthnOperation::Create {
                    user_handle,
                    discoverable,
                    ..
                },
            ..
        } => {
            assert_eq!(origin, &url.origin().ascii_serialization());
            assert_eq!(rp_id, "localhost");
            assert_eq!(user_handle, &[2]);
            assert!(*discoverable);
        },
        _ => panic!("expected a registration request"),
    }
    prompt.respond(Ok(WebAuthnResponse::Created {
        credential_id: vec![3],
        authenticator_data: vec![4],
        attestation_object: vec![5],
        public_key: Some(vec![6]),
        public_key_algorithm: -7,
        transports: vec!["internal".into()],
        discoverable: true,
    }));
    wait_for_value(
        &test,
        &webview,
        "true,true,true,public-key,Aw,true,webauthn.create",
    );

    eval(
        &test,
        &webview,
        r#"
        navigator.credentials.get({
          publicKey: {
            challenge: Uint8Array.of(1),
            allowCredentials: [{ id: Uint8Array.of(3), type: "public-key" }],
          },
        }).then(
          credential => globalThis.authResult = [
            credential.response instanceof AuthenticatorAssertionResponse,
            credential.response.signature.byteLength,
            credential.response.userHandle.byteLength,
            JSON.parse(new TextDecoder().decode(credential.response.clientDataJSON)).type,
          ].join(","),
          error => globalThis.authResult = error.name,
        );
        undefined;
    "#,
    );
    let prompt = wait_for_prompt(&test, &delegate);
    assert!(matches!(
        prompt.request(),
        WebAuthnRequest::Credential {
            operation: WebAuthnOperation::Get { allow_credentials, .. }, ..
        } if allow_credentials == &vec![vec![3]]
    ));
    prompt.respond(Ok(WebAuthnResponse::Assertion {
        credential_id: vec![3],
        authenticator_data: vec![4],
        signature: vec![5],
        user_handle: Some(vec![2]),
    }));
    wait_for_value(&test, &webview, "true,1,1,webauthn.get");

    eval(
        &test,
        &webview,
        r#"
        navigator.credentials.get({
          publicKey: { challenge: Uint8Array.of(1), rpId: "example.org" },
        }).catch(error => globalThis.authResult = error.name);
        undefined;
    "#,
    );
    wait_for_value(&test, &webview, "SecurityError");
    assert!(delegate.controls_shown.borrow().is_empty());

    eval(
        &test,
        &webview,
        r#"
        globalThis.controller = new AbortController();
        navigator.credentials.get({
          publicKey: { challenge: Uint8Array.of(1) }, signal: controller.signal,
        }).catch(error => globalThis.authResult = String(error));
        undefined;
    "#,
    );
    let prompt = wait_for_prompt(&test, &delegate);
    eval(
        &test,
        &webview,
        "controller.abort('cancel pending passkey'); undefined",
    );
    wait_for_value(&test, &webview, "cancel pending passkey");
    drop(prompt);

    eval(
        &test,
        &webview,
        r#"
        navigator.credentials.get({
          publicKey: { challenge: Uint8Array.of(1) },
        }).catch(() => {});
        undefined;
    "#,
    );
    let prompt = wait_for_prompt(&test, &delegate);
    let hidden = delegate.number_of_controls_hidden.get();
    let mut next_url = url.clone();
    next_url.set_path("/new-document");
    webview.load(next_url);
    let deadline = Instant::now() + Duration::from_secs(10);
    test.spin(|| {
        assert!(
            Instant::now() < deadline,
            "navigation did not dismiss the passkey dialog"
        );
        delegate.number_of_controls_hidden.get() == hidden
    });
    drop(prompt);

    let preferences_url = url::Url::parse("servo:preferences").unwrap();
    webview.load(preferences_url.clone());
    let deadline = Instant::now() + Duration::from_secs(10);
    test.spin(|| {
        assert!(
            Instant::now() < deadline,
            "browser preferences did not load"
        );
        webview.url().as_ref() != Some(&preferences_url)
    });
    show_webview_and_wait_for_rendering_to_be_ready(&test, &webview, &delegate);
    assert_eq!(
        eval(
            &test,
            &webview,
            r#"
            try { navigator.servo.openPasskeySettings(); "opened" }
            catch (e) { e.name }
        "#
        ),
        JSValue::String("NotAllowedError".into())
    );
    let mut coordinates = JSValue::Undefined;
    let deadline = Instant::now() + Duration::from_secs(10);
    while matches!(coordinates, JSValue::Undefined) {
        assert!(
            Instant::now() < deadline,
            "the Security section did not render"
        );
        coordinates = eval(
            &test,
            &webview,
            r#"
            (() => {
                const button = document.querySelector('[aria-labelledby=security-heading] #passkey-settings');
                const rect = button.getBoundingClientRect();
                if (rect.width > 0 && button.onclick)
                    return [rect.x + rect.width / 2, rect.y + rect.height / 2];
            })()
        "#,
        );
    }
    let JSValue::Array(coordinates) = coordinates else {
        panic!("expected passkey settings button coordinates");
    };
    let [JSValue::Number(x), JSValue::Number(y)] = coordinates.as_slice() else {
        panic!("expected two passkey settings button coordinates");
    };
    click_at_point(
        &webview,
        DevicePoint::new(*x as f32, *y as f32),
        MouseButton::Primary,
    );
    let prompt = wait_for_prompt(&test, &delegate);
    assert!(matches!(prompt.request(), WebAuthnRequest::Setup));
    let hidden = delegate.number_of_controls_hidden.get();
    webview.load(url);
    let deadline = Instant::now() + Duration::from_secs(10);
    test.spin(|| {
        assert!(
            Instant::now() < deadline,
            "navigation did not dismiss passkey setup"
        );
        delegate.number_of_controls_hidden.get() == hidden
    });
    drop(prompt);
    server.close();
}
