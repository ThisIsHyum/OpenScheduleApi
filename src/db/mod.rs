//! Database layer. Every statement mirrors the SQL the Go original emits
//! through GORM — including upstream quirks that are part of the observable
//! API contract (see README "Upstream behaviors preserved"):
//! - creating an empty slice fails with GORM's "empty slice found";
//! - student-group upsert uses `ON DUPLICATE KEY UPDATE id=id`;
//! - replaces are written against a non-existent `replace_order` column
//!   (upstream bug → every POST /parser/replaces returns 500);
//! - the schedule SELECT aliases `re.lesson_order` as `replace_lesson_order`,
//!   which the GORM model cannot scan → replaces always carry order 0.

use chrono::NaiveDate;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions};
use sqlx::Row;

use crate::config::DbConfig;
use crate::dto::HourMinute;

#[derive(Debug)]
pub enum RepoError {
    NotFound,
    /// GORM's gorm.ErrEmptySlice equivalent ("empty slice found").
    EmptySlice,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for RepoError {
    fn from(e: sqlx::Error) -> Self {
        RepoError::Db(e)
    }
}

impl RepoError {
    pub fn log_message(&self) -> String {
        match self {
            RepoError::NotFound => "not found".to_string(),
            RepoError::EmptySlice => "empty slice found".to_string(),
            RepoError::Db(e) => format!("{}", e),
        }
    }
}

pub type RepoResult<T> = Result<T, RepoError>;

#[derive(Debug, Clone)]
#[allow(dead_code)] // `token` mirrors the Go domain struct
pub struct College {
    pub id: u64,
    pub name: String,
    pub token: String,
}

#[derive(Debug, Clone)]
pub struct Campus {
    pub id: u64,
    pub name: String,
    pub college_id: u64,
}

#[derive(Debug, Clone)]
pub struct StudentGroup {
    pub id: u64,
    pub name: String,
    pub campus_id: u64,
}

#[derive(Debug, Clone)]
pub struct Lesson {
    pub id: u64,
    pub title: String,
    pub cabinet: String,
    pub teacher: String,
    pub date: NaiveDate,
    pub order: u64,
    pub student_group_id: u64,
}

/// Replaces coming from the schedule SELECT always have order = 0
/// (upstream scanning quirk).
#[derive(Debug, Clone)]
pub struct Replace {
    pub id: u64,
    pub title: Option<String>,
    pub cabinet: Option<String>,
    pub teacher: Option<String>,
    pub date: NaiveDate,
    pub order: u64,
    pub student_group_id: u64,
}

#[derive(Debug, Clone)]
pub struct Call {
    pub id: u64,
    pub weekday: i32,
    pub begins: HourMinute,
    pub ends: HourMinute,
    pub order: u64,
    pub college_id: u64,
}

pub async fn create_pool(cfg: &DbConfig) -> Result<MySqlPool, sqlx::Error> {
    // GORM DSN: user:pass@(host:port)/db?charset=utf8&parseTime=True —
    // go-sql-driver issues `SET NAMES utf8` per connection; replicate that.
    let opts = MySqlConnectOptions::new()
        .host(&cfg.host)
        .port(cfg.port)
        .username(&cfg.user)
        .password(&cfg.password)
        .database(&cfg.dbname)
        .charset("utf8mb4");
    MySqlPoolOptions::new()
        .max_connections(10)
        .after_connect(|conn, _meta| {
            Box::pin(async move {
                sqlx::query("SET NAMES utf8").execute(conn).await?;
                Ok(())
            })
        })
        .connect_with(opts)
        .await
}

// ---------------------------------------------------------------- colleges

pub async fn college_create(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    name: &str,
    token: &str,
) -> RepoResult<u64> {
    let res = sqlx::query("INSERT INTO `colleges` (`name`,`token`) VALUES (?, ?)")
        .bind(name)
        .bind(token)
        .execute(&mut **tx)
        .await?;
    Ok(res.last_insert_id())
}

pub async fn college_get(pool: &MySqlPool, id: u64) -> RepoResult<College> {
    let row = sqlx::query("SELECT * FROM `colleges` WHERE `colleges`.`id` = ? ORDER BY `colleges`.`id` LIMIT 1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(RepoError::NotFound)?;
    Ok(College { id: row.get("id"), name: row.get("name"), token: row.get("token") })
}

pub async fn college_get_by_name(pool: &MySqlPool, name: &str) -> RepoResult<Vec<College>> {
    let rows = sqlx::query("SELECT * FROM `colleges` WHERE name = ?")
        .bind(name)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| College { id: r.get("id"), name: r.get("name"), token: r.get("token") })
        .collect())
}

pub async fn college_get_all(pool: &MySqlPool) -> RepoResult<Vec<College>> {
    let rows = sqlx::query("SELECT * FROM `colleges`").fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|r| College { id: r.get("id"), name: r.get("name"), token: r.get("token") })
        .collect())
}

pub async fn college_get_by_token(pool: &MySqlPool, token: &str) -> RepoResult<College> {
    let row =
        sqlx::query("SELECT * FROM `colleges` WHERE token = ? ORDER BY `colleges`.`id` LIMIT 1")
            .bind(token)
            .fetch_optional(pool)
            .await?
            .ok_or(RepoError::NotFound)?;
    Ok(College { id: row.get("id"), name: row.get("name"), token: row.get("token") })
}

pub async fn college_delete(pool: &MySqlPool, id: u64) -> RepoResult<()> {
    let res = sqlx::query("DELETE FROM `colleges` WHERE `colleges`.`id` = ?")
        .bind(id)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(RepoError::NotFound);
    }
    Ok(())
}

/// Mirrors GORM `Scan`: no row is NOT an error here — the zero-structure is
/// returned (used by GET /groups/{id}/schedules → 200 `null`).
pub async fn college_get_by_group_id(pool: &MySqlPool, group_id: u64) -> RepoResult<College> {
    let row = sqlx::query(
        "SELECT co.id, co.name FROM student_groups AS sg \
         JOIN campuses AS c ON c.id = sg.campus_id \
         JOIN colleges AS co ON co.id = c.college_id WHERE sg.id = ?",
    )
    .bind(group_id)
    .fetch_optional(pool)
    .await?;
    match row {
        Some(r) => Ok(College { id: r.get("id"), name: r.get("name"), token: String::new() }),
        None => Ok(College { id: 0, name: String::new(), token: String::new() }),
    }
}

pub async fn college_last_lesson_date(pool: &MySqlPool, college_id: u64) -> RepoResult<Option<NaiveDate>> {
    let row = sqlx::query(
        "SELECT MAX(l.date) FROM campuses AS c \
         JOIN student_groups AS sg ON sg.campus_id = c.id \
         JOIN lessons AS l ON l.student_group_id = sg.id \
         WHERE c.college_id = ?",
    )
    .bind(college_id)
    .fetch_one(pool)
    .await?;
    Ok(row.try_get::<Option<NaiveDate>, _>(0).unwrap_or(None))
}

// ---------------------------------------------------------------- campuses

pub async fn campus_create_many(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    college_id: u64,
    names: &[String],
) -> RepoResult<()> {
    if names.is_empty() {
        return Err(RepoError::EmptySlice);
    }
    let q = String::from("INSERT INTO `campuses` (`name`,`college_id`)");
    let mut qb = sqlx::QueryBuilder::<sqlx::MySql>::new(q);
    qb.push_values(names, |mut b, name| {
        b.push_bind(name).push_bind(college_id);
    });
    qb.build().execute(&mut **tx).await?;
    Ok(())
}

pub async fn campus_get_by_id(pool: &MySqlPool, id: u64) -> RepoResult<Campus> {
    let row = sqlx::query("SELECT * FROM `campuses` WHERE `campuses`.`id` = ? ORDER BY `campuses`.`id` LIMIT 1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(RepoError::NotFound)?;
    Ok(Campus { id: row.get("id"), name: row.get("name"), college_id: row.get("college_id") })
}

pub async fn campus_get_by_name(pool: &MySqlPool, college_id: u64, name: &str) -> RepoResult<Vec<Campus>> {
    let rows = sqlx::query("SELECT * FROM `campuses` WHERE college_id = ? AND name = ?")
        .bind(college_id)
        .bind(name)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| Campus { id: r.get("id"), name: r.get("name"), college_id: r.get("college_id") })
        .collect())
}

pub async fn campus_get_by_college_id(pool: &MySqlPool, college_id: u64) -> RepoResult<Vec<Campus>> {
    let rows = sqlx::query("SELECT * FROM `campuses` WHERE college_id = ?")
        .bind(college_id)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| Campus { id: r.get("id"), name: r.get("name"), college_id: r.get("college_id") })
        .collect())
}

pub async fn campus_get_by_college_ids(pool: &MySqlPool, ids: &[u64]) -> RepoResult<Vec<Campus>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb = sqlx::QueryBuilder::new("SELECT * FROM `campuses` WHERE college_id IN (");
    let mut sep = "";
    for id in ids {
        qb.push(sep).push_bind(*id);
        sep = ", ";
    }
    qb.push(")");
    let rows = qb.build().fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|r| Campus { id: r.get("id"), name: r.get("name"), college_id: r.get("college_id") })
        .collect())
}

pub async fn campus_last_lesson_date(pool: &MySqlPool, campus_id: u64) -> RepoResult<Option<NaiveDate>> {
    let row = sqlx::query(
        "SELECT MAX(l.date) FROM student_groups AS sg \
         JOIN lessons AS l ON l.student_group_id = sg.id WHERE sg.campus_id = ?",
    )
    .bind(campus_id)
    .fetch_one(pool)
    .await?;
    Ok(row.try_get::<Option<NaiveDate>, _>(0).unwrap_or(None))
}

// ------------------------------------------------------------ student groups

pub async fn group_upsert_many(pool: &MySqlPool, groups: &[(String, u64)]) -> RepoResult<()> {
    if groups.is_empty() {
        return Err(RepoError::EmptySlice);
    }
    // GORM OnConflict{DoNothing:true} on MySQL → ON DUPLICATE KEY UPDATE `id`=`id`.
    let mut qb = sqlx::QueryBuilder::new(
        "INSERT INTO `student_groups` (`name`,`campus_id`)",
    );
    qb.push_values(groups, |mut b, (name, campus_id)| {
        b.push_bind(name).push_bind(campus_id);
    });
    qb.push(" ON DUPLICATE KEY UPDATE `id`=`id`");
    qb.build().execute(pool).await?;
    Ok(())
}

fn row_to_group(r: &sqlx::mysql::MySqlRow) -> StudentGroup {
    StudentGroup { id: r.get("id"), name: r.get("name"), campus_id: r.get("campus_id") }
}

pub async fn group_get_by_id(pool: &MySqlPool, id: u64) -> RepoResult<StudentGroup> {
    let row = sqlx::query("SELECT * FROM `student_groups` WHERE `student_groups`.`id` = ? ORDER BY `student_groups`.`id` LIMIT 1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(RepoError::NotFound)?;
    Ok(row_to_group(&row))
}

pub async fn group_get_by_campus_id(pool: &MySqlPool, campus_id: u64) -> RepoResult<Vec<StudentGroup>> {
    let rows = sqlx::query("SELECT * FROM `student_groups` WHERE campus_id = ?")
        .bind(campus_id)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(row_to_group).collect())
}

pub async fn group_get_by_campus_ids(pool: &MySqlPool, ids: &[u64]) -> RepoResult<Vec<StudentGroup>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb = sqlx::QueryBuilder::new("SELECT * FROM `student_groups` WHERE campus_id IN (");
    let mut sep = "";
    for id in ids {
        qb.push(sep).push_bind(*id);
        sep = ", ";
    }
    qb.push(")");
    let rows = qb.build().fetch_all(pool).await?;
    Ok(rows.iter().map(row_to_group).collect())
}

pub async fn group_get_by_campus_id_and_name(
    pool: &MySqlPool,
    campus_id: u64,
    name: &str,
) -> RepoResult<Vec<StudentGroup>> {
    let rows = sqlx::query("SELECT * FROM `student_groups` WHERE campus_id = ? AND name = ?")
        .bind(campus_id)
        .bind(name)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(row_to_group).collect())
}

/// Upstream bug preserved: filters on the non-existent `college_id` column of
/// `student_groups` → MySQL error 1054 → HTTP 500 (GET /colleges/{id}/groups?name=…).
pub async fn group_get_by_college_id_and_name(
    pool: &MySqlPool,
    college_id: u64,
    name: &str,
) -> RepoResult<Vec<StudentGroup>> {
    let rows = sqlx::query("SELECT * FROM `student_groups` WHERE college_id = ? AND name = ?")
        .bind(college_id)
        .bind(name)
        .fetch_all(pool)
        .await?;
    Ok(rows.iter().map(row_to_group).collect())
}

pub async fn group_get_by_college_id(pool: &MySqlPool, college_id: u64) -> RepoResult<Vec<StudentGroup>> {
    let rows = sqlx::query(
        "SELECT student_groups.* FROM `student_groups` \
         JOIN campuses ON campuses.id = student_groups.campus_id \
         WHERE campuses.college_id = ?",
    )
    .bind(college_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(row_to_group).collect())
}

pub async fn group_last_lesson_date(pool: &MySqlPool, group_id: u64) -> RepoResult<Option<NaiveDate>> {
    let row = sqlx::query("SELECT MAX(date) FROM `lessons` WHERE student_group_id = ?")
        .bind(group_id)
        .fetch_one(pool)
        .await?;
    Ok(row.try_get::<Option<NaiveDate>, _>(0).unwrap_or(None))
}

// ------------------------------------------------------------------ lessons

/// INSERT IGNORE multi-row statement, identical to GORM
/// `clause.Insert{Modifier: "IGNORE"}` (zero IDs omitted).
pub async fn lesson_add(pool: &MySqlPool, lessons: &[Lesson]) -> RepoResult<()> {
    if lessons.is_empty() {
        return Err(RepoError::EmptySlice);
    }
    let with_id = lessons.iter().any(|l| l.id != 0);
    let mut qb = if with_id {
        sqlx::QueryBuilder::new("INSERT IGNORE INTO `lessons` (`id`,`title`,`cabinet`,`teacher`,`date`,`lesson_order`,`student_group_id`)")
    } else {
        sqlx::QueryBuilder::new("INSERT IGNORE INTO `lessons` (`title`,`cabinet`,`teacher`,`date`,`lesson_order`,`student_group_id`)")
    };
    qb.push_values(lessons, |mut b, l| {
        if with_id {
            b.push_bind(l.id);
        }
        b.push_bind(&l.title)
            .push_bind(&l.cabinet)
            .push_bind(&l.teacher)
            .push_bind(l.date.format("%Y-%m-%d").to_string())
            .push_bind(l.order)
            .push_bind(l.student_group_id);
    });
    qb.build().execute(pool).await?;
    Ok(())
}

// ----------------------------------------------------------------- replaces

/// Upstream bug preserved: the model column is `replace_order` but the table
/// has `lesson_order` → MySQL 1054 on every insert → HTTP 500.
pub async fn replace_add(pool: &MySqlPool, replaces: &[Replace]) -> RepoResult<()> {
    if replaces.is_empty() {
        return Err(RepoError::EmptySlice);
    }
    let with_id = replaces.iter().any(|r| r.id != 0);
    let mut qb = if with_id {
        sqlx::QueryBuilder::new("INSERT INTO `replaces` (`id`,`title`,`cabinet`,`teacher`,`date`,`replace_order`,`student_group_id`)")
    } else {
        sqlx::QueryBuilder::new("INSERT INTO `replaces` (`title`,`cabinet`,`teacher`,`date`,`replace_order`,`student_group_id`)")
    };
    qb.push_values(replaces, |mut b, r| {
        if with_id {
            b.push_bind(r.id);
        }
        b.push_bind(&r.title)
            .push_bind(&r.cabinet)
            .push_bind(&r.teacher)
            .push_bind(r.date.format("%Y-%m-%d").to_string())
            .push_bind(r.order)
            .push_bind(r.student_group_id);
    });
    qb.push(" ON DUPLICATE KEY UPDATE `title`=VALUES(`title`),`cabinet`=VALUES(`cabinet`),`teacher`=VALUES(`teacher`)");
    qb.build().execute(pool).await?;
    Ok(())
}

// -------------------------------------------------------------------- calls

pub async fn call_upsert_many(pool: &MySqlPool, calls: &[Call]) -> RepoResult<()> {
    if calls.is_empty() {
        return Err(RepoError::EmptySlice);
    }
    let with_id = calls.iter().any(|c| c.id != 0);
    let mut qb = if with_id {
        sqlx::QueryBuilder::new("INSERT INTO `calls` (`id`,`weekday`,`begins`,`ends`,`call_order`,`college_id`)")
    } else {
        sqlx::QueryBuilder::new("INSERT INTO `calls` (`weekday`,`begins`,`ends`,`call_order`,`college_id`)")
    };
    qb.push_values(calls, |mut b, c| {
        if with_id {
            b.push_bind(c.id);
        }
        b.push_bind(c.weekday)
            .push_bind(format!("{:02}:{:02}:00", c.begins.hour, c.begins.minute))
            .push_bind(format!("{:02}:{:02}:00", c.ends.hour, c.ends.minute))
            .push_bind(c.order)
            .push_bind(c.college_id);
    });
    qb.push(" ON DUPLICATE KEY UPDATE `begins`=VALUES(`begins`),`ends`=VALUES(`ends`)");
    qb.build().execute(pool).await?;
    Ok(())
}

pub async fn call_get_by_college_id(pool: &MySqlPool, college_id: u64) -> RepoResult<Vec<Call>> {
    let rows = sqlx::query("SELECT * FROM `calls` WHERE college_id = ?")
        .bind(college_id)
        .fetch_all(pool)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let begins: chrono::NaiveTime = r.get("begins");
            let ends: chrono::NaiveTime = r.get("ends");
            Call {
                id: r.get("id"),
                weekday: r.get::<u8, _>("weekday") as i32,
                begins: HourMinute::from_db_time(begins),
                ends: HourMinute::from_db_time(ends),
                order: r.get::<u8, _>("call_order") as u64,
                college_id: r.get("college_id"),
            }
        })
        .collect())
}

// ----------------------------------------------------------------- schedules

#[derive(Debug, Default)]
struct ScheduleRawRow {
    lesson_id: Option<u64>,
    lesson_title: Option<String>,
    lesson_cabinet: Option<String>,
    lesson_teacher: Option<String>,
    lesson_date: Option<NaiveDate>,
    lesson_order: Option<u32>,
    lesson_student_group_id: Option<u64>,

    replace_id: Option<u64>,
    replace_title: Option<String>,
    replace_cabinet: Option<String>,
    replace_teacher: Option<String>,
    replace_date: Option<NaiveDate>,
    // NOTE: `replace_lesson_order` is intentionally NOT read — the Go model
    // cannot scan it either (embedded-prefix mismatch) so Order stays 0.
    replace_student_group_id: Option<u64>,
}

const SCHEDULE_SELECT: &str = 
    "le.id AS lesson_id, le.title AS lesson_title, le.cabinet AS lesson_cabinet, le.teacher AS lesson_teacher, le.date AS lesson_date, le.lesson_order AS lesson_lesson_order, le.student_group_id AS lesson_student_group_id, \
     re.id AS replace_id, re.title AS replace_title, re.cabinet AS replace_cabinet, re.teacher AS replace_teacher, re.date AS replace_date, re.lesson_order AS replace_lesson_order, re.student_group_id AS replace_student_group_id";

fn bind_date_filter(qb: &mut sqlx::QueryBuilder<'_, sqlx::MySql>, prefix: &str, from: NaiveDate, to: Option<NaiveDate>) {
    let from_str = from.format("%Y-%m-%d").to_string();
    match to {
        Some(to) => {
            let to_str = to.format("%Y-%m-%d").to_string();
            qb.push(format_args!(" AND {}.date BETWEEN ", prefix))
                .push_bind(from_str)
                .push(" AND ")
                .push_bind(to_str);
        }
        None => {
            qb.push(format_args!(" AND {}.date = ", prefix)).push_bind(from_str);
        }
    }
}

fn bind_likes(qb: &mut sqlx::QueryBuilder<'_, sqlx::MySql>, prefix: &str, filter: &crate::filters::ScheduleFilter) {
    if !filter.like_teacher.is_empty() {
        qb.push(format_args!(" AND {}.teacher LIKE ", prefix))
            .push_bind(format!("%{}%", filter.like_teacher));
    }
    if !filter.like_cabinet.is_empty() {
        qb.push(format_args!(" AND {}.cabinet LIKE ", prefix))
            .push_bind(format!("%{}%", filter.like_cabinet));
    }
    if !filter.like_title.is_empty() {
        qb.push(format_args!(" AND {}.title LIKE ", prefix))
            .push_bind(format!("%{}%", filter.like_title));
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ScheduleScope {
    College(u64),
    Campus(u64),
    Group(u64),
}

impl ScheduleScope {
    /// INNER joins appended after the LEFT JOIN, mirroring the Go repository.
    /// `driver` is the driving-table alias ("le" or "re").
    fn join_sql(self, driver: &str) -> String {
        match self {
            ScheduleScope::College(_) => format!(" JOIN `student_groups` AS sg ON sg.id = {}.student_group_id JOIN `campuses` AS ca ON ca.id = sg.campus_id", driver),
            ScheduleScope::Campus(_) => format!(" JOIN `student_groups` AS sg ON sg.id = {}.student_group_id", driver),
            ScheduleScope::Group(_) => String::new(),
        }
    }

    fn scope_condition(&self, driver: &str) -> String {
        match self {
            ScheduleScope::College(_) => " AND ca.college_id = ".to_string(),
            ScheduleScope::Campus(_) => " AND sg.campus_id = ".to_string(),
            ScheduleScope::Group(_) => format!(" AND {}.student_group_id = ", driver),
        }
    }

    fn scope_value(&self) -> u64 {
        match *self {
            ScheduleScope::College(v) | ScheduleScope::Campus(v) | ScheduleScope::Group(v) => v,
        }
    }
}

async fn fetch_schedule_rows(
    pool: &MySqlPool,
    scope: ScheduleScope,
    filter: &crate::filters::ScheduleFilter,
) -> RepoResult<Vec<ScheduleRawRow>> {
    let value = scope.scope_value();

    // 1) lessons-driven query
    let join_sql = scope.join_sql("le");
    let condition = scope.scope_condition("le");
    let mut le = sqlx::QueryBuilder::new(
        format!(
            "SELECT {} FROM `lessons` AS le LEFT JOIN `replaces` AS re ON le.student_group_id = re.student_group_id AND le.date = re.date AND le.lesson_order = re.lesson_order{} WHERE 1=1",
            SCHEDULE_SELECT, join_sql
        ),
    );
    bind_date_filter(&mut le, "le", filter.from, filter.to);
    bind_likes(&mut le, "le", filter);
    le.push(&condition).push_bind(value);
    let lesson_rows = fetch_rows(pool, &mut le).await?;

    // 2) replaces-driven query — joins reference `re`
    let join_sql = scope.join_sql("re");
    let condition = scope.scope_condition("re");
    let mut re = sqlx::QueryBuilder::new(
        format!(
            "SELECT {} FROM `replaces` AS re LEFT JOIN `lessons` AS le ON le.student_group_id = re.student_group_id AND le.date = re.date AND le.lesson_order = re.lesson_order{} WHERE 1=1",
            SCHEDULE_SELECT, join_sql
        ),
    );
    bind_date_filter(&mut re, "re", filter.from, filter.to);
    bind_likes(&mut re, "re", filter);
    re.push(&condition).push_bind(value);
    let replace_rows = fetch_rows(pool, &mut re).await?;

    // Go appends: replaceRows ++ lessonRows
    let mut rows = replace_rows;
    rows.extend(lesson_rows);
    Ok(rows)
}

async fn fetch_rows(
    pool: &MySqlPool,
    qb: &mut sqlx::QueryBuilder<'_, sqlx::MySql>,
) -> RepoResult<Vec<ScheduleRawRow>> {
    let rows = qb.build().fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(|r| ScheduleRawRow {
            lesson_id: r.get("lesson_id"),
            lesson_title: r.get("lesson_title"),
            lesson_cabinet: r.get("lesson_cabinet"),
            lesson_teacher: r.get("lesson_teacher"),
            lesson_date: r.get("lesson_date"),
            lesson_order: r.get("lesson_lesson_order"),
            lesson_student_group_id: r.get("lesson_student_group_id"),
            replace_id: r.get("replace_id"),
            replace_title: r.get("replace_title"),
            replace_cabinet: r.get("replace_cabinet"),
            replace_teacher: r.get("replace_teacher"),
            replace_date: r.get("replace_date"),
            replace_student_group_id: r.get("replace_student_group_id"),
        })
        .collect())
}

/// Split raw rows into (lessons, replaces) exactly like the Go
/// `ToLessonsAndReplaces`: one pass over replaceRows-then-lessonRows; every
/// row contributes a lesson when lesson_id is set and a replace when
/// replace_id is set. Replace orders are always 0 (scanning quirk upstream).
pub async fn schedule_get(
    pool: &MySqlPool,
    scope: ScheduleScope,
    filter: &crate::filters::ScheduleFilter,
) -> RepoResult<(Vec<Lesson>, Vec<Replace>)> {
    let rows = fetch_schedule_rows(pool, scope, filter).await?;
    let mut lessons = Vec::new();
    let mut replaces = Vec::new();
    for r in rows {
        if let Some(id) = r.lesson_id {
            lessons.push(Lesson {
                id,
                title: r.lesson_title.clone().unwrap_or_default(),
                cabinet: r.lesson_cabinet.clone().unwrap_or_default(),
                teacher: r.lesson_teacher.clone().unwrap_or_default(),
                date: r.lesson_date.unwrap_or_default(),
                order: r.lesson_order.unwrap_or(0) as u64,
                student_group_id: r.lesson_student_group_id.unwrap_or(0),
            });
        }
        if let Some(id) = r.replace_id {
            replaces.push(Replace {
                id,
                title: r.replace_title.clone(),
                cabinet: r.replace_cabinet.clone(),
                teacher: r.replace_teacher.clone(),
                date: r.replace_date.unwrap_or_default(),
                order: 0,
                student_group_id: r.replace_student_group_id.unwrap_or(0),
            });
        }
    }
    Ok((lessons, replaces))
}
