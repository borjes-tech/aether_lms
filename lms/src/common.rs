//! Helpers shared by the parts of the plugin.

pub use aether_sdk::records::{text, Record};

use aether_sdk::{prelude::*, transport};

pub const AUTHOR: &str = "lms.lms_author";
pub const INSTRUCTOR: &str = "lms.lms_instructor";
pub const MODERATOR: &str = "lms.lms_moderator";
pub const ADMIN: &str = "lms.lms_admin";

/// The part of an id after the colon (`lms_course:abc` is `abc`). A bare key stays as it is.
pub fn key(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, key)| key)
}

pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && key(a) == key(b)
}

pub fn me() -> Result<String> {
    let ctx = context::current()?;
    if !ctx.is_member() {
        return Err(Error::msg("sign in to use learning"));
    }
    ctx.actor.id.ok_or_else(|| Error::msg("sign in to use learning"))
}

pub fn now() -> Result<String> {
    let ctx = context::current()?;
    if ctx.now.is_empty() {
        return Err(Error::msg("the kernel did not say what time it is"));
    }
    Ok(ctx.now)
}

pub fn has_role(role: &str) -> Result<bool> {
    Ok(context::current()?.has_role(role))
}

/// A moderator or an administrator: sees every course and decides what is published.
pub fn is_staff() -> Result<bool> {
    let ctx = context::current()?;
    Ok(ctx.has_role(MODERATOR) || ctx.has_role(ADMIN))
}

pub fn require_admin() -> Result<()> {
    context::current()?.require_role(ADMIN)
}

pub fn require_staff() -> Result<()> {
    if is_staff()? {
        Ok(())
    } else {
        Err(Error::msg("you need the role `lms_moderator` to do this"))
    }
}

/// Anyone who writes, teaches or moderates: may read the files of any lesson.
pub fn is_course_staff() -> Result<bool> {
    let ctx = context::current()?;
    Ok(ctx.has_role(AUTHOR) || ctx.has_role(INSTRUCTOR) || ctx.has_role(MODERATOR) || ctx.has_role(ADMIN))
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

pub fn id_text(record: &Record) -> &str {
    s(record, "id")
}

/// The record's key, the part used in addresses and in references between models.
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

/// A web address, or nothing. Only `http` and `https` are taken.
pub fn web_address(label: &str, value: &str) -> Result<String> {
    let v = optional(label, value, 500)?;
    if !v.is_empty() && !(v.starts_with("https://") || v.starts_with("http://")) {
        return Err(Error::msg(format!("{label} must start with https:// or http://")));
    }
    Ok(v)
}

/// Lower-case letters, digits and single dashes: `Intro to Rust!` is `intro-to-rust`.
pub fn slugify(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out.chars().take(80).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
}

/// Everyone who can sign in to this organization.
pub fn org_people() -> Result<Vec<Person>> {
    let reply = transport::call("org::members", &json!({}))?;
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

#[derive(Deserialize)]
pub struct IdOnly {
    pub id: String,
}

/// The organization's settings, or the defaults when nobody has saved any.
pub fn settings() -> Result<Record> {
    Ok(db::find::<Record>("lms_setting").filter("key", "main").first()?.unwrap_or_else(|| {
        json!({ "key": "main", "guest_catalog": true, "reviews_need_enrollment": true, "authors_publish": false, "default_certificate": "completion" })
    }))
}

/// A file field's value `{ key, name, mime, size }`, checked to be one.
pub fn file_value(label: &str, value: &Value) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    match value.get("key").and_then(Value::as_str) {
        Some(k) if k.starts_with("media/") => Ok(value.clone()),
        _ => Err(Error::msg(format!("{label} is not an uploaded file"))),
    }
}

/// Moves `id` one step in `rows` (already in order) and returns the (id, new position) pairs that changed.
pub fn shifted(rows: &[(String, i64)], id: &str, by: i64) -> Vec<(String, i64)> {
    let Some(at) = rows.iter().position(|(r, _)| same(r, id)) else { return Vec::new() };
    let to = at as i64 + by;
    if to < 0 || to >= rows.len() as i64 {
        return Vec::new();
    }
    let mut order: Vec<&String> = rows.iter().map(|(r, _)| r).collect();
    let moved = order.remove(at);
    order.insert(to as usize, moved);
    order
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let was = rows.iter().find(|(x, _)| x == r).map(|(_, p)| *p).unwrap_or(-1);
            (was != i as i64).then(|| (r.clone(), i as i64))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_plain() {
        assert_eq!(slugify("  Intro to Rust! "), "intro-to-rust");
        assert_eq!(slugify("Ünï -- code"), "n-code");
        assert_eq!(slugify("!!!"), "");
    }

    #[test]
    fn names_are_cleaned_and_limited() {
        assert_eq!(clean("a name", "  Plan  ", 10).unwrap(), "Plan");
        assert!(clean("a name", " ", 10).is_err());
        assert!(clean("a name", "toolongname", 5).is_err());
    }

    #[test]
    fn only_web_addresses_are_taken() {
        assert!(web_address("video", "https://x.test/v").is_ok());
        assert!(web_address("video", "").unwrap().is_empty());
        assert!(web_address("video", "javascript:alert(1)").is_err());
    }

    #[test]
    fn keys_compare_without_the_model() {
        assert!(same("lms_course:abc", "abc"));
        assert!(!same("", ""));
        assert!(!same("a", "b"));
    }

    #[test]
    fn moving_one_step_renumbers_only_what_changed() {
        let rows = vec![("a".to_string(), 0), ("b".to_string(), 1), ("c".to_string(), 2)];
        assert_eq!(shifted(&rows, "b", -1), vec![("b".to_string(), 0), ("a".to_string(), 1)]);
        assert!(shifted(&rows, "a", -1).is_empty());
        assert!(shifted(&rows, "c", 1).is_empty());
        assert!(shifted(&rows, "zzz", 1).is_empty());
    }
}
