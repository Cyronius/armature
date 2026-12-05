/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![deny(unsafe_code)]

mod font_descriptor;
mod font_identifier;
mod font_template;
mod system_font_service_proxy;

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

pub use font_descriptor::*;
pub use font_identifier::*;
pub use font_template::*;
use malloc_size_of_derive::MallocSizeOf;
pub use memmap2::Mmap;
use serde::{Deserialize, Serialize};
use servo_arc::Arc as ServoArc;
use servo_base::generic_channel::GenericSharedMemory;
use style::font_face::Descriptors;
use style::stylesheets::LockedFontFaceRule;
pub use system_font_service_proxy::*;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum WebFontLoadEvent {
    LoadedSuccessfully,
    UnblockedFontReadyPromise,
}

pub type StylesheetWebFontLoadFinishedCallback =
    Arc<dyn Fn(WebFontLoadEvent) + Send + Sync + 'static>;

/// The baseline positions of the font's `BASE` table, in font design units.
///
/// The OpenType Sanitizer used for web fonts does not support the `BASE` table
/// and drops it, so these values are extracted from the original font data
/// before sanitization and carried alongside the sanitized data.
#[derive(Clone, Copy, Debug, Default, Deserialize, MallocSizeOf, PartialEq, Serialize)]
pub struct FontBaselineOffsets {
    /// The alphabetic baseline, relative to the alphabetic baseline (usually 0).
    pub alphabetic: i16,
    pub hanging: i16,
    pub ideographic_over: i16,
    pub ideographic_under: i16,
    pub ideographic_ink_over: i16,
    pub ideographic_ink_under: i16,
}

#[derive(Clone, MallocSizeOf)]
enum FontDataStorage {
    MemoryMapped(#[conditional_malloc_size_of] Arc<Mmap>),
    SharedMemory(#[conditional_malloc_size_of] Arc<GenericSharedMemory>),
}

#[derive(Serialize, Deserialize)]
struct SerializableFontData(Arc<GenericSharedMemory>, Option<FontBaselineOffsets>);

impl From<FontData> for SerializableFontData {
    fn from(value: FontData) -> Self {
        let storage = match value.storage {
            FontDataStorage::MemoryMapped(mmap) => GenericSharedMemory::from_bytes(&mmap),
            FontDataStorage::SharedMemory(generic_shared_memory) => {
                (*generic_shared_memory).clone()
            },
        };
        SerializableFontData(Arc::new(storage), value.baselines)
    }
}

impl From<SerializableFontData> for FontData {
    fn from(value: SerializableFontData) -> Self {
        FontData {
            storage: FontDataStorage::SharedMemory(value.0),
            baselines: value.1,
        }
    }
}

/// A data structure to store data for fonts. Data is stored internally in an
/// [`GenericSharedMemory`] handle, so that it can be sent without serialization
/// across IPC channels.
#[derive(Clone, Deserialize, Serialize, MallocSizeOf)]
#[serde(from = "SerializableFontData", into = "SerializableFontData")]
pub struct FontData {
    storage: FontDataStorage,
    baselines: Option<FontBaselineOffsets>,
}

impl FontData {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self::from_vec(bytes.to_vec())
    }

    pub fn from_mmap(mmap: Mmap) -> Self {
        Self {
            storage: FontDataStorage::MemoryMapped(Arc::new(mmap)),
            baselines: None,
        }
    }

    pub fn as_ipc_shared_memory(self) -> Arc<GenericSharedMemory> {
        match self.storage {
            FontDataStorage::MemoryMapped(mmap) => Arc::new(GenericSharedMemory::from_bytes(&mmap)),
            FontDataStorage::SharedMemory(generic_shared_memory) => generic_shared_memory,
        }
    }

    /// This is in single process mode more efficient because we do not have to copy the vector.
    pub fn from_vec(bytes: Vec<u8>) -> Self {
        Self::from_vec_with_baselines(bytes, None)
    }

    /// Create font data from raw bytes, carrying baseline positions extracted
    /// from the original (pre-sanitization) font's `BASE` table.
    pub fn from_vec_with_baselines(bytes: Vec<u8>, baselines: Option<FontBaselineOffsets>) -> Self {
        Self {
            storage: FontDataStorage::SharedMemory(Arc::new(GenericSharedMemory::from_vec(bytes))),
            baselines,
        }
    }

    /// The baseline positions extracted from the font's `BASE` table, if any.
    pub fn baselines(&self) -> Option<FontBaselineOffsets> {
        self.baselines
    }
}

impl AsRef<[u8]> for FontData {
    fn as_ref(&self) -> &[u8] {
        match &self.storage {
            FontDataStorage::MemoryMapped(mmap) => mmap,
            FontDataStorage::SharedMemory(generic_shared_memory) => generic_shared_memory,
        }
    }
}

/// Raw font data and an index
///
/// If the font data is of a TTC (TrueType collection) file, then the index of a specific font within
/// the collection. If the font data is for is single font then the index will always be 0.
#[derive(Deserialize, Clone, Serialize, MallocSizeOf)]
pub struct FontDataAndIndex {
    /// The raw font file data (.ttf, .otf, .ttc, etc)
    pub data: FontData,
    /// The index of the font within the file (0 if the file is not a ttc)
    pub index: u32,
}

#[derive(Copy, Clone, PartialEq)]
pub enum FontDataError {
    FailedToLoad,
}

/// Describes how the set of active `@font-face` rules was changed after a call to `FontContext::rebuild_font_face_set`.
#[derive(Clone, Default)]
pub struct WebFontSetDifference {
    /// A list of `@font-face` rules that were added in this update.
    pub added_font_faces: Vec<ServoArc<FontFaceRuleInfo>>,
    /// A list of `@font-face` rules that were removed in this update.
    pub removed_font_faces: Vec<ServoArc<FontFaceRuleInfo>>,
    /// Whether the cascade index of any `@font-face` rule changed during this update.
    ///
    /// This can cause different fonts to be selected during font matching.
    pub cascade_index_of_any_rule_changed: bool,
}

impl WebFontSetDifference {
    /// Returns `true` iff the font face set remained unchanged by the update.
    pub fn is_empty(&self) -> bool {
        self.added_font_faces.is_empty() && self.removed_font_faces.is_empty()
    }
}

#[derive(MallocSizeOf)]
pub struct FontFaceRuleInfo {
    /// The index of this `@font-face` in the cascade, relative to all
    /// other `@font-face` rules.
    pub cascade_index: AtomicUsize,
    /// The descriptors on the `@font-face` rule.
    pub descriptors: Descriptors,
    /// The CSS rule that created this `@font-face`.
    ///
    /// This does *not* uniquely identify this struct across updates
    /// to the set of live `@font-face` rules.
    #[conditional_malloc_size_of]
    pub rule: ServoArc<LockedFontFaceRule>,
}
