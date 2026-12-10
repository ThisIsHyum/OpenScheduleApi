//! HTTP layer: manual routing that reproduces Fiber v3 + fasthttp observable
//! behavior — case-insensitive & trailing-slash-insensitive matching,
//! plain-text 404/405 with `Allow`, group auth running before method checks,
//! CORS defaults, HEAD handling, and Go-style JSON error bodies.

mod bind;
mod handlers;

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, Method, Request, StatusCode};
use axum::response::Response;

use crate::db;
use crate::dto::ErrorResponse;

#[derive(Clone)]
pub struct AppCtx {
    pub pool: sqlx::MySqlPool,
    pub admin_token: String,
}

// ---------------------------------------------------------------- responses

pub fn json_response(status: StatusCode, body: Vec<u8>) -> Response {
    Response::builder()
        .status(status)
        .header("content-type", "application/json; charset=utf-8")
        .header("content-length", body.len().to_string())
        .body(Body::from(body))
        .unwrap()
}

pub fn null_json_response() -> Response {
    // Go: ctx.JSON(nil slice) → body "null"
    json_response(StatusCode::OK, b"null".to_vec())
}

pub fn error_response(status: StatusCode, message: &str) -> Response {
    let e = ErrorResponse::new(message, status.as_u16());
    json_response(status, e.body())
}

pub fn text_response(status: StatusCode, body: &str) -> Response {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .header("content-length", body.len().to_string())
        .body(Body::from(body.to_string()))
        .unwrap()
}

pub fn no_content_response() -> Response {
    Response::builder().status(StatusCode::NO_CONTENT).body(Body::empty()).unwrap()
}

fn empty_body(mut res: Response) -> Response {
    // HEAD: keep headers (incl. content-length), drop the body.
    *res.body_mut() = Body::empty();
    res
}

pub fn header_str(headers: &HeaderMap, name: &str) -> String {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string()
}

// ------------------------------------------------------------------- params

/// fiber.Params[uint]: strconv.ParseUint semantics — digits only, u64 range,
/// everything else (including "", "-", "+", overflow) yields 0 → "invalid id".
pub fn param_uint(s: &str) -> u64 {
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        return 0;
    }
    s.parse::<u64>().unwrap_or(0)
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// fasthttp-style lenient decoding: valid %XX decoded, invalid escapes kept
/// as-is, '+' → space.
pub fn decode_query_lenient(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                if i + 2 < b.len() {
                    if let (Some(a), Some(c)) = (hex_val(b[i + 1]), hex_val(b[i + 2])) {
                        out.push(a * 16 + c);
                        i += 3;
                        continue;
                    }
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse the raw query string; first occurrence of each key wins
/// (fasthttp Args.Peek semantics).
pub struct Query(Vec<(String, String)>);

impl Query {
    pub fn parse(raw: Option<&str>) -> Query {
        let mut pairs = Vec::new();
        if let Some(raw) = raw {
            for part in raw.split('&') {
                if part.is_empty() {
                    continue;
                }
                let (k, v) = match part.split_once('=') {
                    Some((k, v)) => (k, v),
                    None => (part, ""),
                };
                pairs.push((decode_query_lenient(k), decode_query_lenient(v)));
            }
        }
        Query(pairs)
    }

    pub fn get(&self, key: &str) -> String {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
}

/// Go `url.QueryUnescape`: '+' → space, %XX decoded, invalid escape → error.
pub fn query_unescape_go(s: &str) -> Result<String, ()> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                if i + 2 >= b.len() {
                    return Err(());
                }
                match (hex_val(b[i + 1]), hex_val(b[i + 2])) {
                    (Some(a), Some(c)) => {
                        out.push(a * 16 + c);
                        i += 3;
                    }
                    _ => return Err(()),
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

// ------------------------------------------------------------------ routing

#[derive(Clone, Copy, PartialEq)]
pub enum RouteMethod {
    Get, // GET + auto HEAD
    Post,
    Delete,
}

impl RouteMethod {
    fn label(self) -> &'static str {
        match self {
            RouteMethod::Get => "GET, HEAD",
            RouteMethod::Post => "POST",
            RouteMethod::Delete => "DELETE",
        }
    }
}

pub struct Route {
    pub method: RouteMethod,
    pub segments: &'static [&'static str], // ":x" placeholders accept any non-empty segment
}

const ROUTES: &[Route] = &[
    Route { method: RouteMethod::Get, segments: &["colleges"] },
    Route { method: RouteMethod::Get, segments: &["colleges", ":id"] },
    Route { method: RouteMethod::Get, segments: &["colleges", ":id", "campuses"] },
    Route { method: RouteMethod::Get, segments: &["colleges", ":id", "groups"] },
    Route { method: RouteMethod::Get, segments: &["colleges", ":id", "schedules"] },
    Route { method: RouteMethod::Get, segments: &["colleges", ":id", "schedules", "last"] },
    Route { method: RouteMethod::Get, segments: &["campuses", ":id"] },
    Route { method: RouteMethod::Get, segments: &["campuses", ":id", "groups"] },
    Route { method: RouteMethod::Get, segments: &["campuses", ":id", "schedules"] },
    Route { method: RouteMethod::Get, segments: &["campuses", ":id", "schedules", "last"] },
    Route { method: RouteMethod::Get, segments: &["groups", ":id"] },
    Route { method: RouteMethod::Get, segments: &["groups", ":id", "schedules"] },
    Route { method: RouteMethod::Get, segments: &["groups", ":id", "schedules", "last"] },
    Route { method: RouteMethod::Post, segments: &["admin", "parser"] },
    Route { method: RouteMethod::Delete, segments: &["admin", "parser", ":id"] },
    Route { method: RouteMethod::Get, segments: &["parser"] },
    Route { method: RouteMethod::Post, segments: &["parser", "calls"] },
    Route { method: RouteMethod::Post, segments: &["parser", "lessons"] },
    Route { method: RouteMethod::Post, segments: &["parser", "replaces"] },
    Route { method: RouteMethod::Post, segments: &["parser", "groups"] },
];

/// Fiber defaults: CaseSensitive=false, StrictRouting=false. Lowercase the
/// whole path (all params are numeric) and strip trailing slashes; leading
/// double slashes are preserved so `//colleges` stays unmatched (404).
pub fn normalize_path(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let mut end = lower.len();
    while end > 1 && lower.as_bytes()[end - 1] == b'/' {
        end -= 1;
    }
    lower[..end].to_string()
}

fn segments_of(path: &str) -> Vec<&str> {
    path.split('/').skip(1).collect()
}

fn matches(route: &Route, segs: &[&str]) -> bool {
    if route.segments.len() != segs.len() {
        return false;
    }
    route.segments.iter().zip(segs).all(|(p, s)| {
        if p.starts_with(':') {
            !s.is_empty()
        } else {
            p == s
        }
    })
}

fn params_of(route: &Route, segs: &[&str]) -> Vec<String> {
    route
        .segments
        .iter()
        .zip(segs)
        .filter(|(p, _)| p.starts_with(':'))
        .map(|(_, s)| s.to_string())
        .collect()
}

// --------------------------------------------------------------------- CORS

/// Mirrors fiber v3 cors.New() with default config (allow all origins).
fn cors_prepare(method: &Method, headers: &HeaderMap) -> (Option<Response>, Vec<(&'static str, String)>) {
    let origin = header_str(headers, "origin");
    let acrm = header_str(headers, "access-control-request-method");

    if origin.is_empty() {
        return (None, Vec::new());
    }

    if method == Method::OPTIONS && acrm.is_empty() {
        // Non-CORS OPTIONS: only Vary is added, request falls through.
        return (None, vec![("vary", "Origin".to_string())]);
    }

    if method != Method::OPTIONS {
        // Simple request: Access-Control-Allow-Origin: *
        return (None, vec![("access-control-allow-origin", "*".to_string())]);
    }

    // Preflight: answered directly with 204, before any routing/auth.
    let acrh = header_str(headers, "access-control-request-headers");
    let mut builder = Response::builder()
        .status(StatusCode::NO_CONTENT)
        .header("vary", "Access-Control-Request-Method, Access-Control-Request-Headers, Origin")
        .header("access-control-allow-origin", "*")
        .header("access-control-allow-methods", "GET, POST, HEAD, PUT, DELETE, PATCH, QUERY");
    if !acrh.is_empty() {
        builder = builder.header("access-control-allow-headers", acrh);
    }
    (builder.body(Body::empty()).ok(), Vec::new())
}

fn with_headers(mut res: Response, headers: Vec<(&'static str, String)>) -> Response {
    for (name, value) in headers {
        if let Ok(v) = HeaderValue::from_str(&value) {
            res.headers_mut().append(name, v);
        }
    }
    res
}

// ----------------------------------------------------------------- dispatch

/// Extract "Bearer <token>" exactly like `extractBearerToken`: the prefix is
/// case-sensitive, the rest of the header is the token.
fn extract_bearer(headers: &HeaderMap) -> Result<String, &'static str> {
    let value = header_str(headers, "authorization");
    if value.is_empty() {
        return Err("missing authorization header");
    }
    match value.strip_prefix("Bearer ") {
        Some(token) => Ok(token.to_string()),
        None => Err("missing authorization header"),
    }
}

async fn admin_auth(ctx: &AppCtx, headers: &HeaderMap) -> Result<(), Response> {
    let token = extract_bearer(headers).map_err(|e| error_response(StatusCode::UNAUTHORIZED, e))?;
    if ctx.admin_token != token {
        return Err(error_response(StatusCode::UNAUTHORIZED, "invalid authorization token"));
    }
    Ok(())
}

async fn parser_auth(ctx: &AppCtx, headers: &HeaderMap) -> Result<u64, Response> {
    let token = extract_bearer(headers).map_err(|e| error_response(StatusCode::UNAUTHORIZED, e))?;
    match db::college_get_by_token(&ctx.pool, &token).await {
        Ok(college) => Ok(college.id),
        Err(db::RepoError::NotFound) => {
            Err(error_response(StatusCode::UNAUTHORIZED, "wrong authorization token"))
        }
        Err(e) => {
            crate::logger::error(&format!("unable to get parser: {}", e.log_message()));
            Err(error_response(StatusCode::INTERNAL_SERVER_ERROR, "internal server error"))
        }
    }
}

pub async fn handle(State(ctx): State<std::sync::Arc<AppCtx>>, req: Request<Body>) -> Response {
    let method = req.method().clone();
    let head = method == Method::HEAD;
    let uri_path = req.uri().path().to_string();
    let query = Query::parse(req.uri().query());
    let path = normalize_path(&uri_path);
    let headers = req.headers().clone();

    let (preflight, cors_headers) = cors_prepare(&method, &headers);
    if let Some(res) = preflight {
        return res;
    }

    // Swagger UI: the gofiber swaggerui middleware matches the RAW path
    // exactly (case-sensitive, no decoding, no trailing-slash trimming) and
    // serves both paths for ANY method.
    if uri_path == "/swagger" {
        let res = handlers::swagger_html_response();
        let res = with_headers(res, cors_headers);
        return if head { empty_body(res) } else { res };
    }
    if uri_path == "/swagger.json" {
        let res = handlers::swagger_json_response();
        let res = with_headers(res, cors_headers);
        return if head { empty_body(res) } else { res };
    }

    let segs = segments_of(&path);

    // Group middleware: runs for ANY method on any path under the prefix
    // (before 404/405 rejection), matching on segment boundaries only.
    let under_admin = path == "/admin" || path.starts_with("/admin/");
    let under_parser = path == "/parser" || path.starts_with("/parser/");

    let mut college_id: Option<u64> = None;

    if under_admin {
        if let Err(res) = admin_auth(&ctx, &headers).await {
            return with_headers(res, cors_headers);
        }
    }
    if under_parser {
        match parser_auth(&ctx, &headers).await {
            Ok(id) => college_id = Some(id),
            Err(res) => return with_headers(res, cors_headers),
        }
    }

    // Route lookup
    let mut matched_path = false;
    let mut allow: Vec<&'static str> = Vec::new();
    for route in ROUTES {
        if matches(route, &segs) {
            matched_path = true;
            if !allow.contains(&route.method.label()) {
                allow.push(route.method.label());
            }
            let method_ok = match route.method {
                RouteMethod::Get => method == Method::GET || head,
                RouteMethod::Post => method == Method::POST,
                RouteMethod::Delete => method == Method::DELETE,
            };
            if method_ok {
                let params = params_of(route, &segs);
                let body = if method == Method::POST {
                    match handlers::read_body(req.into_body()).await {
                        Ok(b) => b,
                        Err(res) => return with_headers(res, cors_headers),
                    }
                } else {
                    Vec::new()
                };
                let res = handlers::dispatch(&ctx, route, &params, &query, &headers, body, college_id).await;
                let res = with_headers(res, cors_headers);
                return if head { empty_body(res) } else { res };
            }
        }
    }

    let res = if matched_path {
        let allow_header = allow.join(", ");
        let mut r = text_response(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed");
        if let Ok(v) = allow_header.parse::<HeaderValue>() {
            r.headers_mut().insert("allow", v);
        }
        r
    } else {
        text_response(StatusCode::NOT_FOUND, "Not Found")
    };
    with_headers(res, cors_headers)
}
