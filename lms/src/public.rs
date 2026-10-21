//! What a visitor with no account may see: the catalog of published courses, a course's outline, and its preview lessons.
//! Everything here is switched off by the setting `guest_catalog`, shows no names of people, and never returns notes,
//! uploaded files or anything of a draft.

use aether_sdk::prelude::*;
use aether_sdk::records::is_off;

use crate::common::*;
use crate::content::{chapters_of, ordered_lessons};
use crate::courses::categories;

fn open_to_visitors() -> Result<()> {
    if is_off(&settings()?, "guest_catalog") {
        return Err(Error::msg("sign in to see the courses"));
    }
    Ok(())
}

/// A published course by key or address; anything else is "no such course".
fn published(id: &str) -> Result<Record> {
    let course = crate::courses::course_for(id)?;
    if s(&course, "status") != "published" {
        return Err(Error::msg("there is no such course"));
    }
    Ok(course)
}

#[derive(Deserialize, Default)]
pub struct Search {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    category: Option<String>,
}

pub fn public_courses(input: Search) -> Result<Vec<Value>> {
    open_to_visitors()?;
    let names = categories()?;
    let mut rows: Vec<Record> = db::find("lms_course").filter("status", "published").limit(1000).all()?;
    if let Some(category) = input.category.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        rows.retain(|c| same(s(c, "category"), category));
    }
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|c| ["title", "summary", "tags"].iter().any(|f| s(c, f).to_lowercase().contains(&q)));
    }
    rows.sort_by(|a, b| (!flag(a, "featured"), s(a, "title").to_lowercase()).cmp(&(!flag(b, "featured"), s(b, "title").to_lowercase())));
    Ok(rows
        .iter()
        .map(|c| {
            json!({ "id": rid(c), "slug": s(c, "slug"), "title": s(c, "title"), "summary": s(c, "summary"),
                    "category": names.get(s(c, "category")).cloned().unwrap_or_default(), "lessons": int(c, "lessons"),
                    "rating": crate::courses::rating_of(c), "featured": flag(c, "featured") })
        })
        .collect())
}

pub fn public_categories(_: Empty) -> Result<Vec<Value>> {
    open_to_visitors()?;
    let mut rows: Vec<Record> = db::find("lms_category").limit(200).all()?;
    rows.sort_by_key(|c| (int(c, "position"), s(c, "name").to_lowercase()));
    Ok(rows.iter().map(|c| json!({ "id": rid(c), "name": s(c, "name") })).collect())
}

pub fn public_course(input: IdOnly) -> Result<Value> {
    open_to_visitors()?;
    let course = published(&input.id)?;
    let names = categories()?;
    Ok(json!({
        "id": rid(&course), "title": s(&course, "title"), "summary": s(&course, "summary"), "description": s(&course, "description"),
        "category": names.get(s(&course, "category")).cloned().unwrap_or_default(), "tags": s(&course, "tags"),
        "lessons": int(&course, "lessons"), "intro_video": s(&course, "intro_video"),
        "rating_line": match crate::courses::rating_of(&course).as_f64() {
            Some(r) => format!("{r} of 5 from {} review(s)", int(&course, "rating_count")),
            None => "not rated yet".to_string(),
        },
        "sign_in": format!("[Sign in to enrol](/learning/c/{})", rid(&course)),
    }))
}

pub fn public_header(input: IdOnly) -> Result<Value> {
    open_to_visitors()?;
    let course = published(&input.id)?;
    Ok(json!({ "title": s(&course, "title"), "subtitle": s(&course, "summary") }))
}

/// The lessons of a course: the titles of all, and which ones a visitor may read.
pub fn public_outline(input: IdOnly) -> Result<Vec<Value>> {
    open_to_visitors()?;
    let course = published(&input.id)?;
    let chapters = chapters_of(rid(&course))?;
    Ok(ordered_lessons(rid(&course), false)?
        .iter()
        .map(|l| {
            let chapter = chapters.iter().find(|c| same(s(l, "chapter"), rid(c))).map(|c| s(c, "title")).unwrap_or_default();
            json!({ "id": rid(l), "chapter": chapter, "title": s(l, "title"), "kind": s(l, "kind"), "minutes": int(l, "minutes"),
                    "state": if flag(l, "preview") { "Preview" } else { "Sign in" } })
        })
        .collect())
}

/// A preview lesson. Uploaded videos and files are for people who are signed in, so only the text and a video's web address show.
pub fn public_lesson(input: IdOnly) -> Result<Value> {
    open_to_visitors()?;
    let lesson = db::get::<Record>("lms_lesson", key(&input.id))?.ok_or_else(|| Error::msg("there is no such lesson"))?;
    let course = published(s(&lesson, "course"))?;
    if !flag(&lesson, "preview") || flag(&lesson, "hidden") {
        return Err(Error::msg("there is no such lesson"));
    }
    Ok(json!({
        "title": s(&lesson, "title"), "subtitle": s(&course, "title"), "body": s(&lesson, "body"), "video_link": s(&lesson, "video_link"),
        "navigation": format!("[Back to the course](/learn/c/{})  ·  [Sign in to enrol](/learning/c/{})", rid(&course), rid(&course)),
    }))
}
