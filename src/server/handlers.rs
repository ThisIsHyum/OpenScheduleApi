//! Handlers — a 1:1 port of the Go server handlers + services, in the same
//! check order, with the same status codes, bodies and error log messages.

use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use crate::db::{self, RepoError, ScheduleScope};
use crate::dto::{self, DDate};
use crate::filters::new_schedule_filter;
use crate::server::bind::{self, BindFail};
use crate::server::{
    error_response, json_response, no_content_response, null_json_response, param_uint,
    query_unescape_go, text_response, Query,
};

use super::AppCtx;

pub fn internal_error(context: &str, e: &RepoError) -> Response {
    crate::logger::error(&format!("{}: {}", context, e.log_message()));
    error_response(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
}

pub async fn read_body(body: Body) -> Result<Vec<u8>, Response> {
    // fasthttp default MaxRequestBodySize = 4 MiB
    const MAX: usize = 4 * 1024 * 1024;
    match axum::body::to_bytes(body, MAX).await {
        Ok(bytes) => Ok(bytes.into()),
        Err(_) => Err(text_response(StatusCode::PAYLOAD_TOO_LARGE, "Request Entity Too Large")),
    }
}

fn bad_bind() -> Response {
    error_response(StatusCode::BAD_REQUEST, "invalid request body")
}

fn multipart_fail(msg: &str) -> Response {
    let mut res = text_response(StatusCode::BAD_REQUEST, msg);
    res.headers_mut().insert("connection", axum::http::HeaderValue::from_static("close"));
    res
}

fn ok_null(v: Option<Vec<dto::ScheduleResponse>>) -> Response {
    match v {
        None => null_json_response(),
        Some(list) => json_response(StatusCode::OK, dto::ScheduleResponse::body_list(&list)),
    }
}

pub async fn dispatch(
    ctx: &AppCtx,
    route: &super::Route,
    params: &[String],
    query: &Query,
    headers: &HeaderMap,
    body: Vec<u8>,
    college_id: Option<u64>,
) -> Response {
    let key: (&str, String) = (
        match route.method {
            super::RouteMethod::Get => "GET",
            super::RouteMethod::Post => "POST",
            super::RouteMethod::Delete => "DELETE",
        },
        route.segments.join("/"),
    );

    match (key.0, key.1.as_str()) {
        ("GET", "colleges") => get_colleges(ctx, query).await,
        ("GET", "colleges/:id") => get_college(ctx, &params[0]).await,
        ("GET", "colleges/:id/campuses") => get_college_campuses(ctx, &params[0], query).await,
        ("GET", "colleges/:id/groups") => get_college_groups(ctx, &params[0], query).await,
        ("GET", "colleges/:id/schedules") => get_college_schedules(ctx, &params[0], query).await,
        ("GET", "colleges/:id/schedules/last") => get_college_last_date(ctx, &params[0]).await,

        ("GET", "campuses/:id") => get_campus(ctx, &params[0]).await,
        ("GET", "campuses/:id/groups") => get_campus_groups(ctx, &params[0], query).await,
        ("GET", "campuses/:id/schedules") => get_campus_schedules(ctx, &params[0], query).await,
        ("GET", "campuses/:id/schedules/last") => get_campus_last_date(ctx, &params[0]).await,

        ("GET", "groups/:id") => get_group(ctx, &params[0]).await,
        ("GET", "groups/:id/schedules") => get_group_schedules(ctx, &params[0], query).await,
        ("GET", "groups/:id/schedules/last") => get_group_last_date(ctx, &params[0]).await,

        ("POST", "admin/parser") => post_admin_parser(ctx, body, headers).await,
        ("DELETE", "admin/parser/:id") => delete_admin_parser(ctx, &params[0]).await,

        ("GET", "parser") => get_parser(college_id.unwrap_or(0)),
        ("POST", "parser/calls") => post_parser_calls(ctx, body, headers, college_id.unwrap_or(0)).await,
        ("POST", "parser/lessons") => post_parser_lessons(ctx, body, headers).await,
        ("POST", "parser/replaces") => post_parser_replaces(ctx, body, headers).await,
        ("POST", "parser/groups") => post_parser_groups(ctx, body, headers).await,

        _ => text_response(StatusCode::NOT_FOUND, "Not Found"),
    }
}

// ------------------------------------------------------------------ response mapping helpers

fn campus_to_response(c: db::Campus, groups: Vec<db::StudentGroup>) -> dto::CampusResponse {
    dto::CampusResponse {
        id: c.id,
        name: c.name,
        student_groups: groups
            .into_iter()
            .map(|g| dto::StudentGroupResponse { id: g.id, name: g.name, campus_id: g.campus_id })
            .collect(),
    }
}

// ------------------------------------------------------------------ colleges

async fn get_colleges(ctx: &AppCtx, query: &Query) -> Response {
    let name = query.get("name");
    let colleges = if !name.is_empty() {
        match db::college_get_by_name(&ctx.pool, &name).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get colleges", &e),
        }
    } else {
        match db::college_get_all(&ctx.pool).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get colleges", &e),
        }
    };

    let ids: Vec<u64> = colleges.iter().map(|c| c.id).collect();
    let campuses = match db::campus_get_by_college_ids(&ctx.pool, &ids).await {
        Ok(v) => v,
        Err(e) => return internal_error("unable to get colleges", &e),
    };

    let mut campuses_by_college: std::collections::HashMap<u64, Vec<db::Campus>> = std::collections::HashMap::new();
    for c in campuses {
        campuses_by_college.entry(c.college_id).or_default().push(c);
    }

    // College.ToDTO → Campus.ToDTO(nil): campuses are listed WITHOUT groups.
    let responses: Vec<dto::CollegeResponse> = colleges
        .into_iter()
        .map(|c| {
            let camps = campuses_by_college.remove(&c.id).unwrap_or_default();
            dto::CollegeResponse {
                id: c.id,
                name: c.name,
                campuses: camps.into_iter().map(|camp| campus_to_response(camp, Vec::new())).collect(),
            }
        })
        .collect();
    json_response(StatusCode::OK, dto::to_go_json(&responses))
}

async fn get_college(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    let college = match db::college_get(&ctx.pool, id).await {
        Ok(c) => c,
        Err(RepoError::NotFound) => return error_response(StatusCode::NOT_FOUND, "college not found"),
        Err(e) => return internal_error("unable to get college", &e),
    };
    let campuses = match db::campus_get_by_college_id(&ctx.pool, id).await {
        Ok(v) => v,
        Err(e) => return internal_error("unable to get college", &e),
    };
    let response = dto::CollegeResponse {
        id: college.id,
        name: college.name,
        campuses: campuses.into_iter().map(|camp| campus_to_response(camp, Vec::new())).collect(),
    };
    json_response(StatusCode::OK, dto::to_go_json(&response))
}

async fn last_date_response(date: Result<Option<chrono::NaiveDate>, RepoError>) -> Response {
    match date {
        Ok(Some(d)) => json_response(StatusCode::OK, dto::to_go_json(&dto::DateResponse { date: DDate(d) })),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "date not found"),
        Err(e) => internal_error("unable to get last date", &e),
    }
}

async fn get_college_last_date(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    last_date_response(db::college_last_lesson_date(&ctx.pool, id).await).await
}

// ------------------------------------------------------------------ campuses

async fn get_college_campuses(ctx: &AppCtx, id_param: &str, query: &Query) -> Response {
    let college_id = param_uint(id_param);
    if college_id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid collegeId");
    }
    let name = query.get("name");

    match db::college_get(&ctx.pool, college_id).await {
        Ok(_) => {}
        Err(RepoError::NotFound) => return error_response(StatusCode::NOT_FOUND, "college not found"),
        Err(e) => return internal_error("unable to get campuses", &e),
    }

    let campuses = if !name.is_empty() {
        match db::campus_get_by_name(&ctx.pool, college_id, &name).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get campuses", &e),
        }
    } else {
        match db::campus_get_by_college_id(&ctx.pool, college_id).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get campuses", &e),
        }
    };

    let ids: Vec<u64> = campuses.iter().map(|c| c.id).collect();
    let groups = match db::group_get_by_campus_ids(&ctx.pool, &ids).await {
        Ok(g) => g,
        Err(e) => return internal_error("unable to get campuses", &e),
    };
    let mut by_campus: std::collections::HashMap<u64, Vec<db::StudentGroup>> = std::collections::HashMap::new();
    for g in groups {
        by_campus.entry(g.campus_id).or_default().push(g);
    }

    let responses: Vec<dto::CampusResponse> = campuses
        .into_iter()
        .map(|c| {
            let gs = by_campus.remove(&c.id).unwrap_or_default();
            campus_to_response(c, gs)
        })
        .collect();
    json_response(StatusCode::OK, dto::to_go_json(&responses))
}

async fn get_campus(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    let campus = match db::campus_get_by_id(&ctx.pool, id).await {
        Ok(c) => c,
        Err(RepoError::NotFound) => return error_response(StatusCode::NOT_FOUND, "campus not found"),
        Err(e) => return internal_error("unable to get campus", &e),
    };
    let groups = match db::group_get_by_campus_id(&ctx.pool, id).await {
        Ok(g) => g,
        Err(e) => return internal_error("unable to get campus", &e),
    };
    json_response(StatusCode::OK, dto::to_go_json(&campus_to_response(campus, groups)))
}

async fn get_campus_last_date(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    last_date_response(db::campus_last_lesson_date(&ctx.pool, id).await).await
}

// -------------------------------------------------------------------- groups

async fn get_campus_groups(ctx: &AppCtx, id_param: &str, query: &Query) -> Response {
    let campus_id = param_uint(id_param);
    if campus_id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid campusId");
    }
    let name = query.get("name");
    match db::campus_get_by_id(&ctx.pool, campus_id).await {
        Ok(_) => {}
        Err(RepoError::NotFound) => return error_response(StatusCode::NOT_FOUND, "campus not found"),
        Err(e) => return internal_error("unable to get groups", &e),
    }

    let groups = if !name.is_empty() {
        match db::group_get_by_campus_id_and_name(&ctx.pool, campus_id, &name).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get groups", &e),
        }
    } else {
        match db::group_get_by_campus_id(&ctx.pool, campus_id).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get groups", &e),
        }
    };
    let responses: Vec<dto::StudentGroupResponse> = groups
        .into_iter()
        .map(|g| dto::StudentGroupResponse { id: g.id, name: g.name, campus_id: g.campus_id })
        .collect();
    json_response(StatusCode::OK, dto::to_go_json(&responses))
}

async fn get_college_groups(ctx: &AppCtx, id_param: &str, query: &Query) -> Response {
    // Go unescapes the name FIRST (invalid escape → 400 before id parsing).
    let name_raw = query.get("name");
    let name = match query_unescape_go(&name_raw) {
        Ok(v) => v,
        Err(_) => return error_response(StatusCode::BAD_REQUEST, "invalid name"),
    };
    let college_id = param_uint(id_param);
    if college_id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid collegeId");
    }
    match db::college_get(&ctx.pool, college_id).await {
        Ok(_) => {}
        Err(RepoError::NotFound) => return error_response(StatusCode::NOT_FOUND, "college not found"),
        Err(e) => return internal_error("unable to get groups", &e),
    }

    // Upstream bug preserved: a non-empty name filters on the non-existent
    // student_groups.college_id column → MySQL 1054 → 500.
    let groups = if !name.is_empty() {
        match db::group_get_by_college_id_and_name(&ctx.pool, college_id, &name).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get groups", &e),
        }
    } else {
        match db::group_get_by_college_id(&ctx.pool, college_id).await {
            Ok(v) => v,
            Err(e) => return internal_error("unable to get groups", &e),
        }
    };
    let responses: Vec<dto::StudentGroupResponse> = groups
        .into_iter()
        .map(|g| dto::StudentGroupResponse { id: g.id, name: g.name, campus_id: g.campus_id })
        .collect();
    json_response(StatusCode::OK, dto::to_go_json(&responses))
}

async fn get_group(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    match db::group_get_by_id(&ctx.pool, id).await {
        Ok(g) => json_response(
            StatusCode::OK,
            dto::to_go_json(&dto::StudentGroupResponse { id: g.id, name: g.name, campus_id: g.campus_id }),
        ),
        Err(RepoError::NotFound) => error_response(StatusCode::NOT_FOUND, "group not found"),
        Err(e) => internal_error("unable to get group", &e),
    }
}

async fn get_group_last_date(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    last_date_response(db::group_last_lesson_date(&ctx.pool, id).await).await
}

// ----------------------------------------------------------------- schedules

fn parse_filter(query: &Query) -> Result<crate::filters::ScheduleFilter, Response> {
    let date = query.get("date");
    let week = query.get("week");
    let weekday = query.get("weekday");
    let day = query.get("day");
    let title = query.get("title");
    let teacher = query.get("teacher");
    let cabinet = query.get("cabinet");
    new_schedule_filter(&date, &week, &weekday, &day, &title, &teacher, &cabinet)
        .map_err(|msg| error_response(StatusCode::BAD_REQUEST, msg))
}

async fn get_college_schedules(ctx: &AppCtx, id_param: &str, query: &Query) -> Response {
    let filter = match parse_filter(query) {
        Ok(f) => f,
        Err(res) => return res,
    };
    let college_id = param_uint(id_param);
    if college_id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid collegeId");
    }
    let (lessons, replaces) = match db::schedule_get(&ctx.pool, ScheduleScope::College(college_id), &filter).await {
        Ok(v) => v,
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    let calls = match db::call_get_by_college_id(&ctx.pool, college_id).await {
        Ok(v) => v,
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    ok_null(dto::mapper::new_schedules(&lessons, &replaces, &calls))
}

async fn get_campus_schedules(ctx: &AppCtx, id_param: &str, query: &Query) -> Response {
    let filter = match parse_filter(query) {
        Ok(f) => f,
        Err(res) => return res,
    };
    let campus_id = param_uint(id_param);
    if campus_id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid campusId");
    }
    let (lessons, replaces) = match db::schedule_get(&ctx.pool, ScheduleScope::Campus(campus_id), &filter).await {
        Ok(v) => v,
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    let campus = match db::campus_get_by_id(&ctx.pool, campus_id).await {
        Ok(c) => c,
        Err(RepoError::NotFound) => return error_response(StatusCode::NOT_FOUND, "campus not found"),
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    let calls = match db::call_get_by_college_id(&ctx.pool, campus.college_id).await {
        Ok(v) => v,
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    ok_null(dto::mapper::new_schedules(&lessons, &replaces, &calls))
}

async fn get_group_schedules(ctx: &AppCtx, id_param: &str, query: &Query) -> Response {
    let filter = match parse_filter(query) {
        Ok(f) => f,
        Err(res) => return res,
    };
    let group_id = param_uint(id_param);
    if group_id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid groupId");
    }
    let (lessons, replaces) = match db::schedule_get(&ctx.pool, ScheduleScope::Group(group_id), &filter).await {
        Ok(v) => v,
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    // GORM Scan quirk: a missing group is NOT an error → zero college → no
    // calls → JSON null (verified against the original).
    let college = db::college_get_by_group_id(&ctx.pool, group_id)
        .await
        .unwrap_or(db::College { id: 0, name: String::new(), token: String::new() });
    let calls = match db::call_get_by_college_id(&ctx.pool, college.id).await {
        Ok(v) => v,
        Err(e) => return internal_error("failed to get schedules", &e),
    };
    ok_null(dto::mapper::new_schedules(&lessons, &replaces, &calls))
}

// ------------------------------------------------------------------- swagger

pub fn swagger_html_response() -> Response {
    get_swagger()
}

pub fn swagger_json_response() -> Response {
    get_swagger_json()
}

fn get_swagger() -> Response {
    let html = include_str!("../../assets/swagger.html");
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/html; charset=utf-8")
        .header("content-length", html.len().to_string())
        .body(Body::from(html.to_string()))
        .unwrap()
}

fn get_swagger_json() -> Response {
    let spec = include_bytes!("../../assets/swagger.json");
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .header("content-length", spec.len().to_string())
        .body(Body::from(spec.to_vec()))
        .unwrap()
}

// --------------------------------------------------------------------- admin

async fn post_admin_parser(ctx: &AppCtx, body: Vec<u8>, headers: &HeaderMap) -> Response {
    let req = match bind::bind_new_parser(body, headers).await {
        Ok(r) => r,
        Err(BindFail::Invalid) => return bad_bind(),
        Err(BindFail::Multipart(msg)) => return multipart_fail(&msg),
    };

    match db::college_get_by_name(&ctx.pool, &req.college_name).await {
        Ok(colleges) => {
            if !colleges.is_empty() {
                return error_response(StatusCode::CONFLICT, "college already exists");
            }
        }
        Err(e) => return internal_error("unable to create parser", &e),
    }

    let token = crate::token::generate_token();
    let mut tx = match ctx.pool.begin().await {
        Ok(t) => t,
        Err(e) => return internal_error("unable to create parser", &RepoError::Db(e)),
    };

    let college_id = match db::college_create(&mut tx, &req.college_name, &token).await {
        Ok(id) => id,
        Err(e) => return internal_error("unable to create parser", &e),
    };
    let campuses: Vec<String> = req.campus_names.clone();
    // Empty campus list → GORM "empty slice found" → 500 (INSERT has already
    // consumed an auto-increment value, matching upstream).
    if let Err(e) = db::campus_create_many(&mut tx, college_id, &campuses).await {
        return internal_error("unable to create parser", &e);
    }
    if let Err(e) = tx.commit().await {
        return internal_error("unable to create parser", &RepoError::Db(e));
    }

    json_response(StatusCode::CREATED, dto::to_go_json(&dto::NewParserResponse { token }))
}

async fn delete_admin_parser(ctx: &AppCtx, id_param: &str) -> Response {
    let id = param_uint(id_param);
    if id == 0 {
        return error_response(StatusCode::BAD_REQUEST, "invalid id");
    }
    match db::college_delete(&ctx.pool, id).await {
        Ok(()) => no_content_response(),
        Err(RepoError::NotFound) => error_response(StatusCode::NOT_FOUND, "parser not found"),
        Err(e) => internal_error("unable to delete parser", &e),
    }
}

// -------------------------------------------------------------------- parser

fn get_parser(college_id: u64) -> Response {
    json_response(StatusCode::OK, dto::to_go_json(&dto::GetParserResponse { college_id }))
}

async fn post_parser_calls(ctx: &AppCtx, body: Vec<u8>, headers: &HeaderMap, college_id: u64) -> Response {
    let calls = match bind::bind_calls(body, headers).await {
        Ok(v) => v,
        Err(BindFail::Invalid) => return bad_bind(),
        Err(BindFail::Multipart(msg)) => return multipart_fail(&msg),
    };
    if calls.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "empty calls list");
    }

    if let Err(e) = db::college_get(&ctx.pool, college_id).await {
        return internal_error("unable to update calls", &e);
    }
    let domain_calls: Vec<db::Call> = calls
        .into_iter()
        .map(|c| db::Call {
            id: c.call_id,
            weekday: c.weekday,
            begins: c.begins,
            ends: c.ends,
            order: c.order,
            college_id,
        })
        .collect();
    if let Err(e) = db::call_upsert_many(&ctx.pool, &domain_calls).await {
        return internal_error("unable to update calls", &e);
    }
    no_content_response()
}

async fn post_parser_lessons(ctx: &AppCtx, body: Vec<u8>, headers: &HeaderMap) -> Response {
    let lessons = match bind::bind_lessons(body, headers).await {
        Ok(v) => v,
        Err(BindFail::Invalid) => return bad_bind(),
        Err(BindFail::Multipart(msg)) => return multipart_fail(&msg),
    };
    if lessons.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "empty lessons list");
    }
    let domain: Vec<db::Lesson> = lessons
        .into_iter()
        .filter(|l| l.student_group_id != 0 && !l.title.is_empty())
        .map(|l| db::Lesson {
            id: l.lesson_id,
            title: l.title,
            cabinet: l.cabinet,
            teacher: l.teacher,
            date: l.date.0,
            order: l.order,
            student_group_id: l.student_group_id,
        })
        .collect();
    if let Err(e) = db::lesson_add(&ctx.pool, &domain).await {
        return internal_error("unable to add lessons", &e);
    }
    no_content_response()
}

async fn post_parser_replaces(ctx: &AppCtx, body: Vec<u8>, headers: &HeaderMap) -> Response {
    let replaces = match bind::bind_replaces(body, headers).await {
        Ok(v) => v,
        Err(BindFail::Invalid) => return bad_bind(),
        Err(BindFail::Multipart(msg)) => return multipart_fail(&msg),
    };
    if replaces.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "empty replace list");
    }
    let domain: Vec<db::Replace> = replaces
        .into_iter()
        .filter(|r| r.student_group_id != 0)
        .map(|r| db::Replace {
            id: r.replace_id,
            title: r.title,
            cabinet: r.cabinet,
            teacher: r.teacher,
            date: r.date.0,
            order: r.order,
            student_group_id: r.student_group_id,
        })
        .collect();
    if let Err(e) = db::replace_add(&ctx.pool, &domain).await {
        return internal_error("unable to add replaces", &e);
    }
    no_content_response()
}

async fn post_parser_groups(ctx: &AppCtx, body: Vec<u8>, headers: &HeaderMap) -> Response {
    let req = match bind::bind_update_groups(body, headers).await {
        Ok(v) => v,
        Err(BindFail::Invalid) => return bad_bind(),
        Err(BindFail::Multipart(msg)) => return multipart_fail(&msg),
    };
    if req.campus_id == 0 || req.student_group_names.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "invalid request data");
    }
    // A missing campus produces ErrNotFound which this handler does NOT map —
    // it becomes a 500, exactly like the Go original.
    if let Err(e) = db::campus_get_by_id(&ctx.pool, req.campus_id).await {
        return internal_error("unable to update groups", &e);
    }
    let groups: Vec<(String, u64)> =
        req.student_group_names.iter().map(|n| (n.clone(), req.campus_id)).collect();
    if let Err(e) = db::group_upsert_many(&ctx.pool, &groups).await {
        return internal_error("unable to update groups", &e);
    }
    no_content_response()
}
