//! Courses: who may see and change them, their life from draft to archived, and the lists learners and authors read.

use std::collections::HashMap;

use aether_sdk::prelude::*;
use aether_sdk::records::is_off;

use crate::common::*;

/// The course with this key or address (`slug`). Says "there is no such course" for both a missing one and one the caller
/// may not know about, so a draft cannot be found by guessing.
pub fn course_for(id: &str) -> Result<Record> {
    if let Some(course) = db::get::<Record>("lms_course", key(id))? {
        return Ok(course);
    }
    db::find::<Record>("lms_course")
        .filter("slug", id)
        .first()?
        .ok_or_else(|| Error::msg("there is no such course"))
}

pub fn teacher_row(course: &str, user: &str) -> Result<Option<Record>> {
    db::find::<Record>("lms_teacher").filter("course", key(course)).filter("user", user).first()
}

/// The person's enrolment row, also when they have left (their work is kept so that coming back picks it up).
pub fn enrollment_row(course: &str, user: &str) -> Result<Option<Record>> {
    db::find::<Record>("lms_enrollment").filter("course", key(course)).filter("user", user).first()
}

/// The person's enrolment while they are in the course.
pub fn enrollment_of(course: &str, user: &str) -> Result<Option<Record>> {
    Ok(enrollment_row(course, user)?.filter(|e| text(e, "left_at").is_none()))
}

/// The author, a teacher named on the course, or staff.
pub fn teaches(course: &Record, me: &str) -> Result<bool> {
    if is_staff()? || same(s(course, "author"), me) {
        return Ok(true);
    }
    Ok(teacher_row(rid(course), me)?.is_some())
}

/// A published course is known to every member; a course in any other state only to the people who work on it, and to
/// people already enrolled (an archived course stays open to them).
pub fn visible_course(id: &str) -> Result<(Record, String)> {
    let me = me()?;
    let course = course_for(id)?;
    if s(&course, "status") == "published" || teaches(&course, &me)? || enrollment_of(rid(&course), &me)?.is_some() {
        return Ok((course, me));
    }
    Err(Error::msg("there is no such course"))
}

/// A course the caller may change: its author while it is a draft or published (not while under review or archived),
/// and staff always. Teachers who are not the author cannot.
pub fn editable_course(id: &str) -> Result<(Record, String)> {
    let me = me()?;
    let course = course_for(id)?;
    if is_staff()? {
        return Ok((course, me));
    }
    if same(s(&course, "author"), &me) && has_role(AUTHOR)? {
        return match s(&course, "status") {
            "draft" | "published" => Ok((course, me)),
            "review" => Err(Error::msg("the course is under review; wait for the moderator")),
            _ => Err(Error::msg("the course is archived")),
        };
    }
    if teaches(&course, &me)? {
        return Err(Error::msg("only the author of the course can change it"));
    }
    Err(Error::msg("there is no such course"))
}

pub fn categories() -> Result<HashMap<String, String>> {
    let rows: Vec<Record> = db::find("lms_category").limit(500).all()?;
    Ok(rows.iter().map(|c| (rid(c).to_string(), s(c, "name").to_string())).collect())
}

pub fn rating_of(course: &Record) -> Value {
    let count = int(course, "rating_count");
    if count == 0 {
        return Value::Null;
    }
    json!(((int(course, "rating_sum") as f64 / count as f64) * 10.0).round() / 10.0)
}

/// What a list or a page shows about a course, with the caller's own place in it.
pub fn card(course: &Record, names: &HashMap<String, String>, people: &[Person], enrollment: Option<&Record>) -> Value {
    json!({
        "id": rid(course), "slug": s(course, "slug"), "title": s(course, "title"), "summary": s(course, "summary"),
        "image": course.get("image").cloned().unwrap_or(Value::Null), "category": names.get(s(course, "category")).cloned().unwrap_or_default(),
        "tags": s(course, "tags"), "status": s(course, "status"), "author": name_of(people, s(course, "author")),
        "featured": flag(course, "featured"), "lessons": int(course, "lessons"), "enrollments": int(course, "enrollments"),
        "rating": rating_of(course), "reviews": int(course, "rating_count"),
        "enrolled": enrollment.is_some(), "progress": enrollment.map(|e| int(e, "progress")),
        "completed": enrollment.is_some_and(|e| text(e, "completed_at").is_some()),
    })
}

/// Keeps the figures a course shows (lessons, enrollments, rating) true by counting, never by adding one.
pub fn refresh_counts(course: &str) -> Result<()> {
    let lessons = db::find::<Record>("lms_lesson").filter("course", key(course)).filter("hidden", false).count()?;
    let enrollments = db::count("lms_enrollment", db::Filter::eq("course", key(course)).and(db::Filter::is_empty("left_at")))?;
    let reviews: Vec<Record> = db::find("lms_review").filter("course", key(course)).limit(20000).all()?;
    let sum: i64 = reviews.iter().map(|r| int(r, "rating")).sum();
    db::update::<Record>(
        "lms_course",
        key(course),
        &json!({ "lessons": lessons, "enrollments": enrollments, "rating_sum": sum, "rating_count": reviews.len() }),
    )?;
    Ok(())
}

fn unique_slug(title: &str) -> Result<String> {
    let base = match slugify(title) {
        s if s.is_empty() => "course".to_string(),
        s => s,
    };
    let mut slug = base.clone();
    for n in 2..200 {
        if db::find::<Record>("lms_course").filter("slug", slug.as_str()).first()?.is_none() {
            return Ok(slug);
        }
        slug = format!("{base}-{n}");
    }
    Err(Error::msg("could not find a free address for the course"))
}

fn touch(changes: &mut Value) -> Result<()> {
    changes["edited_at"] = json!(now()?);
    Ok(())
}

// ---- reading

#[derive(Deserialize, Default)]
pub struct Search {
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    featured: Option<bool>,
}

/// Published courses, featured first.
pub fn list_courses(input: Search) -> Result<Vec<Value>> {
    let me = me()?;
    let names = categories()?;
    let people = org_people()?;
    let mut rows: Vec<Record> = db::find("lms_course").filter("status", "published").limit(1000).all()?;
    if let Some(category) = input.category.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        rows.retain(|c| same(s(c, "category"), category));
    }
    if input.featured == Some(true) {
        rows.retain(|c| flag(c, "featured"));
    }
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|c| ["title", "summary", "tags"].iter().any(|f| s(c, f).to_lowercase().contains(&q)));
    }
    rows.sort_by(|a, b| (!flag(a, "featured"), s(a, "title").to_lowercase()).cmp(&(!flag(b, "featured"), s(b, "title").to_lowercase())));
    let mine: HashMap<String, Record> = db::find::<Record>("lms_enrollment")
        .filter("user", me.as_str())
        .limit(5000)
        .all()?
        .into_iter()
        .map(|e| (key(s(&e, "course")).to_string(), e))
        .collect();
    Ok(rows.iter().map(|c| card(c, &names, &people, mine.get(rid(c)))).collect())
}

pub fn course_header(input: IdOnly) -> Result<Value> {
    let (course, me) = visible_course(&input.id)?;
    let people = org_people()?;
    let enrolled = enrollment_of(rid(&course), &me)?;
    let mut line = format!("{} · by {}", s(&course, "status"), name_of(&people, s(&course, "author")));
    if let Some(e) = &enrolled {
        line.push_str(&format!(" · you are {}% through", int(e, "progress")));
    }
    Ok(json!({ "title": s(&course, "title"), "subtitle": line }))
}

/// The course as a form shows it to a learner (nothing to edit).
pub fn course_info(input: IdOnly) -> Result<Value> {
    let (course, me) = visible_course(&input.id)?;
    let names = categories()?;
    let people = org_people()?;
    let enrolled = enrollment_of(rid(&course), &me)?;
    let mut info = card(&course, &names, &people, enrolled.as_ref());
    info["description"] = json!(s(&course, "description"));
    info["teaches"] = json!(teaches(&course, &me)?);
    info["next_line"] = json!(match enrolled.as_ref().filter(|e| text(e, "completed_at").is_none()) {
        Some(_) => crate::learning::next_lesson(rid(&course), &me)?.map(|(id, title)| format!("[Carry on with “{title}”](/learning/l/{id})")).unwrap_or_default(),
        None => String::new(),
    });
    info["rating_line"] = json!(match rating_of(&course).as_f64() {
        Some(r) => format!("{r} of 5 from {} review(s)", int(&course, "rating_count")),
        None => "not rated yet".to_string(),
    });
    Ok(info)
}

#[derive(Deserialize)]
pub struct Mine {
    #[serde(default)]
    q: Option<String>,
}

/// Courses the caller wrote or teaches; staff see every course.
pub fn my_authored(input: Mine) -> Result<Vec<Value>> {
    let me = me()?;
    let people = org_people()?;
    let mut rows: Vec<Record> = if is_staff()? {
        db::find("lms_course").limit(2000).all()?
    } else {
        let mut own: Vec<Record> = db::find("lms_course").filter("author", me.as_str()).limit(1000).all()?;
        let teaching: Vec<Record> = db::find("lms_teacher").filter("user", me.as_str()).limit(1000).all()?;
        for t in &teaching {
            if own.iter().any(|c| same(rid(c), s(t, "course"))) {
                continue;
            }
            if let Some(course) = db::get::<Record>("lms_course", key(s(t, "course")))? {
                own.push(course);
            }
        }
        own
    };
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|c| s(c, "title").to_lowercase().contains(&q));
    }
    rows.sort_by_key(|c| std::cmp::Reverse(s(c, "edited_at").to_string()));
    Ok(rows
        .iter()
        .map(|c| {
            json!({ "id": rid(c), "title": s(c, "title"), "status": s(c, "status"), "author": name_of(&people, s(c, "author")),
                    "lessons": int(c, "lessons"), "enrollments": int(c, "enrollments"), "edited": s(c, "edited_at").chars().take(10).collect::<String>() })
        })
        .collect())
}

/// The course for its edit form.
pub fn course_form(input: IdOnly) -> Result<Value> {
    let me = me()?;
    let course = course_for(&input.id)?;
    if !teaches(&course, &me)? {
        return Err(Error::msg("there is no such course"));
    }
    Ok(json!({
        "id": rid(&course), "title": s(&course, "title"), "slug": s(&course, "slug"), "summary": s(&course, "summary"),
        "description": s(&course, "description"), "image": course.get("image").cloned().unwrap_or(Value::Null),
        "intro_video": s(&course, "intro_video"), "category": s(&course, "category"), "tags": s(&course, "tags"),
        "status": s(&course, "status"), "featured": flag(&course, "featured"), "self_paced": !is_off(&course, "self_paced"),
        "enforce_order": flag(&course, "enforce_order"), "prevent_skipping": flag(&course, "prevent_skipping"), "certificate": s(&course, "certificate"), "review_note": s(&course, "review_note"),
    }))
}

pub fn author_header(input: IdOnly) -> Result<Value> {
    let me = me()?;
    let course = course_for(&input.id)?;
    if !teaches(&course, &me)? {
        return Err(Error::msg("there is no such course"));
    }
    let mut line = format!("{} · {} lesson(s) · {} learner(s)", s(&course, "status"), int(&course, "lessons"), int(&course, "enrollments"));
    if s(&course, "status") == "draft" && text(&course, "review_note").is_some() {
        line.push_str(&format!(" · sent back: {}", s(&course, "review_note")));
    }
    Ok(json!({ "title": s(&course, "title"), "subtitle": line }))
}

// ---- writing

#[derive(Deserialize)]
pub struct NewCourse {
    title: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    category: Option<String>,
}

pub fn create_course(input: NewCourse) -> Result<Value> {
    let me = me()?;
    if !has_role(AUTHOR)? && !is_staff()? {
        return Err(Error::msg("you need the role `lms_author` to write a course"));
    }
    let title = clean("the title", &input.title, 200)?;
    let mut data = json!({
        "title": title, "slug": unique_slug(&title)?, "author": me, "status": "draft", "self_paced": true,
        "enforce_order": false, "certificate": s(&settings()?, "default_certificate"), "edited_at": now()?,
    });
    if data["certificate"] == json!("") {
        data["certificate"] = json!("completion");
    }
    if let Some(summary) = input.summary {
        data["summary"] = json!(optional("the summary", &summary, 300)?);
    }
    if let Some(category) = input.category.filter(|c| !c.trim().is_empty()) {
        db::get::<Record>("lms_category", key(&category))?.ok_or_else(|| Error::msg("there is no such category"))?;
        data["category"] = json!(key(&category));
    }
    let course = db::create::<Record>("lms_course", &data)?;
    // The author teaches their own course.
    db::create::<Record>("lms_teacher", &json!({ "course": rid(&course), "user": me }))?;
    Ok(json!({ "id": rid(&course) }))
}

#[derive(Deserialize)]
pub struct UpdateCourse {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    image: Option<Value>,
    #[serde(default)]
    intro_video: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    tags: Option<String>,
    #[serde(default)]
    featured: Option<bool>,
    #[serde(default)]
    self_paced: Option<bool>,
    #[serde(default)]
    enforce_order: Option<bool>,
    #[serde(default)]
    prevent_skipping: Option<bool>,
    #[serde(default)]
    certificate: Option<String>,
}

pub fn update_course(input: UpdateCourse) -> Result<Value> {
    let (course, _) = editable_course(&input.id)?;
    let mut changes = json!({});
    if let Some(title) = input.title {
        changes["title"] = json!(clean("the title", &title, 200)?);
    }
    if let Some(v) = input.summary {
        changes["summary"] = json!(optional("the summary", &v, 300)?);
    }
    if let Some(v) = input.description {
        if v.chars().count() > 100_000 {
            return Err(Error::msg("the description is at most 100,000 characters"));
        }
        changes["description"] = json!(v);
    }
    if let Some(v) = input.image {
        changes["image"] = if v.is_null() || v == json!("") { Value::Null } else { v };
    }
    if let Some(v) = input.intro_video {
        changes["intro_video"] = json!(web_address("the introduction video", &v)?);
    }
    if let Some(category) = input.category {
        changes["category"] = if category.trim().is_empty() {
            Value::Null
        } else {
            db::get::<Record>("lms_category", key(&category))?.ok_or_else(|| Error::msg("there is no such category"))?;
            json!(key(&category))
        };
    }
    if let Some(v) = input.tags {
        changes["tags"] = json!(optional("the tags", &v, 300)?);
    }
    if let Some(v) = input.featured {
        if is_staff()? {
            changes["featured"] = json!(v);
        } else if v != flag(&course, "featured") {
            return Err(Error::msg("only a moderator can feature a course"));
        }
    }
    if let Some(v) = input.self_paced {
        changes["self_paced"] = json!(v);
    }
    if let Some(v) = input.enforce_order {
        changes["enforce_order"] = json!(v);
    }
    if let Some(v) = input.prevent_skipping {
        changes["prevent_skipping"] = json!(v);
    }
    if let Some(v) = input.certificate {
        if !["off", "completion", "evaluation"].contains(&v.as_str()) {
            return Err(Error::msg("the certificate is off, completion or evaluation"));
        }
        changes["certificate"] = json!(v);
    }
    touch(&mut changes)?;
    db::update::<Record>("lms_course", rid(&course), &changes)?.ok_or_else(|| Error::msg("the course is gone"))?;
    // Lesson order can change what counts toward progress; nothing here does, so no recompute is needed.
    Ok(json!({ "id": rid(&course) }))
}

pub fn delete_course(input: IdOnly) -> Result<Value> {
    let (course, _) = editable_course(&input.id)?;
    if s(&course, "status") != "draft" {
        return Err(Error::msg("only a draft can be deleted; archive a course that has been published"));
    }
    if db::find::<Record>("lms_enrollment").filter("course", rid(&course)).count()? > 0 {
        return Err(Error::msg("people have been enrolled in this course; archive it instead"));
    }
    for model in ["lms_lesson", "lms_chapter", "lms_teacher", "lms_review"] {
        let rows: Vec<Record> = db::find(model).filter("course", rid(&course)).limit(5000).all()?;
        for row in rows {
            db::delete::<Record>(model, rid(&row))?;
        }
    }
    db::delete::<Record>("lms_course", rid(&course))?;
    Ok(json!({ "deleted": true }))
}

fn set_status(course: &Record, to: &str, extra: Value) -> Result<Value> {
    let mut changes = extra;
    changes["status"] = json!(to);
    touch(&mut changes)?;
    db::update::<Record>("lms_course", rid(course), &changes)?.ok_or_else(|| Error::msg("the course is gone"))?;
    Ok(json!({ "id": rid(course), "status": to }))
}

fn announce_published(course: &Record) -> Result<()> {
    events::emit("course_published", &json!({ "course": rid(course), "title": s(course, "title") }))
}

fn publish(course: &Record) -> Result<Value> {
    let published_at = if text(course, "published_at").is_some() { json!(s(course, "published_at")) } else { json!(now()?) };
    let out = set_status(course, "published", json!({ "published_at": published_at, "review_note": "" }))?;
    announce_published(course)?;
    Ok(out)
}

pub fn submit_for_review(input: IdOnly) -> Result<Value> {
    let (course, _) = editable_course(&input.id)?;
    if s(&course, "status") != "draft" {
        return Err(Error::msg("only a draft can be sent for review"));
    }
    if int(&course, "lessons") == 0 {
        return Err(Error::msg("add at least one lesson first"));
    }
    if flag(&settings()?, "authors_publish") {
        return publish(&course);
    }
    set_status(&course, "review", json!({ "review_note": "" }))
}

pub fn review_queue(_: Empty) -> Result<Vec<Value>> {
    require_staff()?;
    let people = org_people()?;
    let rows: Vec<Record> = db::find("lms_course").filter("status", "review").limit(500).all()?;
    Ok(rows
        .iter()
        .map(|c| {
            json!({ "id": rid(c), "title": s(c, "title"), "author": name_of(&people, s(c, "author")), "lessons": int(c, "lessons"),
                    "sent": s(c, "edited_at").chars().take(10).collect::<String>() })
        })
        .collect())
}

pub fn publish_course(input: IdOnly) -> Result<Value> {
    require_staff()?;
    let course = course_for(&input.id)?;
    if s(&course, "status") == "published" {
        return Ok(json!({ "id": rid(&course), "status": "published" }));
    }
    if int(&course, "lessons") == 0 {
        return Err(Error::msg("a course with no lessons cannot be published"));
    }
    publish(&course)
}

#[derive(Deserialize)]
pub struct SendBack {
    id: String,
    reason: String,
}

pub fn send_back(input: SendBack) -> Result<Value> {
    require_staff()?;
    let course = course_for(&input.id)?;
    if s(&course, "status") != "review" {
        return Err(Error::msg("only a course under review can be sent back"));
    }
    let reason = clean("the reason", &input.reason, 1000)?;
    set_status(&course, "draft", json!({ "review_note": reason }))
}

pub fn archive_course(input: IdOnly) -> Result<Value> {
    require_staff()?;
    let course = course_for(&input.id)?;
    if s(&course, "status") == "archived" {
        return Ok(json!({ "id": rid(&course), "status": "archived" }));
    }
    set_status(&course, "archived", json!({}))
}

/// An archived course goes back to being published.
pub fn restore_course(input: IdOnly) -> Result<Value> {
    require_staff()?;
    let course = course_for(&input.id)?;
    if s(&course, "status") != "archived" {
        return Err(Error::msg("only an archived course can be restored"));
    }
    set_status(&course, "published", json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_is_the_average_to_one_decimal() {
        let course = json!({ "rating_sum": 13, "rating_count": 3 });
        assert_eq!(rating_of(&course), json!(4.3));
        assert_eq!(rating_of(&json!({})), Value::Null);
    }
}
