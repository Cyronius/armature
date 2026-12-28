/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Keeps a text file of each crash in the profile, because an installed program has no console.

use std::ffi::c_void;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const MOST_FILES: usize = 20;
const MOST_ENTRIES: usize = 8;
const MOST_FRAMES: usize = 100;

static FILE: OnceLock<PathBuf> = OnceLock::new();
static ENTRIES: AtomicUsize = AtomicUsize::new(0);

/// Tells the page processes where the profile is.
const PROFILE: &str = "ARMATURE_CRASH_PROFILE";

/// Write the crashes of a page process where the browser that started it writes its own.
pub(crate) fn keep_with_parent() {
    if let Some(profile) = std::env::var_os(PROFILE) {
        keep_in(Path::new(&profile));
    }
}

/// Write the crashes of this run to the `crashes` folder of a profile.
pub(crate) fn keep_in(profile: &Path) {
    // SAFETY: this runs at the start, before there are other threads.
    unsafe { std::env::set_var(PROFILE, profile) };
    let folder = profile.join("crashes");
    forget_old(&folder, MOST_FILES - 1);
    let _ = FILE.set(folder.join(format!("crash-{}-{}.txt", seconds(), std::process::id())));
    #[cfg(target_os = "windows")]
    windows::install();
}

fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn forget_old(folder: &Path, most: usize) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("crash-") && name.ends_with(".txt")
        })
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    files.sort();
    let extra = files.len().saturating_sub(most);
    for (_, path) in &files[..extra] {
        let _ = fs::remove_file(path);
    }
}

/// An error can name the page it happened on, and that is nobody else's business.
fn without_addresses(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|word| {
            let Some(at) = word.find("://") else {
                return word.to_owned();
            };
            let start = word[..at]
                .rfind(|letter: char| !letter.is_ascii_alphanumeric())
                .map_or(0, |at| at + 1);
            let start = (start..=at)
                .find(|at| word.is_char_boundary(*at))
                .unwrap_or(at);
            let end = if word.ends_with(char::is_whitespace) {
                " "
            } else {
                ""
            };
            format!("{}[address]{end}", &word[..start])
        })
        .collect()
}

/// Add one error with the calls that led to it. This runs while the program fails, so it must not fail itself.
pub(crate) fn note(what: &str) {
    let Some(path) = FILE.get() else {
        return;
    };
    if ENTRIES.fetch_add(1, Ordering::SeqCst) >= MOST_ENTRIES {
        return;
    }
    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }
    let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let (base, stamp) = image();
    let name = std::thread::current()
        .name()
        .unwrap_or("<unnamed>")
        .to_owned();
    let _ = writeln!(
        file,
        "{}\nbuild {stamp:08x}, {} {}, second {}, thread {name}\n{}",
        crate::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        seconds(),
        without_addresses(what)
    );
    // The places are relative to the program, so the symbol file of the build can name them.
    let mut frames = 0;
    backtrace::trace(|frame| {
        let _ = writeln!(file, "  {:#x}", (frame.ip().addr()).wrapping_sub(base));
        frames += 1;
        frames < MOST_FRAMES
    });
    let _ = writeln!(file);
    let _ = file.sync_all();
}

#[cfg(not(target_os = "windows"))]
fn image() -> (usize, u32) {
    (0, 0)
}

/// Where the program lies in memory, and the stamp that its symbol file is kept under.
#[cfg(target_os = "windows")]
fn image() -> (usize, u32) {
    windows::image()
}

#[cfg(target_os = "windows")]
mod windows {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    use super::c_void;

    /// Lets Windows go on with its own report.
    const CONTINUE_SEARCH: i32 = 0;

    pub(super) fn install() {
        // Safety: the filter only reads the record that Windows gives it.
        unsafe { SetUnhandledExceptionFilter(Some(filter)) };
    }

    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        let base = image().0;
        // Safety: Windows passes a valid record, and both pointers are checked.
        let record = unsafe { info.as_ref().and_then(|info| info.ExceptionRecord.as_ref()) };
        if let Some(record) = record {
            super::note(&format!(
                "Windows exception {:#010x} at {:#x}",
                record.ExceptionCode as u32,
                (record.ExceptionAddress as usize).wrapping_sub(base)
            ));
        }
        CONTINUE_SEARCH
    }

    pub(super) fn image() -> (usize, u32) {
        // Safety: the headers of the running program stay mapped at its base.
        unsafe {
            let base = GetModuleHandleW(std::ptr::null()) as *const c_void as *const u8;
            if base.is_null() {
                return (0, 0);
            }
            let header = base.add(0x3c).cast::<u32>().read_unaligned() as usize;
            (
                base as usize,
                base.add(header + 8).cast::<u32>().read_unaligned(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_left_out() {
        assert_eq!(
            without_addresses("Bad URL \"https://a.example/x?token=1\" in tab 3"),
            "Bad URL \"[address] in tab 3"
        );
        assert_eq!(without_addresses("index 4 of 3"), "index 4 of 3");
    }

    #[test]
    fn only_the_newest_files_stay() {
        let folder = tempfile::tempdir().unwrap();
        for number in 0..5 {
            fs::write(folder.path().join(format!("crash-{number}-1.txt")), "x").unwrap();
        }
        fs::write(folder.path().join("other.txt"), "x").unwrap();
        forget_old(folder.path(), 2);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3);
        assert!(folder.path().join("other.txt").exists());
    }
}
