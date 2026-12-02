//! Helpers shared by the parts of the plugin.

pub use aether_sdk::records::{text, Record};

use aether_sdk::prelude::*;
use chrono::{Duration, NaiveDateTime};

/// The part of an id after the colon (`lms_quiz:abc` is `abc`).
pub fn key(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, key)| key)
}

pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && key(a) == key(b)
}

pub fn me() -> Result<String> {
    let ctx = context::current()?;
    if !ctx.is_member() {
        return Err(Error::msg("sign in to use quizzes"));
    }
    ctx.actor.id.ok_or_else(|| Error::msg("sign in to use quizzes"))
}

/// True when the kernel itself is acting (a scheduled job), not a person.
pub fn is_system() -> Result<bool> {
    Ok(context::current()?.actor.kind == context::ActorKind::System)
}

pub fn now() -> Result<String> {
    let ctx = context::current()?;
    if ctx.now.is_empty() {
        return Err(Error::msg("the kernel did not say what time it is"));
    }
    Ok(ctx.now)
}

pub fn s<'a>(record: &'a Record, field: &str) -> &'a str {
    text(record, field).unwrap_or_default()
}

pub fn flag(record: &Record, field: &str) -> bool {
    record.get(field).and_then(Value::as_bool).unwrap_or(false)
}

pub fn int(record: &Record, field: &str) -> i64 {
    record.get(field).and_then(Value::as_i64).unwrap_or(0)
}

pub fn num(record: &Record, field: &str) -> f64 {
    record.get(field).and_then(Value::as_f64).unwrap_or(0.0)
}

pub fn id_text(record: &Record) -> &str {
    s(record, "id")
}

/// The record's key, used in addresses and in references between models.
pub fn rid(record: &Record) -> &str {
    key(id_text(record))
}

pub fn clean(label: &str, value: &str, max: usize) -> Result<String> {
    let v = value.trim();
    if v.is_empty() {
        return Err(Error::msg(format!("{label} is needed")));
    }
    if v.chars().count() > max {
        return Err(Error::msg(format!("{label} is at most {max} characters")));
    }
    Ok(v.to_string())
}

pub fn optional(label: &str, value: &str, max: usize) -> Result<String> {
    let v = value.trim();
    if v.chars().count() > max {
        return Err(Error::msg(format!("{label} is at most {max} characters")));
    }
    Ok(v.to_string())
}

#[derive(Deserialize)]
pub struct IdOnly {
    pub id: String,
}

#[derive(Deserialize)]
pub struct LessonOnly {
    pub lesson: String,
}

pub fn at(text: &str) -> Option<NaiveDateTime> {
    aether_sdk::dates::parse_datetime(text).ok()
}

pub fn plus_seconds(moment: &str, seconds: i64) -> Result<String> {
    let t = at(moment).ok_or_else(|| Error::msg("that is not a time"))?;
    Ok(aether_sdk::dates::format_datetime(t + Duration::seconds(seconds)))
}

/// Seconds from `from` to `to` (negative when `to` is earlier).
pub fn seconds_between(from: &str, to: &str) -> Option<i64> {
    Some((at(to)? - at(from)?).num_seconds())
}

/// A time given by a person: a date-time with an offset, or a bare `YYYY-MM-DDTHH:MM`, taken as UTC. Empty clears it.
pub fn moment(label: &str, value: &str) -> Result<Option<String>> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(None);
    }
    if at(v).is_some() {
        return Ok(Some(v.to_string()));
    }
    let padded = match v.len() {
        10 => format!("{v}T00:00:00Z"),
        16 => format!("{v}:00Z"),
        19 => format!("{v}Z"),
        _ => String::new(),
    };
    if at(&padded).is_some() {
        return Ok(Some(padded));
    }
    Err(Error::msg(format!("{label} is not a date and time like 2026-11-02T14:00")))
}

#[derive(Deserialize, Default, Clone)]
#[allow(dead_code)]
pub struct Context {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub teaches: bool,
    #[serde(default)]
    pub can_edit: bool,
    #[serde(default)]
    pub enrolled: bool,
    #[serde(default)]
    pub staff: bool,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub lesson: Option<LessonInfo>,
}

#[derive(Deserialize, Default, Clone)]
pub struct LessonInfo {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub course: String,
}

/// What the learning plugin says about this lesson for the caller. A lesson they may not open is "no such lesson".
pub fn lesson_ctx(lesson: &str) -> Result<Context> {
    aether_sdk::plugins::call("lms", "lesson_context", &json!({ "id": lesson }))
}

pub fn course_ctx(course: &str) -> Result<Context> {
    aether_sdk::plugins::call("lms", "course_context", &json!({ "id": key(course) }))
}

/// A lesson of kind `kind`, for someone who may change the course.
pub fn editable_lesson(lesson: &str, kind: &str) -> Result<Context> {
    let c = lesson_ctx(lesson)?;
    let info = c.lesson.clone().ok_or_else(|| Error::msg("there is no such lesson"))?;
    if info.kind != kind {
        return Err(Error::msg(format!("this lesson is not a {kind} lesson; change its kind in the outline first")));
    }
    if !c.can_edit {
        return Err(Error::msg("only the author of the course can change this"));
    }
    Ok(c)
}

/// A lesson the caller teaches (to see results and mark).
pub fn teaching_lesson(lesson: &str) -> Result<Context> {
    let c = lesson_ctx(lesson)?;
    if !c.teaches {
        return Err(Error::msg("there is no such lesson"));
    }
    Ok(c)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
}

pub fn org_people() -> Result<Vec<Person>> {
    let reply = aether_sdk::transport::call("org::members", &json!({}))?;
    Ok(reply
        .get("data")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let id = row.get("id")?.as_str()?.to_string();
                    let name = row.get("display_name").and_then(Value::as_str).unwrap_or(&id).to_string();
                    Some(Person { id, name })
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn name_of(people: &[Person], user: &str) -> String {
    people
        .iter()
        .find(|p| key(&p.id) == key(user))
        .map(|p| p.name.clone())
        .unwrap_or_else(|| key(user).chars().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect())
}

pub fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        flat
    } else {
        format!("{}…", flat.chars().take(max).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_in_three_shapes() {
        assert_eq!(moment("t", "2026-11-02T14:00").unwrap().as_deref(), Some("2026-11-02T14:00:00Z"));
        assert_eq!(moment("t", "2026-11-02").unwrap().as_deref(), Some("2026-11-02T00:00:00Z"));
        assert_eq!(moment("t", "2026-11-02T14:00:00+01:00").unwrap().as_deref(), Some("2026-11-02T14:00:00+01:00"));
        assert_eq!(moment("t", "  ").unwrap(), None);
        assert!(moment("t", "tomorrow").is_err());
    }

    #[test]
    fn time_arithmetic_is_in_seconds() {
        assert_eq!(plus_seconds("2026-11-02T14:00:00Z", 90).unwrap(), "2026-11-02T14:01:30Z");
        assert_eq!(seconds_between("2026-11-02T14:00:00Z", "2026-11-02T14:00:20Z"), Some(20));
        assert_eq!(seconds_between("2026-11-02T14:00:20Z", "2026-11-02T14:00:00Z"), Some(-20));
    }

    #[test]
    fn long_text_is_cut_for_lists() {
        assert_eq!(short("a  b\nc", 10), "a b c");
        assert_eq!(short("abcdefghij", 4), "abcd…");
    }
}

/// A user as the notifier names them: `users:<id>`.
pub fn actor(user: &str) -> String {
    format!("users:{}", key(user))
}
