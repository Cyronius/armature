/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Who issued a site's certificate and until when it is valid, for the site card.

use std::io::Write as _;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde_json::{Value, json};

/// Only reads the certificate: the engine already verified it when it loaded the page, and
/// nothing is sent over this connection.
#[derive(Debug)]
struct ReadOnly(Arc<rustls::crypto::CryptoProvider>);

impl ServerCertVerifier for ReadOnly {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// Connect to `host:port`, finish the handshake and describe the certificate the site presents.
pub(crate) fn describe(host: &str, port: u16) -> Result<Value, String> {
    let provider = rustls::crypto::CryptoProvider::get_default()
        .cloned()
        .ok_or("No crypto provider")?;
    let config = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|error| error.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(ReadOnly(provider)))
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(|error| error.to_string())?;
    let mut connection =
        rustls::ClientConnection::new(Arc::new(config), name).map_err(|error| error.to_string())?;
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or("No address")?;
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| error.to_string())?;
    while connection.is_handshaking() {
        connection
            .complete_io(&mut socket)
            .map_err(|error| error.to_string())?;
    }
    let certificate = connection
        .peer_certificates()
        .and_then(|chain| chain.first())
        .ok_or("No certificate")?
        .to_vec();
    connection.send_close_notify();
    let _ = connection.complete_io(&mut socket);
    let _ = socket.flush();
    let (issuer, expires) = read(&certificate).ok_or("Unreadable certificate")?;
    Ok(json!({ "issuer": issuer, "expires": expires }))
}

/// One DER element: its tag, its contents and what follows it.
fn element(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (first as usize, rest)
    } else {
        let count = (first & 0x7f) as usize;
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let length = rest[..count]
            .iter()
            .fold(0usize, |total, &byte| (total << 8) | byte as usize);
        (length, &rest[count..])
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// The issuer's organisation (or common name) and the end of validity as `YYYY-MM-DD`.
fn read(der: &[u8]) -> Option<(String, String)> {
    let (_, certificate, _) = element(der)?;
    let (_, mut fields, _) = element(certificate)?;
    let mut next = || {
        let (tag, contents, rest) = element(fields)?;
        fields = rest;
        Some((tag, contents))
    };
    // The optional [0] version comes before the serial number.
    if next()?.0 == 0xa0 {
        next()?;
    }
    let _signature = next()?;
    let (_, issuer) = next()?;
    let (_, validity) = next()?;
    let (_, _, after) = element(validity)?;
    let (kind, not_after, _) = element(after)?;
    let time = std::str::from_utf8(not_after).ok()?;
    // UTCTime has a two-digit year; GeneralizedTime has four.
    let (year, rest) = if kind == 0x17 {
        let short: u32 = time.get(..2)?.parse().ok()?;
        (
            if short >= 50 {
                1900 + short
            } else {
                2000 + short
            },
            time.get(2..)?,
        )
    } else {
        (time.get(..4)?.parse().ok()?, time.get(4..)?)
    };
    let expires = format!("{year:04}-{}-{}", rest.get(..2)?, rest.get(2..4)?);
    let (mut organisation, mut common) = (None, None);
    let mut names = issuer;
    while let Some((_, set, rest)) = element(names) {
        names = rest;
        let (_, attribute, _) = element(set)?;
        let (_, oid, value) = element(attribute)?;
        let (_, text, _) = element(value)?;
        let text = String::from_utf8_lossy(text).into_owned();
        match oid {
            [0x55, 0x04, 0x0a] => organisation = Some(text),
            [0x55, 0x04, 0x03] => common = Some(text),
            _ => {},
        }
    }
    Some((organisation.or(common)?, expires))
}
