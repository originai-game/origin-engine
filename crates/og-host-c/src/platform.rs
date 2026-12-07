//! Platform services for a store package's shell: the player's save
//! document in their data directory, and the store's provider library.
//!
//! A provider library (a Steam bridge over steam_api, say) exports one C
//! entry, `OgValue og_provider_call(const uint8_t *request, uint32_t len)`:
//! an OGWire NativeProviderCall, answered by OG_BYTES containing an OGWire
//! Result<WireValue>, valid until the next call. The game's bundled provider
//! (`packages/engine/src/hermes/platform.ts`) names the methods; the engine
//! never links the store.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::path::PathBuf;

use crate::{CBytes, IntoC, OgValue};
use og_runtime::wire::{self, NativeProviderCall};

type ProviderCall = unsafe extern "C" fn(*const u8, u32) -> OgValue;

thread_local! {
    static PROVIDER: RefCell<Option<(libloading::Library, ProviderCall)>> = const { RefCell::new(None) };
    static ANSWER: RefCell<CString> = RefCell::new(CString::default());
}

fn answer(text: String) -> *const c_char {
    ANSWER.with(|a| {
        *a.borrow_mut() = CString::new(text).unwrap_or_default();
        a.borrow().as_ptr()
    })
}

pub(crate) fn wire_answer(bytes: Vec<u8>) -> OgValue {
    let mut out = OgValue::UNDEFINED;
    // SAFETY: out is valid and IntoC retains the bytes until the next C answer.
    unsafe { CBytes(bytes).into_c(&mut out) };
    out
}

/// SAFETY: `s` is null or a NUL-terminated string.
unsafe fn text(s: *const c_char) -> Option<String> {
    if s.is_null() {
        return None;
    }
    // SAFETY: Caller guarantees non-null `s` is a valid NUL-terminated C string.
    Some(unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned())
}

/// The game's directory in the player's data directory: `OG_DATA_DIR`, else
/// Application Support (macOS), %APPDATA% (Windows) or the XDG data home.
fn data_dir(game: &str) -> Option<PathBuf> {
    let name: String = game
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.".contains(c) {
                c
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_matches(|c| c == '.' || c == ' ');
    if name.is_empty() {
        return None;
    }
    let var = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = var("OG_DATA_DIR").or_else(|| {
        if cfg!(windows) {
            var("APPDATA")
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|h| h.join("Library/Application Support"))
        } else {
            var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
        }
    })?;
    Some(base.join(name))
}

/// The game's saved platform document (`<data>/<game>/platform.json`), NULL
/// when there is none; valid until the next call.
///
/// # Safety
/// `game` is a NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_c_data_load(game: *const c_char) -> *const c_char {
    // SAFETY: the caller's string (or null).
    let Some(game) = (unsafe { text(game) }) else {
        return std::ptr::null();
    };
    match data_dir(&game).and_then(|d| std::fs::read_to_string(d.join("platform.json")).ok()) {
        Some(t) => answer(t),
        None => std::ptr::null(),
    }
}

/// Saves the game's platform document, through a temporary file so a crash
/// mid-write keeps the last one; false when it could not.
///
/// # Safety
/// `game` and `document` are NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_c_data_save(game: *const c_char, document: *const c_char) -> bool {
    // SAFETY: the caller's strings (or null).
    let (Some(game), Some(document)) = (unsafe { text(game) }, unsafe { text(document) }) else {
        return false;
    };
    let Some(dir) = data_dir(&game) else {
        return false;
    };
    let temp = dir.join("platform.json.tmp");
    std::fs::create_dir_all(&dir).is_ok()
        && std::fs::write(&temp, document).is_ok()
        && std::fs::rename(&temp, dir.join("platform.json")).is_ok()
}

/// Loads the provider library at `path`; answers OG_BYTES with an OGWire
/// Result<void>, valid until the next C answer.
///
/// # Safety
/// `path` is a NUL-terminated UTF-8 string; the library's initialisers run.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_c_provider_open(path: *const c_char) -> OgValue {
    // SAFETY: the caller's string (or null).
    let Some(path) = (unsafe { text(path) }) else {
        return wire_answer(wire::encode_err("provider library path is null"));
    };
    // SAFETY: loading runs the library's initialisers; the package chose it.
    let opened = unsafe { libloading::Library::new(&path) }.and_then(|lib| {
        // SAFETY: the provider contract's signature.
        let call = unsafe { lib.get::<ProviderCall>(b"og_provider_call\0") }.map(|s| *s)?;
        Ok((lib, call))
    });
    let reply = match opened {
        Ok(p) => {
            PROVIDER.with(|s| *s.borrow_mut() = Some(p));
            Ok(())
        }
        Err(e) => Err(format!("{path}: {e}")),
    };
    wire_answer(wire::encode_result(reply))
}

/// Calls the open provider library with an OGWire NativeProviderCall. Answers
/// OG_BYTES containing its OGWire Result<WireValue>, valid until the next C answer.
///
/// # Safety
/// `request` points to `len` readable bytes, or is null with zero length. The
/// provider obeys the borrowed OG_BYTES result contract in og_host.h.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn og_c_provider_call(request: *const u8, len: u32) -> OgValue {
    let bytes = if request.is_null() {
        &[][..]
    } else {
        // SAFETY: the caller supplies len readable bytes.
        unsafe { std::slice::from_raw_parts(request, len as usize) }
    };
    let request = match wire::decode::<NativeProviderCall>(Some(bytes), "provider call") {
        Ok(request) => wire::encode_value(&request),
        Err(reason) => return wire_answer(wire::encode_err(&reason)),
    };
    let reply = PROVIDER.with(|s| match s.borrow().as_ref() {
        Some((_, call)) => {
            // SAFETY: the package chose the library, which implements this ABI.
            let out = unsafe { call(request.as_ptr(), request.len() as u32) };
            if out.tag != crate::OG_BYTES || out.ptr.is_null() || out.len == 0 {
                Err("the provider returned no OGWire result".to_string())
            } else {
                // SAFETY: the provider keeps its returned bytes alive until the
                // next call. Copy before releasing the loaded library's borrow.
                Ok(
                    unsafe { std::slice::from_raw_parts(out.ptr.cast::<u8>(), out.len as usize) }
                        .to_vec(),
                )
            }
        }
        None => Err("no provider library is open".to_string()),
    });
    wire_answer(reply.unwrap_or_else(|reason| wire::encode_err(&reason)))
}
