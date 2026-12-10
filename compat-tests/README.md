# Compatibility test battery

These scripts were used to verify the 100% API compatibility claim: the same
requests are fired against the Go original (`:3530`) and this Rust server
(`:3531`), both running against the same MySQL instance, and every response
(status, headers, body, DB side effects) is diffed case by case.

- `probe.sh` — 138 cases: every endpoint, auth flows, 404/405/Allow handling,
  CORS, path normalization (`/COLLEGES/`, `//colleges`, `/colleges//`),
  param parsing boundaries (u32/u64), filter validation messages, schedule
  quirks, swagger routes, delete flow.
- `binds.sh` — 44 cases: content-type handling (JSON / urlencoded / multipart
  / missing / text), `null` → zero-value coercion, duplicate keys, CHECK
  constraint failures, INSERT IGNORE semantics, schedule mapper quirks
  (duplicate lesson entries, order-0 replaces), and the panic parity case.
- `probe2.sh` — 40 cases: JSON HTML-escaping (`\u003c`…), UTF-8 names,
  auth-vs-405 ordering, group middleware prefix rules, Allow header values,
  tinyint boundary orders (255/256), explicit-ID inserts.
- `case_diff.py` — case-by-case differ (normalizes parser tokens, header
  name case and `Date` headers).

Total: **222 recorded behaviors, 0 mismatches** against
`ThisIsHyum/OpenScheduleApi` at commit `7d07806` (v0.5.0).

## Usage

Adjust the `mysql` invocation at the top of each script (socket/user), then:

```sh
# 1. start the Go original on :3530 and this server on :3531, same DB
# 2. capture ground truth
./probe.sh  http://127.0.0.1:3530 go.txt   /tmp/mysql.sock
./binds.sh  http://127.0.0.1:3530 go_binds.txt /tmp/mysql.sock
./probe2.sh http://127.0.0.1:3530 go_p2.txt
# 3. capture the Rust server
./probe.sh  http://127.0.0.1:3531 rust.txt   /tmp/mysql.sock
./binds.sh  http://127.0.0.1:3531 rust_binds.txt /tmp/mysql.sock
./probe2.sh http://127.0.0.1:3531 rust_p2.txt
# 4. diff
python3 case_diff.py go.txt rust.txt
```

Notes:
- `binds.sh` intentionally ends with the panic-parity cases: both servers
  terminate their process there (expected: connection dropped, server gone).
- Both servers must run with the same `TZ` (the battery uses UTC).
- Auto-increment sequences are part of the comparison, so always start from a
  truncated database (the scripts truncate at the beginning).
