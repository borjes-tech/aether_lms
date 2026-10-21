//! The organization's settings, the course categories, and the starter data.

use aether_sdk::prelude::*;

use crate::common::*;

pub fn get_settings(_: Empty) -> Result<Value> {
    me()?;
    let setting = settings()?;
    Ok(json!({
        "guest_catalog": !aether_sdk::records::is_off(&setting, "guest_catalog"),
        "reviews_need_enrollment": !aether_sdk::records::is_off(&setting, "reviews_need_enrollment"),
        "authors_publish": flag(&setting, "authors_publish"),
        "default_certificate": if s(&setting, "default_certificate").is_empty() { "completion" } else { s(&setting, "default_certificate") },
    }))
}

#[derive(Deserialize)]
pub struct SetSettings {
    #[serde(default)]
    guest_catalog: Option<bool>,
    #[serde(default)]
    reviews_need_enrollment: Option<bool>,
    #[serde(default)]
    authors_publish: Option<bool>,
    #[serde(default)]
    default_certificate: Option<String>,
}

pub fn set_settings(input: SetSettings) -> Result<Value> {
    require_admin()?;
    let mut changes = json!({});
    if let Some(v) = input.guest_catalog {
        changes["guest_catalog"] = json!(v);
    }
    if let Some(v) = input.reviews_need_enrollment {
        changes["reviews_need_enrollment"] = json!(v);
    }
    if let Some(v) = input.authors_publish {
        changes["authors_publish"] = json!(v);
    }
    if let Some(v) = input.default_certificate {
        if !["off", "completion", "evaluation"].contains(&v.as_str()) {
            return Err(Error::msg("the certificate is off, completion or evaluation"));
        }
        changes["default_certificate"] = json!(v);
    }
    match db::find::<Record>("lms_setting").filter("key", "main").first()? {
        Some(row) => {
            db::update::<Record>("lms_setting", rid(&row), &changes)?;
        }
        None => {
            changes["key"] = json!("main");
            db::create::<Record>("lms_setting", &changes)?;
        }
    }
    get_settings(Empty::default())
}

// ---- categories

#[derive(Deserialize, Default)]
pub struct Search {
    #[serde(default)]
    q: Option<String>,
}

pub fn list_categories(input: Search) -> Result<Vec<Value>> {
    me()?;
    let mut rows: Vec<Record> = db::find("lms_category").limit(500).all()?;
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|c| s(c, "name").to_lowercase().contains(&q));
    }
    rows.sort_by_key(|c| (int(c, "position"), s(c, "name").to_lowercase()));
    let mut out = Vec::new();
    for c in &rows {
        let courses = db::find::<Record>("lms_course").filter("category", rid(c)).count()?;
        out.push(json!({ "id": rid(c), "name": s(c, "name"), "position": int(c, "position"), "courses": courses }));
    }
    Ok(out)
}

#[derive(Deserialize)]
pub struct NewCategory {
    name: String,
    #[serde(default)]
    position: Option<i64>,
}

pub fn create_category(input: NewCategory) -> Result<Value> {
    require_staff()?;
    let name = clean("the name", &input.name, 120)?;
    let c = db::create::<Record>("lms_category", &json!({ "name": name, "position": input.position.unwrap_or(0) }))
        .map_err(|e| e.or("could not add the category (the name may be taken)"))?;
    Ok(json!({ "id": rid(&c) }))
}

#[derive(Deserialize)]
pub struct SetCategory {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    position: Option<i64>,
}

pub fn get_category(input: IdOnly) -> Result<Value> {
    me()?;
    let c = db::get::<Record>("lms_category", key(&input.id))?.ok_or_else(|| Error::msg("there is no such category"))?;
    Ok(json!({ "id": rid(&c), "name": s(&c, "name"), "position": int(&c, "position") }))
}

pub fn update_category(input: SetCategory) -> Result<Value> {
    require_staff()?;
    let c = db::get::<Record>("lms_category", key(&input.id))?.ok_or_else(|| Error::msg("there is no such category"))?;
    let mut changes = json!({});
    if let Some(name) = input.name {
        changes["name"] = json!(clean("the name", &name, 120)?);
    }
    if let Some(position) = input.position {
        changes["position"] = json!(position);
    }
    db::update::<Record>("lms_category", rid(&c), &changes).map_err(|e| e.or("could not change the category (the name may be taken)"))?;
    Ok(json!({ "id": rid(&c) }))
}

pub fn delete_category(input: IdOnly) -> Result<Value> {
    require_staff()?;
    let c = db::get::<Record>("lms_category", key(&input.id))?.ok_or_else(|| Error::msg("there is no such category"))?;
    if db::find::<Record>("lms_course").filter("category", rid(&c)).count()? > 0 {
        return Err(Error::msg("courses use this category; move them first"));
    }
    db::delete::<Record>("lms_category", rid(&c))?;
    Ok(json!({ "deleted": true }))
}

// ---- starter data

/// The organization's settings and a first category; runs on install and upgrade and changes nothing that exists.
pub fn seed_lms(_: Empty) -> Result<Value> {
    let mut made = 0;
    if db::find::<Record>("lms_setting").filter("key", "main").first()?.is_none() {
        db::create::<Record>("lms_setting", &json!({ "key": "main" }))?;
        made += 1;
    }
    if db::find::<Record>("lms_category").limit(1).all()?.is_empty() {
        db::create::<Record>("lms_category", &json!({ "name": "General", "position": 0 }))?;
        made += 1;
    }
    Ok(json!({ "created": made }))
}
