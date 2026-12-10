#!/bin/bash
# Ground-truth capture / replay probe for OpenScheduleApi.
# Usage: probe.sh BASE_URL OUTFILE MYSQL_SOCKET
# Hits every endpoint & edge case; writes status + headers + body per case.
BASE="$1"; OUT="$2"; SOCK="${3:-/tmp/mysql.sock}"
MY="/home/z/my-project/scripts/mycli.sh -u root --socket=$SOCK osadb"

req() { # req LABEL METHOD PATH [BODY] [AUTH_HEADER] [EXTRA_HEADER] [EXTRA_HEADER2]
  local label="$1" method="$2" path="$3" body="$4" auth="$5" extra="$6" extra2="$7" flag="$8"
  echo "=== CASE: $label"
  local args=(curl -s --max-time 10 -o /tmp/resp_body -w "%{http_code}" -D /tmp/resp_hdr)
  if [ "$method" = "HEAD" ]; then args+=(--head); else args+=(-X "$method"); fi
  args+=("$BASE$path")
  [ -n "$body" ] && args+=(-d "$body")
  [ -n "$auth" ] && args+=(-H "Authorization: $auth")
  [ -n "$extra" ] && args+=(-H "$extra")
  [ -n "$extra2" ] && args+=(-H "$extra2")
  [ -n "$flag" ] && args+=("$flag")
  local code; code=$("${args[@]}")
  echo "STATUS: $code"
  grep -iE "^(content-type|allow|access-control-[a-z-]*|vary|content-length):" /tmp/resp_hdr | sort
  echo "BODY: $(cat /tmp/resp_body)"
  echo
}

# ---------- fresh DB ----------
$MY -e "SET FOREIGN_KEY_CHECKS=0; TRUNCATE colleges; TRUNCATE campuses; TRUNCATE student_groups; TRUNCATE lessons; TRUNCATE replaces; TRUNCATE calls; SET FOREIGN_KEY_CHECKS=1;" > /dev/null

# ---------- auth cases on empty DB ----------
req "no-auth-admin"          POST /admin/parser '{"collegeName":"c1","campusNames":["a","b","c"]}'
req "wrong-auth-admin"       POST /admin/parser '{"collegeName":"c1","campusNames":["a","b","c"]}' "Bearer kdosgzopPOGEW39ruf3ej9kd"
req "bearer-no-token"        POST /admin/parser '{"collegeName":"c1","campusNames":["a","b","c"]}' "Bearer "
req "bad-json-admin"         POST /admin/parser '{"collegeName":"test","campusNa' "Bearer TestAdmin"
req "no-content-type"        POST /admin/parser '{"collegeName":"c1","campusNames":["a","b","c"]}' "Bearer TestAdmin"
req "empty-body"             POST /admin/parser '' "Bearer TestAdmin" "Content-Type: application/json"
req "array-body"             POST /admin/parser '[]' "Bearer TestAdmin" "Content-Type: application/json"
req "create-parser"          POST /admin/parser '{"collegeName":"test","campusNames":["a","b","c"]}' "Bearer TestAdmin" "Content-Type: application/json"
PARSER_TOKEN=$(cat /tmp/resp_body | sed -E 's/.*"token":"([^"]+)".*/\1/')
req "create-parser-dup"      POST /admin/parser '{"collegeName":"test","campusNames":["a","b","c"]}' "Bearer TestAdmin" "Content-Type: application/json"
req "create-empty-name"      POST /admin/parser '{"collegeName":"","campusNames":[]}' "Bearer TestAdmin" "Content-Type: application/json"

# ---------- college GETs ----------
req "get-colleges"           GET /colleges
CID=$($MY -N -e "SELECT id FROM colleges WHERE name='test' LIMIT 1")
req "get-colleges-trail"     GET /colleges/
req "get-colleges-upper"     GET /COLLEGES
req "get-college-1"          GET /colleges/1
req "get-college-by-name"    GET "/colleges?name=test"
req "get-college-by-name-t"  GET "/colleges?name=t"
req "get-college-nonexistent" GET /colleges/999999999
req "get-college-0"          GET /colleges/0
req "get-college-test"       GET /colleges/test
req "get-college-neg"        GET /colleges/-1
req "get-college-u32plus1"   GET /colleges/4294967296
req "get-college-u64max"     GET /colleges/18446744073709551615
req "get-college-u64over"    GET /colleges/18446744073709551616
req "college-lastdate"       GET /colleges/$CID/schedules/last
req "college-schedules-empty" GET /colleges/$CID/schedules?date=2026-12-10
req "colleges-sched-bad-date" GET "/colleges/$CID/schedules?date=10-12-2026"
req "colleges-sched-bad-date2" GET "/colleges/$CID/schedules?date=2026-2-30"
req "colleges-sched-noparam" GET /colleges/$CID/schedules
req "colleges-sched-date-week" GET "/colleges/$CID/schedules?date=2026-12-10&week=current"
req "colleges-sched-day-week"  GET "/colleges/$CID/schedules?day=today&weekday=Monday"
req "colleges-sched-bad-day"   GET "/colleges/$CID/schedules?day=yesterday"
req "colleges-sched-bad-week"  GET "/colleges/$CID/schedules?week=thisweek"
req "colleges-sched-bad-weekday" GET "/colleges/$CID/schedules?weekday=funday"
req "colleges-sched-weekday-only" GET "/colleges/$CID/schedules?weekday=Monday"
req "colleges-sched-week-current" GET "/colleges/$CID/schedules?week=current"
req "colleges-sched-week-next"    GET "/colleges/$CID/schedules?week=next"
req "colleges-sched-today"        GET "/colleges/$CID/schedules?day=today"
req "colleges-sched-tomorrow"     GET "/colleges/$CID/schedules?day=tomorrow"
TODAY=$(TZ=UTC date +%F); TOMORROW=$(TZ=UTC date -d '+1 day' +%F)
req "colleges-sched-date-today"   GET "/colleges/$CID/schedules?date=$TODAY"

# ---------- parser auth ----------
req "parser-get-noauth"      GET /parser
req "parser-get-badtoken"    GET /parser "" "Bearer test_wrong_token_key"
req "parser-get-ok"          GET /parser "" "Bearer $PARSER_TOKEN"
req "parser-get-auth-invalid-format" GET /parser "" "bearer$PARSER_TOKEN"
req "post-parser-noauth"     POST /parser/groups '{"campusId":1,"studentGroupNames":["g1"]}' "Bearer nope"

# ---------- groups ----------
req "parser-groups-bad-json"  POST /parser/groups '{' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-empty"     POST /parser/groups '{}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-nogroups"  POST /parser/groups '{"campusId":1}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-badcampus" POST /parser/groups '{"campusId":77,"studentGroupNames":["g"]}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-c1"        POST /parser/groups '{"campusId":1,"studentGroupNames":["CAMPUS0_TEST1","CAMPUS0_TesT2","CAMPUS0_TESt3"]}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-c2"        POST /parser/groups '{"campusId":2,"studentGroupNames":["CAMPUS2_TEST1","CAMPUS2_TesT2","CAMPUS2_TESt3"]}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-dup"       POST /parser/groups '{"campusId":2,"studentGroupNames":["CAMPUS2_TEST1","CAMPUS2_TESt4"]}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-groups-ename"     POST /parser/groups '{"campusId":1,"studentGroupNames":[""]}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "campus-groups-1"         GET /campuses/1/groups
req "campus-groups-2"         GET /campuses/2/groups
req "campus-groups-name"      GET "/campuses/1/groups?name=CAMPUS0_TEST1"
req "campus-groups-name-none" GET "/campuses/1/groups?name=nope"
req "campus-groups-nonexistent" GET /campuses/99999/groups
req "college-groups"          GET /colleges/$CID/groups
req "college-groups-name"     GET "/colleges/$CID/groups?name=CAMPUS2_TEST1"
req "college-groups-esc40"    GET "/colleges/$CID/groups?name=%40"
req "college-groups-esc2540"  GET "/colleges/$CID/groups?name=%2540"
req "college-groups-badesc"   GET "/colleges/$CID/groups?name=%zz"
req "college-groups-plus"     GET "/colleges/$CID/groups?name=CAMPUS0+TEST1"
req "group-nonexistent"       GET /groups/999
req "group-test-id"           GET /groups/abc
G1=$($MY -N -e "SELECT id FROM student_groups WHERE campus_id=1 LIMIT 1")
G2=$($MY -N -e "SELECT id FROM student_groups WHERE campus_id=2 ORDER BY id LIMIT 1")
GALL=$($MY -N -e "SELECT GROUP_CONCAT(id) FROM student_groups")

# ---------- campuses ----------
req "college-campuses"        GET /colleges/$CID/campuses
req "college-campuses-name"   GET "/colleges/$CID/campuses?name=a"
req "college-campuses-none"   GET "/colleges/$CID/campuses?name=zzz"
req "college-campuses-nonexist" GET /colleges/999/campuses
req "campus-get"              GET /campuses/1
req "campus-get-nonexist"     GET /campuses/4294967296
req "campus-lastdate"         GET /campuses/1/schedules/last

# ---------- calls ----------
req "parser-calls-ok" POST /parser/calls '[
 {"callId":0,"weekday":1,"begins":"08:00","ends":"08:45","order":1},
 {"callId":0,"weekday":1,"begins":"08:55","ends":"09:40","order":2},
 {"callId":0,"weekday":2,"begins":"08:00","ends":"08:45","order":1}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-empty" POST /parser/calls '[]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-notarray" POST /parser/calls '{"weekday":1}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-badformat" POST /parser/calls '[{"callId":0,"weekday":1,"begins":"8:00","ends":"08:45","order":1}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-withsec" POST /parser/calls '[{"callId":0,"weekday":3,"begins":"10:00:00","ends":"10:45","order":1}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-badweekday" POST /parser/calls '[{"callId":0,"weekday":9,"begins":"08:00","ends":"08:45","order":1}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-badtimes" POST /parser/calls '[{"callId":0,"weekday":4,"begins":"09:00","ends":"08:45","order":1}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-bigorder" POST /parser/calls '[{"callId":0,"weekday":5,"begins":"09:00","ends":"09:45","order":300}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-calls-upsert" POST /parser/calls '[{"callId":0,"weekday":1,"begins":"09:00","ends":"09:45","order":1},{"callId":0,"weekday":1,"begins":"07:00","ends":"07:45","order":5}]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"

# ---------- lessons ----------
req "parser-lessons-bad" POST /parser/lessons '{' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-empty" POST /parser/lessons '[]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-ok" POST /parser/lessons "[
 {\"lessonId\":1,\"title\":\"Math\",\"cabinet\":\"101\",\"date\":\"$TODAY\",\"teacher\":\"Smith\",\"order\":1,\"studentGroupID\":$G1},
 {\"lessonId\":2,\"title\":\"Physics\",\"cabinet\":\"202\",\"date\":\"$TODAY\",\"teacher\":\"Jones\",\"order\":2,\"studentGroupID\":$G1},
 {\"lessonId\":3,\"title\":\"Math\",\"cabinet\":\"101\",\"date\":\"$TODAY\",\"teacher\":\"Adams\",\"order\":1,\"studentGroupID\":$G2}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-dup" POST /parser/lessons "[
 {\"lessonId\":0,\"title\":\"MathX\",\"cabinet\":\"999\",\"date\":\"$TODAY\",\"teacher\":\"New\",\"order\":1,\"studentGroupID\":$G1}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-notitle" POST /parser/lessons "[
 {\"lessonId\":0,\"title\":\"\",\"cabinet\":\"1\",\"date\":\"$TODAY\",\"teacher\":\"T\",\"order\":3,\"studentGroupID\":$G1}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-badgroup" POST /parser/lessons "[
 {\"lessonId\":0,\"title\":\"Orphan\",\"cabinet\":\"1\",\"date\":\"$TODAY\",\"teacher\":\"T\",\"order\":4,\"studentGroupID\":99999}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-baddate" POST /parser/lessons "[
 {\"lessonId\":0,\"title\":\"Bad\",\"cabinet\":\"1\",\"date\":\"2026-13-40\",\"teacher\":\"T\",\"order\":5,\"studentGroupID\":$G1}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-lessons-bigorder" POST /parser/lessons "[
 {\"lessonId\":0,\"title\":\"Big\",\"cabinet\":\"1\",\"date\":\"$TODAY\",\"teacher\":\"T\",\"order\":300,\"studentGroupID\":$G1}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "group-schedule" GET "/groups/$G1/schedules?date=$TODAY"
req "group-schedule-nonexistent" GET /groups/99999/schedules?date=$TODAY
req "college-lastdate-after" GET /colleges/$CID/schedules/last
req "campus-lastdate-after" GET /campuses/1/schedules/last
req "group-lastdate-after" GET /groups/$G1/schedules/last
req "campus-schedule-date" GET "/campuses/1/schedules?date=$TODAY"
req "campus-schedule-nonexist" GET /campuses/99999/schedules?date=$TODAY
req "college-schedule-date" GET "/colleges/$CID/schedules?date=$TODAY"
req "college-schedule-date-like" GET "/colleges/$CID/schedules?date=$TODAY&title=Ma"
req "college-schedule-date-teacher" GET "/colleges/$CID/schedules?date=$TODAY&teacher=smith"
req "college-schedule-date-cabinet" GET "/colleges/$CID/schedules?date=$TODAY&cabinet=202"
req "college-schedule-date-nomatch" GET "/colleges/$CID/schedules?date=$TODAY&title=zzz"
req "college-schedule-weekday" GET "/colleges/$CID/schedules?weekday=$(TZ=UTC date -d "$TODAY" +%A)&date="
req "college-schedule-week" GET "/colleges/$CID/schedules?week=current"

# ---------- replaces ----------
req "parser-replaces-ok" POST /parser/replaces "[
 {\"replaceId\":0,\"title\":\"Replacement\",\"cabinet\":\"777\",\"teacher\":\"NewT\",\"date\":\"$TODAY\",\"order\":2,\"studentGroupID\":$G1},
 {\"replaceId\":0,\"title\":\"OrphanRepl\",\"cabinet\":null,\"teacher\":null,\"date\":\"$TODAY\",\"order\":9,\"studentGroupID\":$G2}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-replaces-empty" POST /parser/replaces '[]' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-replaces-badgroup" POST /parser/replaces "[
 {\"replaceId\":0,\"title\":\"X\",\"cabinet\":null,\"teacher\":null,\"date\":\"$TODAY\",\"order\":3,\"studentGroupID\":99999}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "parser-replaces-emptytitle" POST /parser/replaces "[
 {\"replaceId\":0,\"title\":\"\",\"cabinet\":null,\"teacher\":null,\"date\":\"$TODAY\",\"order\":10,\"studentGroupID\":$G2}]" "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "group-schedule-with-repl" GET "/groups/$G1/schedules?date=$TODAY"
req "group-schedule-like-after-repl" GET "/groups/$G1/schedules?date=$TODAY&title=Repl"
req "group2-schedule-orphan-repl" GET "/groups/$G2/schedules?date=$TODAY"
req "college-schedule-after-repl" GET "/colleges/$CID/schedules?date=$TODAY"

# ---------- method-mismatch / 404 / options / head ----------
req "post-colleges"           POST /colleges '{}' "Bearer TestAdmin"
req "get-admin-parser"        GET /admin/parser "" "Bearer TestAdmin"
req "delete-admin-noauth"     DELETE /admin/parser/1
req "delete-admin-badid"      DELETE /admin/parser/xyz "" "Bearer TestAdmin"
req "delete-admin-nonexistent" DELETE /admin/parser/999 "" "Bearer TestAdmin"
req "get-swagger"             GET /swagger
req "get-swagger-docjson"     GET /swagger/doc.json
req "options-colleges"        OPTIONS /colleges "" "" "Origin: http://example.com"
req "options-colleges-preflight" OPTIONS /colleges "" "" "Origin: http://example.com" "Access-Control-Request-Method: GET"
req "get-with-origin"         GET /colleges "" "" "Origin: http://example.com"
req "head-colleges"           HEAD /colleges
req "weird-path"              GET /colleges/../groups
req "double-slash"            GET //colleges
req "unknown-path"            GET /nothing/here
req "delete-colleges"         DELETE /colleges "" "Bearer TestAdmin"
req "patch-parser-groups"     PATCH /parser/groups '{}' "Bearer $PARSER_TOKEN"
req "put-schedule"            PUT /colleges/1/schedules ''

req "get-swagger-json"        GET /swagger.json
req "swagger-trailing"        GET /swagger/
req "admin-options-noacm"     OPTIONS /admin/parser "" "" "Origin: http://example.com"
req "admin-get-405-with-origin" GET /admin/parser "" "" "Origin: http://example.com"
req "parser-trailing"         GET /parser/ "" ""
req "post-groups-trailing"    POST /parser/groups/ '{"campusId":1,"studentGroupNames":["g9"]}' "Bearer $PARSER_TOKEN" "Content-Type: application/json"
req "colleges-doubleslash-trailing" GET /colleges//
req "path-as-is-traversal"    GET /colleges/../groups "" "" "" "" "--path-as-is"
req "admin-delete-ok"         DELETE /admin/parser/$CID "" "Bearer TestAdmin"

# trailing parts
echo "=== DBSTATE"
$MY -N -e "SELECT 'colleges', COUNT(*) FROM colleges UNION SELECT 'campuses', COUNT(*) FROM campuses UNION SELECT 'groups', COUNT(*) FROM student_groups UNION SELECT 'lessons', COUNT(*) FROM lessons UNION SELECT 'replaces', COUNT(*) FROM replaces UNION SELECT 'calls', COUNT(*) FROM calls"
echo "=== GROUPIDS: $GALL"
