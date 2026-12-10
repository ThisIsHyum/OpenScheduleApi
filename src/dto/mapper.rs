//! Schedule mapper — a faithful port of `internal/dto/mapper` including the
//! upstream quirks:
//! - replaces always carry order 0 (see db module), so replace→lesson
//!   attachment only fires for lessons with order 0 and every (group, date)
//!   collapses into a single standalone entry;
//! - when a replace exists for a group that has no lessons at all in the
//!   result set, the Go original panics ("assignment to entry in nil map")
//!   which kills the whole Fiber/fasthttp process — replicated by exiting.

use std::collections::HashMap;

use chrono::{Datelike, NaiveDate};

use crate::db::{Call, Lesson, Replace};
use crate::dto::{HourMinute, ScheduleLessonResponse, ScheduleReplaceResponse, ScheduleResponse};

/// Like a Go map: later writes with the same key overwrite earlier ones.
fn replaces_to_map(replaces: &[Replace]) -> HashMap<(u64, NaiveDate, u64), ScheduleReplaceResponse> {
    let mut map = HashMap::new();
    for r in replaces {
        map.insert(
            (r.student_group_id, r.date, r.order),
            ScheduleReplaceResponse {
                title: r.title.clone(),
                cabinet: r.cabinet.clone(),
                teacher: r.teacher.clone(),
            },
        );
    }
    map
}

fn calls_to_map(calls: &[Call]) -> HashMap<(i32, u64), Call> {
    let mut map = HashMap::new();
    for c in calls {
        map.insert((c.weekday, c.order), c.clone());
    }
    map
}

fn new_schedule_lesson(
    title: String,
    cabinet: String,
    teacher: String,
    order: u64,
    date: NaiveDate,
    replace: Option<ScheduleReplaceResponse>,
    map_calls: &HashMap<(i32, u64), Call>,
) -> ScheduleLessonResponse {
    // Go: mapCalls[lesson.Date.Weekday()][lesson.Order] — missing → zero time.
    let call = map_calls.get(&(crate::weekdays::go_weekday(date.weekday()), order));
    let (start, end) = match call {
        Some(c) => (c.begins, c.ends),
        None => (HourMinute::zero(), HourMinute::zero()),
    };
    ScheduleLessonResponse {
        title,
        cabinet,
        teacher,
        order,
        start_time: start,
        end_time: end,
        replace,
    }
}

/// Mirrors `mapper.NewSchedules`. Returns None when there is no data at all
/// (JSON body `null`, exactly like a Go nil slice).
pub fn new_schedules(
    lessons: &[Lesson],
    replaces: &[Replace],
    calls: &[Call],
) -> Option<Vec<ScheduleResponse>> {
    if lessons.is_empty() && replaces.is_empty() {
        return None;
    }

    let map_replaces = replaces_to_map(replaces);
    let map_calls = calls_to_map(calls);

    // mapLessons: map[groupID]map[date][]lesson — preserves Go's structure so
    // the standalone-append can detect a missing group (nil map) like Go does.
    let mut map_lessons: HashMap<u64, HashMap<NaiveDate, Vec<ScheduleLessonResponse>>> = HashMap::new();
    for lesson in lessons {
        let group = map_lessons
            .entry(lesson.student_group_id)
            .or_default()
            .entry(lesson.date)
            .or_default();
        let replace = map_replaces
            .get(&(lesson.student_group_id, lesson.date, lesson.order))
            .cloned();
        group.push(new_schedule_lesson(
            lesson.title.clone(),
            lesson.cabinet.clone(),
            lesson.teacher.clone(),
            lesson.order,
            lesson.date,
            replace,
            &map_calls,
        ));
    }

    // Standalone replaces: appended after lessons, exactly as in Go.
    for ((group_id, date, _order), replace) in map_replaces.iter() {
        let group = match map_lessons.get_mut(group_id) {
            Some(g) => g,
            None => go_nil_map_panic(),
        };
        group.entry(*date).or_default().push(new_schedule_lesson(
            String::new(),
            String::new(),
            String::new(),
            0,
            *date,
            Some(replace.clone()),
            &map_calls,
        ));
    }

    let mut schedule_responses: Vec<ScheduleResponse> = Vec::new();
    for (group_id, group_lessons) in map_lessons.iter() {
        for (date, resps) in group_lessons.iter() {
            schedule_responses.push(ScheduleResponse {
                group_id: *group_id,
                date: *date,
                lessons: resps.clone(),
            });
        }
    }

    schedule_responses.sort_by(|a, b| (a.date, a.group_id).cmp(&(b.date, b.group_id)));
    Some(schedule_responses)
}

/// The Go original panics here ("assignment to entry in nil map"), which
/// fasthttp does not recover: the whole server process terminates. Kept for
/// 100% behavioral compatibility (documented in the README).
fn go_nil_map_panic() -> ! {
    crate::logger::error("panic: assignment to entry in nil map");
    eprintln!("goroutine panic: assignment to entry in nil map");
    std::process::exit(2);
}
