# OpenScheduleApi (Rust)

A 100% API-compatible Rust rewrite of [ThisIsHyum/OpenScheduleApi](https://github.com/ThisIsHyum/OpenScheduleApi) (Go/Fiber) — a REST API server for managing college schedules.

The HTTP surface is **byte-for-byte compatible** with the Go original at commit `7d07806` (v0.5.0): same routes, same JSON field names and order, same status codes, same error bodies, same headers — including several upstream quirks that clients have learned to live with (see *Upstream behaviors preserved*).

## What was verified

The original Go server and this Rust server were both run against the same MySQL 8.0.44 instance and driven with the same scripted request battery (222 recorded cases covering every endpoint, auth flows, bind/content-type edge cases, filter combinations, CORS, method handling, ID/auto-increment sequences). The captured responses were diffed case by case — **0 mismatches**. Differences found during development (JSON escaping, `null` handling, header sets) were fixed until the outputs matched. The battery ships in [`compat-tests/`](compat-tests/).

## Stack

| Concern | Go original | This rewrite |
| --- | --- | --- |
| HTTP | Fiber v3 (fasthttp) | axum 0.8 (hyper) + a hand-written router that mimics Fiber's matching |
| Database | GORM + go-sql-driver | sqlx 0.8 (pure-Rust MySQL driver), same SQL |
| Dates | `time` | chrono |
| Config | caarlos0/env + godotenv | same `OSA_*` variables + dotenvy |
| Tokens | crypto/rand + base64 | rand + base64 (same 43-char raw-url alphabet) |
| Swagger UI | gofiber/contrib swaggerui | the exact HTML the original serves |

## Install & run

1. Install MySQL Server (8.0).
2. Apply the migrations from [`migrations/`](migrations/) (same files as upstream, in filename order).
3. Create a `.env` based on [`.env.example`](.env.example).
4. Run:

```sh
cargo build --release
./target/release/openscheduleapi
```

### Docker compose

```sh
docker compose up
```

runs MySQL, applies migrations and starts the API (identical layout to upstream `compose.yaml`).

## Configuration

Environment variables (a `.env` file in the working directory is loaded automatically, exactly like the Go version):

1. **OSA_SERVER_HOST** — listen host, default `localhost`
2. **OSA_SERVER_PORT** — listen port, default `3530`
3. **OSA_ADMINTOKEN** — admin token, required
4. **OSA_DB_HOST** — MySQL host, required
5. **OSA_DB_PORT** — MySQL port, required
6. **OSA_DB_USER** — MySQL user, required
7. **OSA_DB_PASSWORD** — MySQL password, required
8. **OSA_DB_NAME** — database name, required

## Endpoints

| Method | Path | Description |
| --- | --- | --- |
| GET | `/colleges[?name=]` | all colleges (optionally filtered by exact name) |
| GET | `/colleges/{id}` | one college with campuses |
| GET | `/colleges/{id}/schedules/last` | last lesson date |
| GET | `/colleges/{id}/campuses[?name=]` | campuses of a college (with groups) |
| GET | `/colleges/{id}/groups[?name=]` | groups of a college |
| GET | `/colleges/{id}/schedules?…` | schedules of a whole college |
| GET | `/campuses/{id}`, `/campuses/{id}/groups`, `/campuses/{id}/schedules`, `/campuses/{id}/schedules/last` | campus reads |
| GET | `/groups/{id}`, `/groups/{id}/schedules`, `/groups/{id}/schedules/last` | group reads |
| POST | `/admin/parser` *(admin)* | create a college + campuses, returns parser token |
| DELETE | `/admin/parser/{id}` *(admin)* | delete a college |
| GET | `/parser` *(parser)* | college id behind the token |
| POST | `/parser/groups` *(parser)* | upsert groups of a campus |
| POST | `/parser/calls` *(parser)* | upsert schedule calls |
| POST | `/parser/lessons` *(parser)* | add lessons (INSERT IGNORE) |
| POST | `/parser/replaces` *(parser)* | add replacements |
| GET | `/swagger` | Swagger UI |
| GET | `/swagger.json` | OpenAPI spec |

Schedule filters: `date=yyyy-mm-dd`, `week=previous|current|next`, `weekday=Sunday..Saturday`, `day=today|tomorrow`, and `title`/`teacher`/`cabinet` LIKE-filters — with the same validation messages and combination rules as upstream.

## Upstream behaviors preserved

This is a compatibility rewrite: where the Go original behaves surprisingly, this server does the same thing on purpose. All of the following were verified against the original:

1. **`POST /parser/replaces` always returns 500.** The upstream GORM model maps the order to a `replace_order` column, but the table has `lesson_order` (MySQL error 1054). Every request with a non-empty list fails with `internal server error`. The same wrong column is emitted here, so even the DB error matches.
2. **`GET /colleges/{id}/groups?name=…` returns 500** whenever the college exists: the upstream repository filters on the non-existent `student_groups.college_id` column. An empty `name` uses the working JOIN path and returns 200.
3. **Creating a college with an empty `campusNames` array returns 500** ("empty slice found" from GORM). The college INSERT has already run inside the rolled-back transaction, so the auto-increment counter advances — subsequent IDs match the original.
4. **`POST /parser/lessons` returns 500** when *every* lesson is filtered out (empty title or `studentGroupID` 0) — same empty-slice error. `INSERT IGNORE` silently skips lessons with unknown group IDs or duplicates.
5. **Duplicate group names within one `POST /parser/groups` request return 500** (MySQL 1869 via `ON DUPLICATE KEY UPDATE id=id`); duplicates across requests are skipped normally.
6. **A replace for a group/date with no lessons kills the server process.** The upstream mapper panics ("assignment to entry in nil map") and fasthttp does not recover — the process dies (exit code 2). This server replicates the exit.
7. **Empty schedules return the literal body `null`** (Go marshals a nil slice), not `[]`. Empty colleges/campuses/groups return `[]`.
8. **`GET /groups/{id}/schedules` for a nonexistent group returns 200 `null`**, not 404 (upstream uses `Scan`, which does not surface record-not-found).
9. **Truncated JSON bodies are silently treated as empty structs when the request has a form content type** (Fiber's lenient form binder), which leads to the 500 from (3) on `/admin/parser`. Truncated JSON with `application/json` gives the usual 400.
10. **JSON responses escape `<`, `>`, `&` as `\u003c\u003e\u0026`** exactly like Go's `encoding/json`; U+2028/U+2029 are escaped as well. Invalid UTF-8 request bytes are coerced per byte to U+FFFD.
11. **Authorization middlewares run before 404/405 rejection** for everything under `/admin` and `/parser`, so e.g. `GET /admin/xyz` without a token is a 401, with a token a plain-text 404.
12. **Routing is case-insensitive and ignores trailing slashes** (`/COLLEGES/` matches `/colleges`), while a leading double slash (`//colleges`) 404s — Fiber/fasthttp defaults. The Swagger UI paths are the exception: they are matched on the raw path exactly (`/SWAGGER` and `/swagger/` are 404s) and are served for any method.
13. **404/405 responses are plain text** (`Not Found`, `Method Not Allowed`) with an `Allow` header on 405; preflight OPTIONS is answered 204 with `Access-Control-Allow-Methods: GET, POST, HEAD, PUT, DELETE, PATCH, QUERY`.
14. **Schedule replaces always carry `"order": 0`** — upstream's SELECT aliases `lesson_order` as `replace_lesson_order`, which the model cannot scan, so every replace collapses to order 0: attachments only fire for order-0 lessons and replaces for the same (group, date) overwrite each other.

Deviations (documented, intentional):

- Request logging format is similar but not identical (logrus vs. this crate's logger).
- Response header names are emitted in lowercase by hyper (RFC 9110: header names are case-insensitive; every real client treats them as identical).
- A malformed `multipart/form-data` body returns the same 400 text the original produces (`cannot read multipart/form-data body: multipart: NextPart: EOF`) — exotic malformed-multipart variants may produce slightly different error strings.
- Bodies larger than 4 MiB get a 413 (fasthttp's default request-body limit).

## License

GPL-3.0, same as the original.
