//! A C API for Acme's pricing rules.

use std::ffi::{CStr, c_char};

/// GST in paise, rounded half up, or -1 if the input is invalid
/// (`rate_percent` > 100, or the result would overflow).
#[unsafe(no_mangle)]
pub extern "C" fn acme_gst_paise(amount_paise: u64, rate_percent: u32) -> i64 {
    if rate_percent > 100 {
        return -1;
    }
    amount_paise
        .checked_mul(u64::from(rate_percent))
        .and_then(|x| x.checked_add(50))
        .map(|x| x / 100)
        .and_then(|x| i64::try_from(x).ok())
        .unwrap_or(-1)
}

/// Returns true if `sku` looks like `ABC-123` (uppercase letters, digits,
/// one or more dashes, at most 12 characters).
///
/// # Safety
/// `sku` must be NULL or point to a NUL-terminated string that stays valid
/// for the duration of the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn acme_sku_is_valid(sku: *const c_char) -> bool {
    if sku.is_null() {
        return false;
    }
    // SAFETY: non-null, and the caller guarantees NUL termination and validity.
    let sku = unsafe { CStr::from_ptr(sku) };
    let Ok(sku) = sku.to_str() else {
        return false;
    };
    sku.len() <= 12
        && sku.contains('-')
        && sku
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
}
