//! Data transfer objects. Field names, order and JSON semantics are
//! byte-compatible with the Go original (`internal/dto`):
//! - `null` into numbers/strings/slices yields the zero value (Go json rule);
//! - `Date` accepts only strict `yyyy-mm-dd`, `HourMinute` only `H:MM`/`HH:MM`;
//! - pointer fields serialize only when set (Go `omitempty` on pointers);
//! - empty slices are omitted (Go `omitempty` on slices).

pub mod mapper;

use chrono::NaiveDate;
use chrono::Timelike;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

// ---------- Go-compatible primitive deserializers ----------

mod de {
    use super::*;

    /// u64: `null` -> 0 (Go leaves the zero value), integers accepted,
    /// everything else (floats, strings, bools) is an error like Go.
    pub fn go_u64<'de, D>(deserializer: D) -> Result<u64, D::Error>
    where
        D: Deserializer<'de>,
    {
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Null => Ok(0),
            serde_json::Value::Number(n) if n.is_u64() => Ok(n.as_u64().unwrap()),
            other => Err(serde::de::Error::custom(format!(
                "json: cannot unmarshal {} into Go value of type uint",
                go_type_name(&other)
            ))),
        }
    }

    /// i32 (used for Go `time.Weekday`): `null` -> 0.
    pub fn go_i32<'de, D>(deserializer: D) -> Result<i32, D::Error>
    where
        D: Deserializer<'de>,
    {
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Null => Ok(0),
            serde_json::Value::Number(n) if n.is_i64() => Ok(n.as_i64().unwrap() as i32),
            other => Err(serde::de::Error::custom(format!(
                "json: cannot unmarshal {} into Go value of type int",
                go_type_name(&other)
            ))),
        }
    }

    /// String: `null` -> "" (Go leaves the zero value).
    pub fn go_string<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Null => Ok(String::new()),
            serde_json::Value::String(s) => Ok(s),
            other => Err(serde::de::Error::custom(format!(
                "json: cannot unmarshal {} into Go value of type string",
                go_type_name(&other)
            ))),
        }
    }

    /// Vec<String>: `null` -> empty vec (Go leaves the nil slice).
    pub fn go_vec_string<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Null => Ok(Vec::new()),
            serde_json::Value::Array(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    match item {
                        serde_json::Value::String(s) => out.push(s),
                        other => {
                            return Err(serde::de::Error::custom(format!(
                                "json: cannot unmarshal {} into Go value of type string",
                                go_type_name(&other)
                            )))
                        }
                    }
                }
                Ok(out)
            }
            other => Err(serde::de::Error::custom(format!(
                "json: cannot unmarshal {} into Go value of type []string",
                go_type_name(&other)
            ))),
        }
    }

    fn go_type_name(v: &serde_json::Value) -> &'static str {
        match v {
            serde_json::Value::Null => "null",
            serde_json::Value::Bool(_) => "bool",
            serde_json::Value::Number(n) if n.is_f64() => "number 1.5 (float64)",
            serde_json::Value::Number(_) => "number",
            serde_json::Value::String(_) => "string",
            serde_json::Value::Array(_) => "array",
            serde_json::Value::Object(_) => "object",
        }
    }
}

// ---------- Date (yyyy-mm-dd, strict like Go time.DateOnly) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DDate(pub NaiveDate);

impl Default for DDate {
    // Go zero time.Time formats as 0001-01-01.
    fn default() -> Self {
        DDate(NaiveDate::from_ymd_opt(1, 1, 1).unwrap())
    }
}

impl DDate {
    pub fn parse_strict(s: &str) -> Result<DDate, ()> {
        crate::filters::parse_date_only(s).map(DDate)
    }
}

impl Serialize for DDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.format("%Y-%m-%d").to_string())
    }
}

impl<'de> Deserialize<'de> for DDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        DDate::parse_strict(&s).map_err(|_| {
            serde::de::Error::custom("parsing time: invalid date format (expected yyyy-mm-dd)")
        })
    }
}

// ---------- HourMinute (input "H:MM"/"HH:MM" like Go "15:04"; output "HH:MM:SS") ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HourMinute {
    pub hour: u32,
    pub minute: u32,
}

impl HourMinute {
    /// Mirrors Go `time.Parse("15:04", s)`: 1-2 digit hour, exactly 2 digit
    /// minute, range-checked.
    pub fn parse_go(s: &str) -> Result<HourMinute, ()> {
        let b = s.as_bytes();
        let colon = b.iter().position(|c| *c == b':').ok_or(())?;
        if colon == 0 || colon > 2 {
            return Err(());
        }
        let hour_s = &s[..colon];
        let min_s = &s[colon + 1..];
        if !hour_s.bytes().all(|c| c.is_ascii_digit()) {
            return Err(());
        }
        if min_s.len() != 2 || !min_s.bytes().all(|c| c.is_ascii_digit()) {
            return Err(());
        }
        let hour: u32 = hour_s.parse().map_err(|_| ())?;
        let minute: u32 = min_s.parse().map_err(|_| ())?;
        if hour > 23 || minute > 59 {
            return Err(());
        }
        Ok(HourMinute { hour, minute })
    }

    /// From a MySQL TIME value; seconds are truncated exactly like
    /// `gorm.io/datatypes.Time` in the original.
    pub fn from_db_time(t: chrono::NaiveTime) -> HourMinute {
        HourMinute { hour: t.hour(), minute: t.minute() }
    }

    pub fn zero() -> HourMinute {
        HourMinute { hour: 0, minute: 0 }
    }
}

impl Serialize for HourMinute {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Go: time.Date(1970,1,1,h,m,0,0).Format("15:04:05") — hours wrap
        // modulo a day, seconds are always 00.
        let h = ((self.hour as i64 % 24) + 24) % 24;
        serializer.serialize_str(&format!("{:02}:{:02}:00", h, self.minute))
    }
}

impl<'de> Deserialize<'de> for HourMinute {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        HourMinute::parse_go(&s)
            .map_err(|_| serde::de::Error::custom("parsing time \"15:04\": cannot parse invalid time"))
    }
}

// ---------- requests ----------

#[derive(Debug, Default, Deserialize)]
pub struct NewParserRequest {
    #[serde(rename = "collegeName", deserialize_with = "de::go_string", default)]
    pub college_name: String,
    #[serde(rename = "campusNames", default, deserialize_with = "de::go_vec_string")]
    pub campus_names: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateGroupsRequest {
    #[serde(rename = "campusId", deserialize_with = "de::go_u64", default)]
    pub campus_id: u64,
    #[serde(rename = "studentGroupNames", default, deserialize_with = "de::go_vec_string")]
    pub student_group_names: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CallInput {
    #[serde(rename = "callId", deserialize_with = "de::go_u64", default)]
    pub call_id: u64,
    #[serde(deserialize_with = "de::go_i32", default)]
    pub weekday: i32,
    #[serde(default)]
    pub begins: HourMinute,
    #[serde(default)]
    pub ends: HourMinute,
    #[serde(deserialize_with = "de::go_u64", default)]
    pub order: u64,
}

#[derive(Debug, Deserialize)]
pub struct LessonInput {
    #[serde(rename = "lessonId", deserialize_with = "de::go_u64", default)]
    pub lesson_id: u64,
    #[serde(deserialize_with = "de::go_string", default)]
    pub title: String,
    #[serde(deserialize_with = "de::go_string", default)]
    pub cabinet: String,
    #[serde(default)]
    pub date: DDate,
    #[serde(deserialize_with = "de::go_string", default)]
    pub teacher: String,
    #[serde(deserialize_with = "de::go_u64", default)]
    pub order: u64,
    #[serde(rename = "studentGroupID", deserialize_with = "de::go_u64", default)]
    pub student_group_id: u64,
}

#[derive(Debug, Deserialize)]
pub struct ReplaceInput {
    #[serde(rename = "replaceId", deserialize_with = "de::go_u64", default)]
    pub replace_id: u64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub cabinet: Option<String>,
    #[serde(default)]
    pub teacher: Option<String>,
    #[serde(default)]
    pub date: DDate,
    #[serde(deserialize_with = "de::go_u64", default)]
    pub order: u64,
    #[serde(rename = "studentGroupID", deserialize_with = "de::go_u64", default)]
    pub student_group_id: u64,
}

// ---------- responses ----------

#[derive(Debug, Serialize)]
pub struct NewParserResponse {
    pub token: String,
}

#[derive(Debug, Serialize)]
pub struct GetParserResponse {
    #[serde(rename = "collegeId")]
    pub college_id: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CollegeResponse {
    #[serde(rename = "collegeId")]
    pub id: u64,
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub campuses: Vec<CampusResponse>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CampusResponse {
    #[serde(rename = "campusId")]
    pub id: u64,
    pub name: String,
    #[serde(rename = "groups", skip_serializing_if = "Vec::is_empty")]
    pub student_groups: Vec<StudentGroupResponse>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudentGroupResponse {
    #[serde(rename = "studentGroupId")]
    pub id: u64,
    pub name: String,
    #[serde(rename = "campusId")]
    pub campus_id: u64,
}

#[derive(Debug, Serialize)]
pub struct DateResponse {
    pub date: DDate,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    #[serde(rename = "statusCode")]
    pub status_code: u16,
    pub error: String,
}

impl ErrorResponse {
    pub fn new(err: &str, status_code: u16) -> Self {
        ErrorResponse { status_code, error: err.to_string() }
    }

    /// Serialized Go-style (HTML characters escaped) — ready to send as a body.
    pub fn body(&self) -> Vec<u8> {
        crate::gojson::to_go_json(self)
    }
}

// ---------- schedule responses ----------

#[derive(Debug, Clone, Serialize)]
pub struct ScheduleReplaceResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cabinet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub teacher: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScheduleLessonResponse {
    pub title: String,
    pub cabinet: String,
    pub teacher: String,
    pub order: u64,
    #[serde(rename = "startTime")]
    pub start_time: HourMinute,
    #[serde(rename = "endTime")]
    pub end_time: HourMinute,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replace: Option<ScheduleReplaceResponse>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScheduleResponse {
    #[serde(rename = "groupId")]
    pub group_id: u64,
    /// Go serializes `time.Time` (UTC midnight) as RFC3339: "2026-12-10T00:00:00Z".
    pub date: NaiveDate,
    pub lessons: Vec<ScheduleLessonResponse>,
}

impl ScheduleResponse {
    pub fn body_list(list: &[ScheduleResponse]) -> Vec<u8> {
        // Serialize manually to emit the RFC3339 date exactly as Go does.
        #[derive(Serialize)]
        struct DateStr<'a> {
            #[serde(rename = "groupId")]
            group_id: u64,
            date: String,
            lessons: &'a [ScheduleLessonResponse],
        }
        let items: Vec<DateStr> = list
            .iter()
            .map(|s| DateStr {
                group_id: s.group_id,
                date: format!("{}T00:00:00Z", s.date.format("%Y-%m-%d")),
                lessons: &s.lessons,
            })
            .collect();
        to_go_json(&items)
    }
}

pub use crate::gojson::to_go_json;

#[cfg(test)]
mod bind_tests {
    use super::*;

    #[test]
    fn parses_new_parser_request() {
        let r: Result<NewParserRequest, _> = serde_json::from_str(r#"{"collegeName":"dbg","campusNames":["x"]}"#);
        println!("{:?}", r);
        assert!(r.is_ok());
    }
}
