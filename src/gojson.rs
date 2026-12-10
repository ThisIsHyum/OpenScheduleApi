//! Go-compatible JSON encoding helpers.
//!
//! Go's `encoding/json` escapes `<`, `>`, `&` (and U+2028/U+2029) inside
//! strings by default. serde_json does not, so responses would differ byte
//! for byte on such content. This formatter restores the Go behavior.

use serde_json::Serializer;

/// Formatter escaping exactly what Go's encoding/json escapes.
#[derive(Clone, Copy)]
pub struct GoFormatter;

macro_rules! impl_formatter {
    ($($t:ty),*) => {
        $(impl serde_json::ser::Formatter for $t {
            fn write_string_fragment<W>(&mut self, writer: &mut W, fragment: &str) -> std::io::Result<()>
            where W: std::io::Write + ?Sized {
                let mut chunk = String::with_capacity(fragment.len());
                let mut escaped = false;
                for c in fragment.chars() {
                    match c {
                        '<' => { chunk.push_str("\\u003c"); escaped = true; }
                        '>' => { chunk.push_str("\\u003e"); escaped = true; }
                        '&' => { chunk.push_str("\\u0026"); escaped = true; }
                        '\u{2028}' => { chunk.push_str("\\u2028"); escaped = true; }
                        '\u{2029}' => { chunk.push_str("\\u2029"); escaped = true; }
                        _ => chunk.push(c),
                    }
                }
                if escaped { writer.write_all(chunk.as_bytes()) } else { writer.write_all(fragment.as_bytes()) }
            }
        })*
    };
}

impl_formatter!(GoFormatter);

/// Serialize a value the way Go's json.Marshal would (compact form).
pub fn to_go_json<T: serde::Serialize>(value: &T) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut ser = Serializer::with_formatter(&mut buf, GoFormatter);
    let _ = serde::Serialize::serialize(value, &mut ser);
    buf
}

/// Coerce arbitrary request bytes into a String the way Go's encoding/json
/// does when it encounters invalid UTF-8: each invalid byte becomes U+FFFD.
pub fn go_utf8_lossy(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            let mut out = String::with_capacity(bytes.len());
            let mut i = 0;
            while i < bytes.len() {
                match std::str::from_utf8(&bytes[i..]) {
                    Ok(s) => {
                        out.push_str(s);
                        break;
                    }
                    Err(e) => {
                        let valid = e.valid_up_to();
                        out.push_str(std::str::from_utf8(&bytes[i..i + valid]).unwrap());
                        // Go replaces every invalid byte with U+FFFD (one per byte).
                        for _ in 0..e.error_len().unwrap_or(1) {
                            out.push('\u{FFFD}');
                        }
                        i += valid + e.error_len().unwrap_or(1);
                    }
                }
            }
            out
        }
    }
}
