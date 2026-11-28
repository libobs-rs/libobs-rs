//! Formatting of C `printf`-style format strings with a `va_list`.
//!
//! This delegates to libobs' own exported `dstr_vprintf`, so we don't need a separate C
//! compilation step (like the `vsprintf` crate's build script), which fails when cross-compiling
//! documentation for Windows on docs.rs.

use std::ffi::{c_char, c_void, CStr};

/// Mirror of libobs' `struct dstr` (`util/dstr.h`).
#[repr(C)]
struct DStr {
    array: *mut c_char,
    len: usize,
    capacity: usize,
}

extern "C" {
    // `va_list` is passed through as the opaque pointer libobs handed to us. This matches the
    // ABI of every target libobs supports (Windows/macOS: `char*`, x86_64 SysV: pointer to
    // `__va_list_tag` after array decay).
    fn dstr_vprintf(dst: *mut DStr, format: *const c_char, args: *mut c_void);
}

/// Formats `format` with the given `va_list` using libobs' `dstr_vprintf`.
///
/// Invalid UTF-8 is replaced lossily. Returns `None` if `format` is null.
///
/// # Safety
/// `format` must be a valid, null-terminated C format string and `args` must be the `va_list`
/// libobs passed to the callback, with arguments matching `format`.
// Only called from libobs' own log/crash callbacks; `dstr_vprintf`/`bfree` are thread-safe
// allocation/formatting helpers that don't require the OBS runtime thread.
#[allow(unknown_lints)]
#[allow(ensure_obs_call_in_runtime)]
pub(crate) unsafe fn format_va_list<V>(format: *const c_char, args: *mut V) -> Option<String> {
    if format.is_null() {
        return None;
    }

    let mut dstr = DStr {
        array: std::ptr::null_mut(),
        len: 0,
        capacity: 0,
    };

    // SAFETY: `dstr` is a valid, empty dstr and the caller upholds the format/args contract.
    unsafe { dstr_vprintf(&mut dstr, format, args as *mut c_void) };

    // `dstr_vprintf` frees the buffer and leaves `array` null when the result is empty.
    if dstr.array.is_null() {
        return Some(String::new());
    }

    // SAFETY: on success `dstr.array` is a null-terminated string allocated by libobs.
    let formatted = unsafe { CStr::from_ptr(dstr.array) }
        .to_string_lossy()
        .into_owned();

    // SAFETY: the buffer was allocated by libobs' `bmalloc`/`brealloc` and is owned by us now.
    unsafe { libobs::bfree(dstr.array as *mut c_void) };

    Some(formatted)
}
