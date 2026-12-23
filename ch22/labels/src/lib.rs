//! Safe Rust API over the C `labels` library.

use std::ffi::{CStr, c_char};

mod ffi {
    use std::ffi::c_char;

    unsafe extern "C" {
        pub fn fletcher16(data: *const u8, len: usize) -> u16;
        pub fn hex_encode(
            data: *const u8,
            len: usize,
            out: *mut c_char,
            out_cap: usize,
        ) -> usize;
    }
}

/// Fletcher-16 checksum of `data`.
pub fn checksum(data: &[u8]) -> u16 {
    // SAFETY: the pointer and length describe a valid, initialized slice.
    // C only reads `len` bytes (none when `len` is 0) and does not keep
    // the pointer after returning.
    unsafe { ffi::fletcher16(data.as_ptr(), data.len()) }
}

/// Lowercase hexadecimal encoding of `data`.
pub fn to_hex(data: &[u8]) -> String {
    let cap = data
        .len()
        .checked_mul(2)
        .and_then(|n| n.checked_add(1))
        .expect("input too large to hex-encode");
    let mut buf = vec![0_u8; cap];

    // SAFETY: `buf` has exactly `cap` writable bytes, which is what we pass
    // as `out_cap`; C writes at most `cap` bytes and NUL-terminates.
    // `c_char` and `u8` have the same size and alignment.
    let written = unsafe {
        ffi::hex_encode(
            data.as_ptr(),
            data.len(),
            buf.as_mut_ptr().cast::<c_char>(),
            cap,
        )
    };
    assert_eq!(
        written,
        data.len() * 2,
        "C rejected a correctly sized buffer"
    );

    let text = CStr::from_bytes_until_nul(&buf).expect("C wrote a terminator");
    text.to_str().expect("hex digits are ASCII").to_owned()
}

/// A label: the payload followed by its checksum, both in hex.
pub fn label(payload: &str) -> String {
    let bytes = payload.as_bytes();
    format!("{}-{:04x}", to_hex(bytes), checksum(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An independent pure-Rust implementation to compare against.
    fn fletcher16_reference(data: &[u8]) -> u16 {
        let (mut a, mut b) = (0_u16, 0_u16);
        for &byte in data {
            a = (a + u16::from(byte)) % 255;
            b = (b + a) % 255;
        }
        (b << 8) | a
    }

    #[test]
    fn known_vectors() {
        assert_eq!(checksum(b"abcde"), 0xC8F0);
        assert_eq!(checksum(b"abcdef"), 0x2057);
        assert_eq!(checksum(b"abcdefgh"), 0x0627);
        assert_eq!(checksum(b""), 0);
    }

    #[test]
    fn c_matches_reference_on_many_inputs() {
        let data: Vec<u8> = (0..=255).cycle().take(5_000).collect();
        for len in [0, 1, 2, 17, 255, 256, 4_999, 5_000] {
            let part = &data[..len];
            assert_eq!(checksum(part), fletcher16_reference(part), "len {len}");
        }
    }

    #[test]
    fn hex_encoding() {
        assert_eq!(to_hex(b""), "");
        assert_eq!(to_hex(&[0x00, 0x0f, 0xa5, 0xff]), "000fa5ff");
        assert_eq!(label("MUG-1"), "4d55472d31-3948");
    }
}
