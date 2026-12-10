//! Request binding, mirroring fiber v3 `ctx.Bind().Body()` behavior:
//! - `application/json` → strict json.Unmarshal (null → zero values, unknown
//!   fields ignored, trailing data / wrong types rejected);
//! - `application/x-www-form-urlencoded` → lenient form mapping into structs
//!   (no matching keys → zero struct, no error), error when target is a slice;
//! - `multipart/form-data` → parse failure produces the raw fasthttp error
//!   response (400 text/plain + `Connection: close`) which BYPASSES the
//!   handler, exactly like fiber;
//! - anything else → ErrUnprocessableEntity → handler-level "invalid request
//!   body" 400.

use crate::dto::{CallInput, LessonInput, NewParserRequest, ReplaceInput, UpdateGroupsRequest};

pub enum BindFail {
    /// Handler-level 400 {"statusCode":400,"error":"invalid request body"}.
    Invalid,
    /// Direct 400 text/plain response (multipart parse failure).
    Multipart(String),
}

pub type BindResult<T> = Result<T, BindFail>;

fn content_type(headers: &axum::http::HeaderMap) -> String {
    let raw = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // FilterFlags: strip everything after ';', trim.
    let flags = raw.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    // ParseVendorSpecificContentType: vendor prefixes ending in +json/+xml
    // map to the canonical type.
    if let Some(idx) = flags.rfind('+') {
        let suffix = &flags[idx + 1..];
        if suffix == "json" {
            return "application/json".to_string();
        }
        if suffix == "xml" {
            return "application/xml".to_string();
        }
    }
    flags
}

// ------------------------------------------------------------------ JSON

/// Go json.Unmarshal semantics for structs: only objects (or `null` → zero
/// struct); arrays like `[]` are a type error (serde would otherwise accept
/// them positionally).
fn parse_json_struct<T: serde::de::DeserializeOwned>(body: &[u8]) -> BindResult<T> {
    let text = crate::gojson::go_utf8_lossy(body);
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| BindFail::Invalid)?;
    match value {
        serde_json::Value::Null => {
            serde_json::from_value(value).map_err(|_| BindFail::Invalid)
        }
        serde_json::Value::Object(_) => {
            serde_json::from_value(value).map_err(|_| BindFail::Invalid)
        }
        _ => Err(BindFail::Invalid),
    }
}

// ------------------------------------------------------------------ forms

/// Lenient urlencoded decoding (fasthttp-like): valid %XX and '+' handled,
/// invalid escapes kept literal.
fn decode_form(s: &str) -> String {
    crate::server::decode_query_lenient(s)
}

fn parse_urlencoded(body: &[u8]) -> Vec<(String, String)> {
    let text = crate::gojson::go_utf8_lossy(body);
    let mut out = Vec::new();
    for part in text.split('&') {
        if part.is_empty() {
            continue;
        }
        let (k, v) = match part.split_once('=') {
            Some((k, v)) => (k, v),
            None => (part, ""),
        };
        out.push((decode_form(k), decode_form(v)));
    }
    out
}

fn parse_uint_go(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok()
}

fn form_values<'a>(pairs: &'a [(String, String)], key: &str) -> Vec<&'a str> {
    pairs.iter().filter(|(k, _)| k == key).map(|(_, v)| v.as_str()).collect()
}

// ------------------------------------------------------------------ multipart

/// Minimal multipart/form-data parser. Returns Err(message) mirroring the
/// fasthttp error the Go server surfaces when the body cannot be read.
fn parse_multipart(headers: &axum::http::HeaderMap, body: &[u8]) -> Result<Vec<(String, Vec<u8>)>, BindFail> {
    let ctype = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // boundary parameter extraction (case-insensitive, quoted or not)
    let mut boundary = String::new();
    for part in ctype.split(';').skip(1) {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("boundary=") {
            boundary = rest.trim().trim_matches('"').to_string();
        }
    }
    let marker = format!("--{}", boundary);
    let marker_bytes = marker.as_bytes();

    // fasthttp's multipart reader fails with NextPart EOF when the body does
    // not contain the initial boundary (or there is no boundary at all).
    let Some(start) = find_subslice(body, marker_bytes) else {
        return Err(BindFail::Multipart(
            "cannot read multipart/form-data body: multipart: NextPart: EOF".to_string(),
        ));
    };

    let mut parts = Vec::new();
    let mut pos = start + marker_bytes.len();
    // Each part: optional headers, blank line, content until next boundary.
    loop {
        // after boundary: "--" (final) or CRLF
        if body.len() >= pos + 2 && &body[pos..pos + 2] == b"--" {
            break;
        }
        if body.len() >= pos + 2 && &body[pos..pos + 2] == b"\r\n" {
            pos += 2;
        } else if body.len() >= pos + 1 && body[pos] == b'\n' {
            pos += 1;
        }
        // headers until blank line
        let header_end = find_subslice(&body[pos..], b"\r\n\r\n").map(|i| (pos + i, 4));
        let header_end_lf = find_subslice(&body[pos..], b"\n\n").map(|i| (pos + i, 2));
        let (h_end, skip) = match (header_end, header_end_lf) {
            (Some(a), Some(b)) => {
                if a.0 <= b.0 {
                    a
                } else {
                    b
                }
            }
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => {
                return Err(BindFail::Multipart(
                    "cannot read multipart/form-data body: multipart: NextPart: EOF".to_string(),
                ));
            }
        };
        let headers_blob = String::from_utf8_lossy(&body[pos..h_end]).to_string();
        pos = h_end + skip;

        // content until next \r\n--boundary
        let mut next = find_subslice(&body[pos..], marker_bytes);
        let mut content_end = match next {
            Some(i) => pos + i,
            None => body.len(),
        };
        // strip the CRLF before the boundary
        if content_end >= 2 && &body[content_end - 2..content_end] == b"\r\n" {
            content_end -= 2;
        } else if content_end >= 1 && body[content_end - 1] == b'\n' {
            content_end -= 1;
        }
        let content = body[pos..content_end].to_vec();

        // name from Content-Disposition
        let mut name = String::new();
        let mut is_file = false;
        for line in headers_blob.split(|c| c == '\n' || c == '\r') {
            let line = line.trim();
            if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-disposition:") {
                for token in rest.split(';') {
                    let token = token.trim();
                    if let Some(v) = token.strip_prefix("name=") {
                        name = v.trim_matches('"').to_string();
                    }
                    if token.starts_with("filename=") {
                        is_file = true;
                    }
                }
            }
        }
        let _ = is_file;
        parts.push((name, content));

        match next {
            Some(i) => pos = pos + i + marker_bytes.len(),
            None => break,
        }
        next = None;
    }
    Ok(parts)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

// ------------------------------------------------------------------ targets

pub async fn bind_new_parser(body: Vec<u8>, headers: &axum::http::HeaderMap) -> BindResult<NewParserRequest> {
    match content_type(headers).as_str() {
        "application/json" => parse_json_struct::<NewParserRequest>(&body),
        "application/x-www-form-urlencoded" => {
            let pairs = parse_urlencoded(&body);
            Ok(NewParserRequest {
                college_name: form_values(&pairs, "collegeName").first().map(|s| s.to_string()).unwrap_or_default(),
                campus_names: form_values(&pairs, "campusNames").iter().map(|s| s.to_string()).collect(),
            })
        }
        "multipart/form-data" => {
            let parts = parse_multipart(headers, &body)?;
            let vals = |key: &str| -> Vec<String> {
                parts.iter().filter(|(k, _)| k == key).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect()
            };
            Ok(NewParserRequest {
                college_name: vals("collegeName").first().map(|s| s.to_string()).unwrap_or_default(),
                campus_names: vals("campusNames"),
            })
        }
        _ => Err(BindFail::Invalid),
    }
}

pub async fn bind_update_groups(body: Vec<u8>, headers: &axum::http::HeaderMap) -> BindResult<UpdateGroupsRequest> {
    match content_type(headers).as_str() {
        "application/json" => parse_json_struct::<UpdateGroupsRequest>(&body),
        "application/x-www-form-urlencoded" => {
            let pairs = parse_urlencoded(&body);
            let campus_id = form_values(&pairs, "campusId").first().and_then(|v| parse_uint_go(v));
            let names = form_values(&pairs, "studentGroupNames").iter().map(|s| s.to_string()).collect();
            Ok(UpdateGroupsRequest { campus_id: campus_id.unwrap_or(0), student_group_names: names })
        }
        "multipart/form-data" => {
            let parts = parse_multipart(headers, &body)?;
            let vals = |key: &str| -> Vec<String> {
                parts.iter().filter(|(k, _)| k == key).map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect()
            };
            let campus_id = vals("campusId").first().and_then(|v| parse_uint_go(v));
            Ok(UpdateGroupsRequest { campus_id: campus_id.unwrap_or(0), student_group_names: vals("studentGroupNames") })
        }
        _ => Err(BindFail::Invalid),
    }
}

pub async fn bind_calls(body: Vec<u8>, headers: &axum::http::HeaderMap) -> BindResult<Vec<CallInput>> {
    match content_type(headers).as_str() {
        "application/json" => parse_json_calls(&body),
        "application/x-www-form-urlencoded" | "multipart/form-data" => {
            // form → slice is an error in fiber
            if content_type(headers) == "multipart/form-data" {
                let _ = parse_multipart(headers, &body)?;
            }
            Err(BindFail::Invalid)
        }
        _ => Err(BindFail::Invalid),
    }
}

fn parse_json_calls(body: &[u8]) -> BindResult<Vec<CallInput>> {
    let text = crate::gojson::go_utf8_lossy(body);
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| BindFail::Invalid)?;
    match value {
        serde_json::Value::Null => Ok(Vec::new()),
        serde_json::Value::Array(items) => items
            .into_iter()
            .map(|item| serde_json::from_value::<CallInput>(item).map_err(|_| BindFail::Invalid))
            .collect(),
        _ => Err(BindFail::Invalid),
    }
}

pub async fn bind_lessons(body: Vec<u8>, headers: &axum::http::HeaderMap) -> BindResult<Vec<LessonInput>> {
    match content_type(headers).as_str() {
        "application/json" => parse_json_list(&body),
        "application/x-www-form-urlencoded" | "multipart/form-data" => {
            if content_type(headers) == "multipart/form-data" {
                let _ = parse_multipart(headers, &body)?;
            }
            Err(BindFail::Invalid)
        }
        _ => Err(BindFail::Invalid),
    }
}

pub async fn bind_replaces(body: Vec<u8>, headers: &axum::http::HeaderMap) -> BindResult<Vec<ReplaceInput>> {
    match content_type(headers).as_str() {
        "application/json" => parse_json_list(&body),
        "application/x-www-form-urlencoded" | "multipart/form-data" => {
            if content_type(headers) == "multipart/form-data" {
                let _ = parse_multipart(headers, &body)?;
            }
            Err(BindFail::Invalid)
        }
        _ => Err(BindFail::Invalid),
    }
}

fn parse_json_list<T: serde::de::DeserializeOwned>(body: &[u8]) -> BindResult<Vec<T>> {
    let text = crate::gojson::go_utf8_lossy(body);
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| BindFail::Invalid)?;
    match value {
        serde_json::Value::Null => Ok(Vec::new()),
        serde_json::Value::Array(items) => items
            .into_iter()
            .map(|item| serde_json::from_value::<T>(item).map_err(|_| BindFail::Invalid))
            .collect(),
        _ => Err(BindFail::Invalid),
    }
}

