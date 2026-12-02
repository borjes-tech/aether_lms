//! What a course is made of: chapters, lessons, and the people who teach it.

use std::collections::HashSet;

use aether_sdk::prelude::*;

use crate::common::*;
use crate::courses::{course_for, editable_course, refresh_counts, teaches};
use crate::learning::recompute_course;

pub const KINDS: &[&str] = &["text", "video", "file", "quiz", "assignment"];

pub fn chapters_of(course: &str) -> Result<Vec<Record>> {
    let mut rows: Vec<Record> = db::find("lms_chapter").filter("course", key(course)).limit(1000).all()?;
    rows.sort_by_key(|c| (int(c, "position"), s(c, "title").to_lowercase()));
    Ok(rows)
}

/// The lessons of a course in the order a learner meets them: by chapter, then by place in the chapter. Lessons that
/// were taken out (`hidden`) are left out unless asked for.
pub fn ordered_lessons(course: &str, with_hidden: bool) -> Result<Vec<Record>> {
    let chapters = chapters_of(course)?;
    let lessons: Vec<Record> = db::find("lms_lesson").filter("course", key(course)).limit(20000).all()?;
    let mut out = Vec::new();
    for chapter in &chapters {
        let mut here: Vec<&Record> = lessons.iter().filter(|l| same(s(l, "chapter"), rid(chapter))).collect();
        here.sort_by_key(|l| (int(l, "position"), s(l, "title").to_lowercase()));
        out.extend(here.into_iter().filter(|l| with_hidden || !flag(l, "hidden")).cloned());
    }
    Ok(out)
}

/// The lessons a learner may not open yet because an earlier one is not finished. A lesson is open when it comes at or
/// before the first one not finished, or when it was finished already, so switching the order on in the middle of a
/// course never takes work away.
pub fn locked_lessons(order: &[String], done: &HashSet<String>) -> HashSet<String> {
    let mut locked = HashSet::new();
    let mut past_first_unfinished = false;
    for lesson in order {
        if done.contains(lesson) {
            continue;
        }
        if past_first_unfinished {
            locked.insert(lesson.clone());
        } else {
            past_first_unfinished = true;
        }
    }
    locked
}

fn lesson_for(id: &str) -> Result<Record> {
    db::get::<Record>("lms_lesson", key(id))?.ok_or_else(|| Error::msg("there is no such lesson"))
}

/// A lesson of a course the caller may change.
pub fn editable_lesson(id: &str) -> Result<(Record, Record)> {
    let lesson = lesson_for(id)?;
    let (course, _) = editable_course(s(&lesson, "course"))?;
    Ok((lesson, course))
}

fn chapter_for(id: &str) -> Result<Record> {
    db::get::<Record>("lms_chapter", key(id))?.ok_or_else(|| Error::msg("there is no such chapter"))
}

fn editable_chapter(id: &str) -> Result<(Record, Record)> {
    let chapter = chapter_for(id)?;
    let (course, _) = editable_course(s(&chapter, "course"))?;
    Ok((chapter, course))
}

// ---- the outline, for the author

#[derive(Deserialize)]
pub struct CourseOnly {
    pub id: String,
}

fn authoring_course(id: &str) -> Result<Record> {
    let me = me()?;
    let course = course_for(id)?;
    if !teaches(&course, &me)? {
        return Err(Error::msg("there is no such course"));
    }
    Ok(course)
}

pub fn chapter_rows(input: CourseOnly) -> Result<Vec<Value>> {
    let course = authoring_course(&input.id)?;
    let lessons = ordered_lessons(rid(&course), true)?;
    Ok(chapters_of(rid(&course))?
        .iter()
        .map(|c| {
            let n = lessons.iter().filter(|l| same(s(l, "chapter"), rid(c)) && !flag(l, "hidden")).count();
            json!({ "id": rid(c), "title": s(c, "title"), "position": int(c, "position") + 1, "lessons": n })
        })
        .collect())
}

pub fn lesson_rows(input: CourseOnly) -> Result<Vec<Value>> {
    let course = authoring_course(&input.id)?;
    let chapters = chapters_of(rid(&course))?;
    Ok(ordered_lessons(rid(&course), true)?
        .iter()
        .map(|l| {
            let chapter = chapters.iter().find(|c| same(s(l, "chapter"), rid(c))).map(|c| s(c, "title")).unwrap_or_default();
            json!({ "id": rid(l), "chapter": chapter, "title": s(l, "title"), "kind": s(l, "kind"), "minutes": int(l, "minutes"),
                    "preview": flag(l, "preview"), "state": if flag(l, "hidden") { "hidden" } else { "live" } })
        })
        .collect())
}

// ---- chapters

#[derive(Deserialize)]
pub struct NewChapter {
    course: String,
    title: String,
}

pub fn add_chapter(input: NewChapter) -> Result<Value> {
    let (course, _) = editable_course(&input.course)?;
    let title = clean("the title", &input.title, 200)?;
    let next = chapters_of(rid(&course))?.iter().map(|c| int(c, "position") + 1).max().unwrap_or(0);
    let chapter = db::create::<Record>("lms_chapter", &json!({ "course": rid(&course), "title": title, "position": next }))?;
    Ok(json!({ "id": rid(&chapter) }))
}

#[derive(Deserialize)]
pub struct SetChapter {
    id: String,
    title: String,
}

pub fn update_chapter(input: SetChapter) -> Result<Value> {
    let (chapter, _) = editable_chapter(&input.id)?;
    let title = clean("the title", &input.title, 200)?;
    db::update::<Record>("lms_chapter", rid(&chapter), &json!({ "title": title }))?;
    Ok(json!({ "id": rid(&chapter), "course": key(s(&chapter, "course")) }))
}

pub fn get_chapter(input: IdOnly) -> Result<Value> {
    let chapter = chapter_for(&input.id)?;
    authoring_course(s(&chapter, "course"))?;
    Ok(json!({ "id": rid(&chapter), "course": key(s(&chapter, "course")), "title": s(&chapter, "title") }))
}

pub fn delete_chapter(input: IdOnly) -> Result<Value> {
    let (chapter, course) = editable_chapter(&input.id)?;
    if ordered_lessons(rid(&course), true)?.iter().any(|l| same(s(l, "chapter"), rid(&chapter))) {
        return Err(Error::msg("take the lessons out of this chapter first"));
    }
    db::delete::<Record>("lms_chapter", rid(&chapter))?;
    Ok(json!({ "deleted": true }))
}

fn renumber(model: &str, moves: Vec<(String, i64)>) -> Result<()> {
    for (id, position) in moves {
        db::update::<Record>(model, &id, &json!({ "position": position }))?;
    }
    Ok(())
}

pub fn move_chapter(id: &str, by: i64) -> Result<Value> {
    let (chapter, course) = editable_chapter(id)?;
    let rows: Vec<(String, i64)> = chapters_of(rid(&course))?.iter().enumerate().map(|(i, c)| (rid(c).to_string(), i as i64)).collect();
    renumber("lms_chapter", shifted(&rows, rid(&chapter), by))?;
    Ok(json!({ "id": rid(&chapter) }))
}

// ---- lessons

#[derive(Deserialize)]
pub struct NewLesson {
    chapter: String,
    title: String,
    #[serde(default)]
    kind: Option<String>,
}

pub fn add_lesson(input: NewLesson) -> Result<Value> {
    let (chapter, course) = editable_chapter(&input.chapter)?;
    let title = clean("the title", &input.title, 200)?;
    let kind = input.kind.unwrap_or_else(|| "text".into());
    if !KINDS.contains(&kind.as_str()) {
        return Err(Error::msg("the kind is text, video, file, quiz or assignment"));
    }
    let next = ordered_lessons(rid(&course), true)?
        .iter()
        .filter(|l| same(s(l, "chapter"), rid(&chapter)))
        .map(|l| int(l, "position") + 1)
        .max()
        .unwrap_or(0);
    let lesson = db::create::<Record>(
        "lms_lesson",
        &json!({ "chapter": rid(&chapter), "course": rid(&course), "title": title, "kind": kind, "position": next }),
    )?;
    refresh_counts(rid(&course))?;
    recompute_course(rid(&course))?;
    Ok(json!({ "id": rid(&lesson) }))
}

pub fn lesson_form(input: IdOnly) -> Result<Value> {
    let lesson = lesson_for(&input.id)?;
    authoring_course(s(&lesson, "course"))?;
    Ok(json!({
        "id": rid(&lesson), "course": key(s(&lesson, "course")), "chapter": key(s(&lesson, "chapter")), "title": s(&lesson, "title"),
        "kind": s(&lesson, "kind"), "body": s(&lesson, "body"), "video": lesson.get("video").cloned().unwrap_or(Value::Null),
        "video_link": s(&lesson, "video_link"), "file": lesson.get("file").cloned().unwrap_or(Value::Null),
        "minutes": int(&lesson, "minutes"), "preview": flag(&lesson, "preview"), "notes": s(&lesson, "notes"), "hidden": flag(&lesson, "hidden"),
    }))
}

#[derive(Deserialize)]
pub struct SetLesson {
    id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    video: Option<Value>,
    #[serde(default)]
    video_link: Option<String>,
    #[serde(default)]
    file: Option<Value>,
    #[serde(default)]
    minutes: Option<i64>,
    #[serde(default)]
    preview: Option<bool>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    chapter: Option<String>,
}

pub fn update_lesson(input: SetLesson) -> Result<Value> {
    let (lesson, course) = editable_lesson(&input.id)?;
    let mut changes = json!({});
    if let Some(title) = input.title {
        changes["title"] = json!(clean("the title", &title, 200)?);
    }
    if let Some(kind) = input.kind {
        if !KINDS.contains(&kind.as_str()) {
            return Err(Error::msg("the kind is text, video, file, quiz or assignment"));
        }
        changes["kind"] = json!(kind);
    }
    if let Some(body) = input.body {
        if body.chars().count() > 200_000 {
            return Err(Error::msg("the text is at most 200,000 characters"));
        }
        changes["body"] = json!(body);
    }
    if let Some(video) = input.video {
        let video = if video == json!("") { Value::Null } else { video };
        let value = file_value("the video", &video)?;
        changes["video_key"] = value.get("key").cloned().unwrap_or(Value::Null);
        changes["video"] = value;
    }
    if let Some(link) = input.video_link {
        changes["video_link"] = json!(web_address("the video address", &link)?);
    }
    if let Some(file) = input.file {
        let file = if file == json!("") { Value::Null } else { file };
        let value = file_value("the file", &file)?;
        changes["file_key"] = value.get("key").cloned().unwrap_or(Value::Null);
        changes["file"] = value;
    }
    if let Some(minutes) = input.minutes {
        if !(0..=10_000).contains(&minutes) {
            return Err(Error::msg("minutes are 0 to 10,000"));
        }
        changes["minutes"] = json!(minutes);
    }
    if let Some(preview) = input.preview {
        changes["preview"] = json!(preview);
    }
    if let Some(notes) = input.notes {
        changes["notes"] = json!(optional("the notes", &notes, 20_000)?);
    }
    if let Some(chapter) = input.chapter.filter(|c| !same(c, s(&lesson, "chapter"))) {
        let target = chapter_for(&chapter)?;
        if !same(s(&target, "course"), rid(&course)) {
            return Err(Error::msg("that chapter belongs to another course"));
        }
        changes["chapter"] = json!(rid(&target));
        let last = ordered_lessons(rid(&course), true)?.iter().filter(|l| same(s(l, "chapter"), rid(&target))).count();
        changes["position"] = json!(last);
    }
    db::update::<Record>("lms_lesson", rid(&lesson), &changes)?.ok_or_else(|| Error::msg("the lesson is gone"))?;
    Ok(json!({ "id": rid(&lesson), "course": rid(&course) }))
}

/// A lesson nobody has started is deleted. One that learners have worked on is hidden instead, so what they did stays true.
pub fn delete_lesson(input: IdOnly) -> Result<Value> {
    let (lesson, course) = editable_lesson(&input.id)?;
    let worked_on = db::find::<Record>("lms_progress").filter("lesson", rid(&lesson)).count()? > 0;
    let hidden = if worked_on {
        db::update::<Record>("lms_lesson", rid(&lesson), &json!({ "hidden": true }))?;
        true
    } else {
        db::delete::<Record>("lms_lesson", rid(&lesson))?;
        false
    };
    refresh_counts(rid(&course))?;
    recompute_course(rid(&course))?;
    Ok(json!({ "deleted": !hidden, "hidden": hidden }))
}

pub fn restore_lesson(input: IdOnly) -> Result<Value> {
    let (lesson, course) = editable_lesson(&input.id)?;
    db::update::<Record>("lms_lesson", rid(&lesson), &json!({ "hidden": false }))?;
    refresh_counts(rid(&course))?;
    recompute_course(rid(&course))?;
    Ok(json!({ "id": rid(&lesson) }))
}

pub fn move_lesson(id: &str, by: i64) -> Result<Value> {
    let (lesson, course) = editable_lesson(id)?;
    let rows: Vec<(String, i64)> = ordered_lessons(rid(&course), true)?
        .iter()
        .filter(|l| same(s(l, "chapter"), s(&lesson, "chapter")))
        .enumerate()
        .map(|(i, l)| (rid(l).to_string(), i as i64))
        .collect();
    renumber("lms_lesson", shifted(&rows, rid(&lesson), by))?;
    Ok(json!({ "id": rid(&lesson) }))
}

// ---- teachers

#[derive(Deserialize)]
pub struct NewTeacher {
    course: String,
    user: String,
}

pub fn add_teacher(input: NewTeacher) -> Result<Value> {
    let (course, _) = editable_course(&input.course)?;
    let people = org_people()?;
    let person = people
        .iter()
        .find(|p| same(&p.id, &input.user))
        .ok_or_else(|| Error::msg("there is no such person in the organization"))?;
    if let Some(row) = crate::courses::teacher_row(rid(&course), &person.id)? {
        return Ok(json!({ "id": rid(&row) }));
    }
    let row = db::create::<Record>("lms_teacher", &json!({ "course": rid(&course), "user": person.id }))?;
    Ok(json!({ "id": rid(&row) }))
}

pub fn remove_teacher(input: IdOnly) -> Result<Value> {
    let row = db::get::<Record>("lms_teacher", key(&input.id))?.ok_or_else(|| Error::msg("there is no such teacher"))?;
    let (course, _) = editable_course(s(&row, "course"))?;
    if same(s(&course, "author"), s(&row, "user")) {
        return Err(Error::msg("the author always teaches the course"));
    }
    db::delete::<Record>("lms_teacher", rid(&row))?;
    Ok(json!({ "deleted": true }))
}

pub fn list_teachers(input: CourseOnly) -> Result<Vec<Value>> {
    let course = authoring_course(&input.id)?;
    let people = org_people()?;
    let rows: Vec<Record> = db::find("lms_teacher").filter("course", rid(&course)).limit(200).all()?;
    Ok(rows
        .iter()
        .map(|t| json!({ "id": rid(t), "name": name_of(&people, s(t, "user")), "author": same(s(&course, "author"), s(t, "user")) }))
        .collect())
}

/// People who can be named as teachers: everyone in the organization.
pub fn people_list(_: Empty) -> Result<Vec<Value>> {
    me()?;
    Ok(org_people()?.iter().map(|p| json!({ "id": key(&p.id), "name": p.name })).collect())
}

// ---- files of lessons: the media guard

#[derive(Deserialize)]
pub struct MediaKey {
    key: String,
}

/// May the caller read this stored file? Files of lessons follow the lesson: those who write, teach or moderate read all of
/// them; a learner reads the file of a lesson they may open.
pub fn can_read_media(input: MediaKey) -> Result<Value> {
    let me = me()?;
    if is_course_staff()? {
        return Ok(json!({ "allow": true }));
    }
    let mut lessons: Vec<Record> = db::find("lms_lesson").filter("video_key", input.key.as_str()).limit(5).all()?;
    lessons.extend(db::find::<Record>("lms_lesson").filter("file_key", input.key.as_str()).limit(5).all()?);
    for lesson in &lessons {
        if crate::learning::may_open(lesson, &me)? {
            return Ok(json!({ "allow": true }));
        }
    }
    Ok(json!({ "allow": false }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn order(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn only_the_first_unfinished_lesson_is_open() {
        let locked = locked_lessons(&order(&["a", "b", "c", "d"]), &set(&["a"]));
        assert_eq!(locked, set(&["c", "d"]));
    }

    #[test]
    fn a_new_learner_may_open_the_first_lesson_only() {
        assert_eq!(locked_lessons(&order(&["a", "b", "c"]), &set(&[])), set(&["b", "c"]));
    }

    #[test]
    fn finished_lessons_stay_open_even_after_a_gap() {
        // c was finished before the order was switched on; b is still the next one, and c stays open.
        assert_eq!(locked_lessons(&order(&["a", "b", "c", "d"]), &set(&["a", "c"])), set(&["d"]));
    }

    #[test]
    fn nothing_is_locked_when_everything_is_done() {
        assert!(locked_lessons(&order(&["a", "b"]), &set(&["a", "b"])).is_empty());
    }
}
