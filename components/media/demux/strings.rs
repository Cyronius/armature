/*
 * Copyright (c) 2026-present, the Ladybird developers.
 *
 * SPDX-License-Identifier: BSD-2-Clause
 */
// Ported from Ladybird Libraries/LibIPC/Rust/src/wire.rs (BSD-2-Clause, see LICENSE_LADYBIRD). xfail-license

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Utf8String(String);

impl Utf8String {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, std::string::FromUtf8Error> {
        String::from_utf8(bytes).map(Self)
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    pub fn as_str(&self) -> Result<&str, std::str::Utf8Error> {
        Ok(&self.0)
    }
}

impl From<&str> for Utf8String {
    fn from(string: &str) -> Self {
        Self(string.to_owned())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Utf16String(pub Vec<u16>);

impl From<&str> for Utf16String {
    fn from(string: &str) -> Self {
        Self(string.encode_utf16().collect())
    }
}

impl Utf16String {
    pub fn to_string_lossy(&self) -> String {
        String::from_utf16_lossy(&self.0)
    }
}
