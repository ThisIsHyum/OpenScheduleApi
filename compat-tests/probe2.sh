#!/bin/bash
# Final unknowns probe.
BASE="$1"
req() { # req LABEL METHOD PATH BODY AUTH EXTRA
  local label="$1" method="$2" path="$3" body="$4" auth="$5" extra="$6"
  echo "=== CASE: $label"
  local args=(curl -s --max-time 10 -o /tmp/resp_body -w "%{http_code}" -D /tmp/resp_hdr2)
  if [ "$method" = "HEAD" ]; then args+=(--head); else args+=(-X "$method"); fi
  args+=("$BASE$path")
  [ -n "$body" ] && args+=(-d "$body")
  [ -n "$auth" ] && args+=(-H "Authorization: $auth")
  [ -n "$extra" ] && args+=(-H "$extra")
  local code; code=$("${args[@]}")
  echo "STATUS: $code"
  grep -iE "^(content-type|allow|access-control-[a-z-]*|vary|content-length):" /tmp/resp_hdr2 | sort
  echo "BODY: $(cat /tmp/resp_body)"
  echo
}

MY="/home/z/my-project/scripts/mycli.sh -u root --socket=/tmp/mysql.sock osadb"
$MY -e "SET FOREIGN_KEY_CHECKS=0; TRUNCATE colleges; TRUNCATE campuses; TRUNCATE student_groups; TRUNCATE lessons; TRUNCATE replaces; TRUNCATE calls; SET FOREIGN_KEY_CHECKS=1;" > /dev/null

req "create"            POST /admin/parser '{"collegeName":"test<b&c>","campusNames":["a","b"]}' "Bearer TestAdmin" "Content-Type: application/json"
TOKEN=$(cat /tmp/resp_body | sed -E 's/.*"token":"([^"]+)".*/\1/')
req "escape-check"      GET /colleges
req "utf8-name"         POST /admin/parser '{"collegeName":"колледж","campusNames":["кампус"]}' "Bearer TestAdmin" "Content-Type: application/json"
req "get-colleges-utf8" GET "/colleges?name=%D0%BA%D0%BE%D0%BB%D0%BB%D0%B5%D0%B4%D0%B6"
req "admin-405-valid-token" GET /admin/parser "" "Bearer TestAdmin"
req "admin-unknown-noauth"  GET /admin/xyz
req "admin-unknown-auth"    GET /admin/xyz "" "Bearer TestAdmin"
req "admin-slash-trail"     GET /admin/ "" "Bearer TestAdmin"
req "admin-doubleslash"     GET //admin/xyz
req "parser-patch-noauth"   PATCH /parser/groups '{}'
req "parser-calls-get-valid" GET /parser/calls "" "Bearer $TOKEN"
req "parser-unknown-auth"   GET /parser/xyz "" "Bearer $TOKEN"
req "parser-trail-on-post-route" POST /parser/calls/ '[{"weekday":1,"begins":"08:00","ends":"08:45","order":1}]' "Bearer $TOKEN" "Content-Type: application/json"
req "groups-trail-param"    GET /groups/1/
req "groups-empty-param"    GET /groups//
req "groups-0-sched"        GET /groups/0/schedules?date=2026-12-10
req "colleges-sched-date-day" GET "/colleges/1/schedules?date=2026-12-10&day=today"
req "weekday-upper"         GET "/colleges/1/schedules?weekday=SUNDAY&week=previous"
req "weekday-sunday"        GET "/colleges/1/schedules?weekday=sunday&week=previous"
req "admin-parser-post-id"  POST /admin/parser/1 '{}' "Bearer TestAdmin" "Content-Type: application/json"
req "delete-parser-groups"  DELETE /parser/groups "" "Bearer $TOKEN"
req "options-no-origin"     OPTIONS /colleges
req "swagger-with-origin"   GET /swagger "" "" "Origin: http://x.com"
req "parser-get-405"        GET /parser "" "Bearer $TOKEN"
req "setup-groups"          POST /parser/groups '{"campusId":1,"studentGroupNames":["g1","g2"]}' "Bearer $TOKEN" "Content-Type: application/json"
req "get-college-after-groups" GET /colleges/1
req "campus-with-groups"    GET /campuses/1
req "college-groups-trail"  GET /colleges/1/groups/
req "name-with-equals"      GET "/colleges/1/groups?name=g1=x"
req "name-empty-value"      GET "/colleges/1/groups?name="
req "name-first-dup"        GET "/colleges/1/groups?name=g1&name=g2"
req "callid-77"             POST /parser/calls '[{"callId":77,"weekday":2,"begins":"07:10","ends":"07:20","order":9}]' "Bearer $TOKEN" "Content-Type: application/json"
req "calls-weekday-neg"     POST /parser/calls '[{"weekday":-1,"begins":"08:00","ends":"08:45","order":1}]' "Bearer $TOKEN" "Content-Type: application/json"
req "calls-order-255"       POST /parser/calls '[{"weekday":3,"begins":"08:00","ends":"08:45","order":255}]' "Bearer $TOKEN" "Content-Type: application/json"
req "calls-order-256"       POST /parser/calls '[{"weekday":3,"begins":"08:00","ends":"08:45","order":256}]' "Bearer $TOKEN" "Content-Type: application/json"
req "lessons-order-255"     POST /parser/lessons '[{"title":"O255","cabinet":"1","date":"2026-12-10","teacher":"T","order":255,"studentGroupID":1}]' "Bearer $TOKEN" "Content-Type: application/json"
req "lessons-order-256"     POST /parser/lessons '[{"title":"O256","cabinet":"1","date":"2026-12-10","teacher":"T","order":256,"studentGroupID":1}]' "Bearer $TOKEN" "Content-Type: application/json"
req "lessons-empty-gid-and-title" POST /parser/lessons '[{"title":"","cabinet":"","date":"2026-12-10","teacher":"","order":1,"studentGroupID":0}]' "Bearer $TOKEN" "Content-Type: application/json"
req "date-today-with-lesson" GET "/groups/1/schedules?date=2026-12-10"
req "get-swagger-json-full"  GET /swagger.json
echo "=== DB: calls"
$MY -N -e "SELECT id, weekday, call_order, college_id FROM calls ORDER BY id; SELECT id,title,lesson_order FROM lessons ORDER BY id;"
