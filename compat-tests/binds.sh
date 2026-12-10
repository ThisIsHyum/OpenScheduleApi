#!/bin/bash
# Bind/content-type edge cases + schedule-mapper quirks.
# Usage: binds.sh BASE_URL MYSQL_SOCKET
BASE="$1"; SOCK="${2:-/tmp/mysql.sock}"
MY="/home/z/my-project/scripts/mycli.sh -u root --socket=$SOCK osadb"

req() { # req LABEL METHOD PATH BODY [CTYPE] [AUTH]
  local label="$1" method="$2" path="$3" body="$4" ctype="$5" auth="$6"
  echo "=== CASE: $label"
  local args=(curl -s --max-time 10 -o /tmp/resp_body -w "%{http_code}" -X "$method" "$BASE$path")
  [ -n "$body" ] && args+=(-d "$body")
  [ -n "$ctype" ] && args+=(-H "Content-Type: $ctype")
  [ -n "$auth" ] && args+=(-H "Authorization: $auth")
  local code; code=$("${args[@]}")
  echo "STATUS: $code"
  echo "BODY: $(cat /tmp/resp_body)"
  echo
}

$MY -e "SET FOREIGN_KEY_CHECKS=0; TRUNCATE colleges; TRUNCATE campuses; TRUNCATE student_groups; TRUNCATE lessons; TRUNCATE replaces; TRUNCATE calls; SET FOREIGN_KEY_CHECKS=1;" > /dev/null

# setup: college + groups + calls + lessons
req "setup-create" POST /admin/parser '{"collegeName":"test","campusNames":["a","b","c"]}' "application/json" "Bearer TestAdmin"
TOKEN=$(cat /tmp/resp_body | sed -E 's/.*"token":"([^"]+)".*/\1/')
req "setup-groups" POST /parser/groups '{"campusId":1,"studentGroupNames":["g1","g2"]}' "application/json" "Bearer $TOKEN"
req "setup-calls" POST /parser/calls '[{"callId":0,"weekday":1,"begins":"08:00","ends":"08:45","order":1},{"callId":0,"weekday":1,"begins":"08:55","ends":"09:40","order":2},{"callId":0,"weekday":4,"begins":"10:00","ends":"10:45","order":1},{"callId":0,"weekday":4,"begins":"11:00","ends":"11:45","order":2}]' "application/json" "Bearer $TOKEN"
TODAY=$(TZ=UTC date +%F)
req "setup-lessons" POST /parser/lessons "[
 {\"lessonId\":0,\"title\":\"Math\",\"cabinet\":\"101\",\"date\":\"$TODAY\",\"teacher\":\"Smith\",\"order\":1,\"studentGroupID\":1},
 {\"lessonId\":0,\"title\":\"Physics\",\"cabinet\":\"202\",\"date\":\"$TODAY\",\"teacher\":\"Jones\",\"order\":2,\"studentGroupID\":1},
 {\"lessonId\":0,\"title\":\"Chem\",\"cabinet\":\"303\",\"date\":\"$TODAY\",\"teacher\":\"White\",\"order\":1,\"studentGroupID\":2}]" "application/json" "Bearer $TOKEN"

# ---------- A: admin binds ----------
req "A1-json-truncated"   POST /admin/parser '{"collegeName":"trunc","campusNa' "application/json" "Bearer TestAdmin"
req "A2-json-openbrace"   POST /admin/parser '{' "application/json" "Bearer TestAdmin"
req "A3-form-ctype-json"  POST /admin/parser '{"collegeName":"cform","campusNames":["z"]}' "application/x-www-form-urlencoded" "Bearer TestAdmin"
req "A4-textplain"        POST /admin/parser '{"collegeName":"txt","campusNames":["z"]}' "text/plain" "Bearer TestAdmin"
req "A5-multipart"        POST /admin/parser '{"collegeName":"mp","campusNames":["z"]}' "multipart/form-data; boundary=X" "Bearer TestAdmin"
req "A6-json-charset"     POST /admin/parser '{"collegeName":"cs","campusNames":["z"]}' "application/json; charset=utf-8" "Bearer TestAdmin"
req "A7-json-extra-doc"   POST /admin/parser '{} {}' "application/json" "Bearer TestAdmin"
req "A8-json-noname"      POST /admin/parser '{"campusNames":["q1","q2"]}' "application/json" "Bearer TestAdmin"
req "A9-json-wrongtypes"  POST /admin/parser '{"collegeName":123,"campusNames":["z"]}' "application/json" "Bearer TestAdmin"
req "A10-json-upper-ctype" POST /admin/parser '{"collegeName":"uc","campusNames":["z"]}' "APPLICATION/JSON" "Bearer TestAdmin"

# ---------- B: parser/groups binds ----------
req "B1-form-ctype"       POST /parser/groups '{"campusId":1,"studentGroupNames":["gform"]}' "application/x-www-form-urlencoded" "Bearer $TOKEN"
req "B2-textplain"        POST /parser/groups '{"campusId":1,"studentGroupNames":["gtxt"]}' "text/plain" "Bearer $TOKEN"
req "B3-extra-fields"     POST /parser/groups '{"campusId":1,"studentGroupNames":["gextra"],"zzz":9}' "application/json" "Bearer $TOKEN"
req "B4-string-campusid"  POST /parser/groups '{"campusId":"1","studentGroupNames":["gstr"]}' "application/json" "Bearer $TOKEN"
req "B5-names-not-array"  POST /parser/groups '{"campusId":1,"studentGroupNames":"abc"}' "application/json" "Bearer $TOKEN"
req "B6-dup-names"        POST /parser/groups '{"campusId":1,"studentGroupNames":["d1","d1","d2"]}' "application/json" "Bearer $TOKEN"
req "B7-cid-null"         POST /parser/groups '{"campusId":null,"studentGroupNames":["gn"]}' "application/json" "Bearer $TOKEN"

# ---------- C: parser/calls binds ----------
req "C1-form-ctype"       POST /parser/calls '[{"weekday":1,"begins":"12:00","ends":"12:30","order":9}]' "application/x-www-form-urlencoded" "Bearer $TOKEN"
req "C2-weekday-string"   POST /parser/calls '[{"weekday":"1","begins":"12:00","ends":"12:30","order":9}]' "application/json" "Bearer $TOKEN"
req "C3-weekday-float"    POST /parser/calls '[{"weekday":1.5,"begins":"12:00","ends":"12:30","order":9}]' "application/json" "Bearer $TOKEN"
req "C4-extra-fields"     POST /parser/calls '[{"weekday":6,"begins":"18:00","ends":"18:30","order":3,"zzz":1}]' "application/json" "Bearer $TOKEN"
req "C5-callid-nonzero"   POST /parser/calls '[{"callId":77,"weekday":6,"begins":"19:00","ends":"19:30","order":4}]' "application/json" "Bearer $TOKEN"
req "C6-equal-times"      POST /parser/calls '[{"weekday":6,"begins":"20:00","ends":"20:00","order":5}]' "application/json" "Bearer $TOKEN"
req "C7-hour-1digit-min-1" POST /parser/calls '[{"weekday":6,"begins":"9:0","ends":"9:30","order":6}]' "application/json" "Bearer $TOKEN"

# ---------- D: parser/lessons binds ----------
req "D1-lessonid-nonzero" POST /parser/lessons '[{"lessonId":55,"title":"WithID","cabinet":"5","date":"'"$TODAY"'","teacher":"T","order":3,"studentGroupID":1}]' "application/json" "Bearer $TOKEN"
req "D2-extra-fields"     POST /parser/lessons '[{"title":"ExtraF","cabinet":"1","date":"'"$TODAY"'","teacher":"T","order":4,"studentGroupID":1,"q":1}]' "application/json" "Bearer $TOKEN"
req "D3-order-string"     POST /parser/lessons '[{"title":"OrdStr","cabinet":"1","date":"'"$TODAY"'","teacher":"T","order":"3","studentGroupID":1}]' "application/json" "Bearer $TOKEN"
req "D4-gid-string"       POST /parser/lessons '[{"title":"GidStr","cabinet":"1","date":"'"$TODAY"'","teacher":"T","order":5,"studentGroupID":"1"}]' "application/json" "Bearer $TOKEN"

# ---------- E: replaces (known broken upstream) ----------
req "E1-replaces-valid"   POST /parser/replaces '[{"replaceId":0,"title":"Repl1","cabinet":"9","teacher":"RT","date":"'"$TODAY"'","order":1,"studentGroupID":1}]' "application/json" "Bearer $TOKEN"
req "E2-replaces-gid0"    POST /parser/replaces '[{"replaceId":0,"title":"Repl0","date":"'"$TODAY"'","order":1,"studentGroupID":0}]' "application/json" "Bearer $TOKEN"

# ---------- F: schedule mapper quirks via direct SQL ----------
echo "=== SQL: insert replaces directly (lesson-matched and orphan)"
$MY -e "INSERT INTO replaces (title, cabinet, teacher, date, lesson_order, student_group_id) VALUES ('ReplMatched','R9','Replacer','$TODAY',2,1), ('ReplOrphan',NULL,NULL,'$TODAY',7,1);" && echo inserted
req "F1-schedule-with-replaces" GET "/groups/1/schedules?date=$TODAY"
req "F2-schedule-like-repl"     GET "/groups/1/schedules?date=$TODAY&title=Repl"
req "F3-schedule-like-match"    GET "/groups/1/schedules?date=$TODAY&title=Math"
req "F4-college-schedule"       GET "/colleges/1/schedules?date=$TODAY"

echo "=== SQL: replace for group with NO lessons that date (panic case?)"
TOMORROW=$(TZ=UTC date -d '+1 day' +%F)
$MY -e "INSERT INTO replaces (title, cabinet, teacher, date, lesson_order, student_group_id) VALUES ('PanicRepl','P','P','$TOMORROW',1,1);" && echo inserted
req "F5-replace-only-group"     GET "/groups/1/schedules?date=$TOMORROW"
req "F6-replace-only-college"   GET "/colleges/1/schedules?date=$TOMORROW"
req "F7-replace-only-campus"    GET "/campuses/1/schedules?date=$TOMORROW"

echo "=== DBSTATE"
$MY -N -e "SELECT 'colleges', COUNT(*) FROM colleges UNION SELECT 'campuses', COUNT(*) FROM campuses UNION SELECT 'groups', COUNT(*) FROM student_groups UNION SELECT 'lessons', COUNT(*) FROM lessons UNION SELECT 'replaces', COUNT(*) FROM replaces UNION SELECT 'calls', COUNT(*) FROM calls; SELECT id,name,college_id FROM colleges ORDER BY id; SELECT id,lesson_order,title,student_group_id FROM lessons ORDER BY id; SELECT id,call_order,weekday,college_id,begins,ends FROM calls ORDER BY id;"
