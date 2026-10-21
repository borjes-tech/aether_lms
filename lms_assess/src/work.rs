//! Assignments: a brief, one hand-in per learner, and a pass or fail from a teacher.

use aether_sdk::prelude::*;

use crate::common::*;

pub fn assignment_for(lesson: &str) -> Result<Option<Record>> {
    db::find::<Record>("lms_assignment").filter("lesson", key(lesson)).first()
}

#[derive(Deserialize)]
pub struct SaveAssignment {
    lesson: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    brief: Option<String>,
    #[serde(default)]
    accepts: Option<String>,
    #[serde(default)]
    graded: Option<bool>,
    #[serde(default)]
    opens_at: Option<String>,
    #[serde(default)]
    closes_at: Option<String>,
}

pub fn save_assignment(input: SaveAssignment) -> Result<Value> {
    let c = editable_lesson(&input.lesson, "assignment")?;
    let info = c.lesson.clone().unwrap_or_default();
    let mut changes = json!({});
    if let Some(v) = &input.title {
        changes["title"] = json!(clean("the title", v, 200)?);
    }
    if let Some(v) = &input.brief {
        changes["brief"] = json!(optional("the brief", v, 20000)?);
    }
    if let Some(v) = &input.accepts {
        if !["text", "file", "link"].contains(&v.as_str()) {
            return Err(Error::msg("an assignment takes text, a file or a link"));
        }
        changes["accepts"] = json!(v);
    }
    if let Some(v) = input.graded {
        changes["graded"] = json!(v);
    }
    if let Some(v) = &input.opens_at {
        changes["opens_at"] = moment("the opening time", v)?.map_or(Value::Null, |m| json!(m));
    }
    if let Some(v) = &input.closes_at {
        changes["closes_at"] = moment("the closing time", v)?.map_or(Value::Null, |m| json!(m));
    }
    if let (Some(a), Some(b)) = (changes["opens_at"].as_str().and_then(at), changes["closes_at"].as_str().and_then(at)) {
        if b <= a {
            return Err(Error::msg("the assignment must close after it opens"));
        }
    }
    let saved = match assignment_for(&info.id)? {
        Some(a) => db::update::<Record>("lms_assignment", rid(&a), &changes)?.ok_or_else(|| Error::msg("the assignment is gone"))?,
        None => {
            changes["course"] = json!(key(&info.course));
            changes["lesson"] = json!(key(&info.id));
            if changes.get("title").is_none() {
                changes["title"] = json!(info.title);
            }
            db::create::<Record>("lms_assignment", &changes)?
        }
    };
    Ok(json!({ "lesson": key(&info.id), "id": rid(&saved) }))
}

pub fn assignment_form(input: LessonOnly) -> Result<Value> {
    let info = teaching_lesson(&input.lesson)?.lesson.unwrap_or_default();
    let a = assignment_for(&info.id)?;
    let t = |f: &str, d: &str| a.as_ref().map_or(d.to_string(), |a| s(a, f).to_string());
    Ok(json!({
        "lesson": key(&info.id), "title": t("title", &info.title), "brief": t("brief", ""), "accepts": t("accepts", "text"),
        "graded": a.as_ref().is_none_or(|a| flag(a, "graded")), "opens_at": t("opens_at", ""), "closes_at": t("closes_at", ""),
    }))
}

fn status_words(status: &str, graded: bool) -> &'static str {
    match (status, graded) {
        ("pass", _) => "Passed.",
        ("fail", _) => "Not passed. You may hand in again.",
        ("returned", _) => "Returned to you with comments. Hand it in again.",
        (_, true) => "Handed in. Waiting for a teacher.",
        _ => "Handed in.",
    }
}

/// What a learner sees of an assignment: the brief, their hand-in and what became of it.
pub fn assignment_view(input: LessonOnly) -> Result<Value> {
    let c = lesson_ctx(&input.lesson)?;
    let info = c.lesson.clone().ok_or_else(|| Error::msg("there is no such lesson"))?;
    if info.kind != "assignment" {
        return Err(Error::msg("this lesson is not an assignment"));
    }
    let Some(a) = assignment_for(&info.id)? else {
        return Ok(json!({ "title": info.title, "course": key(&info.course), "lesson": key(&info.id), "brief": "This assignment has not been set up yet.", "can_submit": false, "status": "" }));
    };
    let user = me()?;
    let mine = db::find::<Record>("lms_submission").filter("assignment", rid(&a)).filter("user", key(&user)).first()?;
    let now = now()?;
    let mut closed = None;
    if !s(&a, "opens_at").is_empty() && seconds_between(&now, s(&a, "opens_at")).is_some_and(|d| d > 0) {
        closed = Some(format!("Opens on {}.", s(&a, "opens_at")));
    }
    if !s(&a, "closes_at").is_empty() && seconds_between(s(&a, "closes_at"), &now).is_some_and(|d| d > 0) {
        closed = Some(format!("Closed on {}.", s(&a, "closes_at")));
    }
    let status = mine.as_ref().map_or("", |m| s(m, "status"));
    let done = status == "pass" || (status == "submitted" && !flag(&a, "graded"));
    Ok(json!({
        "title": s(&a, "title"), "course": key(&info.course), "lesson": key(&info.id), "brief": s(&a, "brief"), "accepts": s(&a, "accepts"),
        "can_submit": c.enrolled && closed.is_none() && !done && status != "submitted" || (c.enrolled && closed.is_none() && matches!(status, "fail" | "returned")),
        "state": closed.unwrap_or_else(|| if mine.is_some() { status_words(status, flag(&a, "graded")).to_string() } else { "Not handed in yet.".to_string() }),
        "status": status, "answer": mine.as_ref().map_or("", |m| s(m, "answer")), "link": mine.as_ref().map_or("", |m| s(m, "link")),
        "comment": mine.as_ref().map_or("", |m| s(m, "comment")),
    }))
}

#[derive(Deserialize)]
pub struct SubmitWork {
    lesson: String,
    #[serde(default)]
    answer: Option<String>,
    #[serde(default)]
    link: Option<String>,
    #[serde(default)]
    file: Value,
}

pub fn submit_work(input: SubmitWork) -> Result<Value> {
    let c = lesson_ctx(&input.lesson)?;
    let info = c.lesson.clone().ok_or_else(|| Error::msg("there is no such lesson"))?;
    if info.kind != "assignment" || !c.enrolled {
        return Err(Error::msg("enrol in the course to hand in its assignment"));
    }
    let a = assignment_for(&info.id)?.ok_or_else(|| Error::msg("this assignment has not been set up yet"))?;
    let now = now()?;
    if !s(&a, "opens_at").is_empty() && seconds_between(&now, s(&a, "opens_at")).is_some_and(|d| d > 0) {
        return Err(Error::msg("this assignment is not open yet"));
    }
    if !s(&a, "closes_at").is_empty() && seconds_between(s(&a, "closes_at"), &now).is_some_and(|d| d > 0) {
        return Err(Error::msg("this assignment is closed"));
    }
    let user = me()?;
    let before = db::find::<Record>("lms_submission").filter("assignment", rid(&a)).filter("user", key(&user)).first()?;
    if let Some(b) = &before {
        if s(b, "status") == "pass" || (s(b, "status") == "submitted" && flag(&a, "graded")) {
            return Err(Error::msg(if s(b, "status") == "pass" { "this assignment is passed already" } else { "your work is waiting for a teacher; wait for the answer before handing in again" }));
        }
    }
    let mut data = json!({ "status": "submitted", "submitted_at": now, "comment": "", "marker": "", "marked_at": Value::Null });
    match s(&a, "accepts") {
        "file" => {
            let f = file_value(&input.file)?;
            if f.is_null() {
                return Err(Error::msg("attach your file"));
            }
            data["file_key"] = f.get("key").cloned().unwrap_or(Value::Null);
            data["file"] = f;
        }
        "link" => {
            let l = clean("the link", input.link.as_deref().unwrap_or_default(), 500)?;
            if !(l.starts_with("https://") || l.starts_with("http://")) {
                return Err(Error::msg("the link starts with https://"));
            }
            data["link"] = json!(l);
        }
        _ => data["answer"] = json!(clean("your answer", input.answer.as_deref().unwrap_or_default(), 50000)?),
    }
    let saved = match before {
        Some(b) => db::update::<Record>("lms_submission", rid(&b), &data)?.ok_or_else(|| Error::msg("the hand-in is gone"))?,
        None => {
            data["assignment"] = json!(rid(&a));
            data["course"] = json!(key(&info.course));
            data["lesson"] = json!(key(&info.id));
            data["user"] = json!(key(&user));
            db::create::<Record>("lms_submission", &data)?
        }
    };
    events::emit("assignment_submitted", &json!({ "submission": rid(&saved), "course": key(&info.course), "lesson": key(&info.id), "user": key(&user) }))?;
    // An assignment that is not graded is finished by handing it in.
    if !flag(&a, "graded") {
        let _ = aether_sdk::plugins::call::<Value>("lms", "complete_lesson", &json!({ "id": key(&info.id) }));
    }
    Ok(json!({ "lesson": key(&info.id), "id": rid(&saved) }))
}

fn file_value(value: &Value) -> Result<Value> {
    if value.is_null() {
        return Ok(Value::Null);
    }
    match value.get("key").and_then(Value::as_str) {
        Some(k) if k.starts_with("media/") => Ok(value.clone()),
        _ => Err(Error::msg("that is not an uploaded file")),
    }
}

/// The hand-ins of a lesson, for the teachers.
pub fn submissions(input: LessonOnly) -> Result<Vec<Value>> {
    let info = teaching_lesson(&input.lesson)?.lesson.unwrap_or_default();
    let Some(a) = assignment_for(&info.id)? else { return Ok(Vec::new()) };
    let people = org_people()?;
    let mut rows: Vec<Record> = db::find("lms_submission").filter("assignment", rid(&a)).limit(5000).all()?;
    rows.sort_by(|x, y| s(y, "submitted_at").cmp(s(x, "submitted_at")));
    Ok(rows.iter().map(|r| json!({ "id": rid(r), "learner": name_of(&people, s(r, "user")), "status": s(r, "status"), "submitted_at": s(r, "submitted_at") })).collect())
}

fn submission_row(id: &str) -> Result<(Record, Record)> {
    let r = db::get::<Record>("lms_submission", key(id))?.ok_or_else(|| Error::msg("there is no such hand-in"))?;
    let a = db::get::<Record>("lms_assignment", key(s(&r, "assignment")))?.ok_or_else(|| Error::msg("there is no such assignment"))?;
    if !course_ctx(s(&r, "course"))?.teaches {
        return Err(Error::msg("there is no such hand-in"));
    }
    Ok((r, a))
}

pub fn submission_form(input: IdOnly) -> Result<Value> {
    let (r, a) = submission_row(&input.id)?;
    let people = org_people()?;
    Ok(json!({
        "id": rid(&r), "lesson": key(s(&r, "lesson")), "learner": name_of(&people, s(&r, "user")), "assignment": s(&a, "title"), "brief": s(&a, "brief"),
        "answer": s(&r, "answer"), "link": s(&r, "link"), "file": r["file"], "submitted_at": s(&r, "submitted_at"), "status": s(&r, "status"), "comment": s(&r, "comment"),
    }))
}

#[derive(Deserialize)]
pub struct Grade {
    id: String,
    status: String,
    #[serde(default)]
    comment: Option<String>,
}

pub fn grade_submission(input: Grade) -> Result<Value> {
    let (r, a) = submission_row(&input.id)?;
    if !["pass", "fail", "returned"].contains(&input.status.as_str()) {
        return Err(Error::msg("the result is pass, fail or returned"));
    }
    let comment = optional("the comment", input.comment.as_deref().unwrap_or_default(), 5000)?;
    if input.status != "pass" && comment.is_empty() {
        return Err(Error::msg("tell the learner what to improve"));
    }
    db::update::<Record>("lms_submission", rid(&r), &json!({ "status": input.status, "comment": comment, "marker": me()?, "marked_at": now()? }))?;
    events::emit("assignment_graded", &json!({ "submission": rid(&r), "course": key(s(&r, "course")), "lesson": key(s(&r, "lesson")), "user": s(&r, "user"), "status": input.status }))?;
    aether_sdk::notify::Notification::new(format!("{}: {}", s(&a, "title"), match input.status.as_str() { "pass" => "passed", "fail" => "not passed", _ => "returned to you" }))
        .body(short(&comment, 200))
        .link(format!("/assess/work/{}", key(s(&r, "lesson"))))
        .to(aether_sdk::notify::Audience::Actors(vec![actor(s(&r, "user"))]))
        .send()?;
    Ok(json!({ "lesson": key(s(&r, "lesson")) }))
}

#[derive(Deserialize)]
pub struct MediaKey {
    key: String,
}

/// A hand-in file is read by whoever handed it in and by the teachers of the course.
pub fn can_read_media(input: MediaKey) -> Result<Value> {
    let user = me()?;
    let rows: Vec<Record> = db::find("lms_submission").filter("file_key", input.key.as_str()).limit(5).all()?;
    for r in &rows {
        if same(s(r, "user"), &user) || course_ctx(s(r, "course"))?.teaches {
            return Ok(json!({ "allow": true }));
        }
    }
    Ok(json!({ "allow": false }))
}
