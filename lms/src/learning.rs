//! Learning: enrolling, opening lessons in order, finishing them, the progress the server works out, and reviews.

use std::collections::{HashMap, HashSet};

use aether_sdk::prelude::*;

use crate::common::*;
use crate::content::{locked_lessons, ordered_lessons};
use crate::courses::{enrollment_of, enrollment_row, refresh_counts, teaches, visible_course};

/// Whole percent, rounded down, so 100 means every lesson is done.
pub fn percent(total: usize, done: usize) -> i64 {
    if total == 0 {
        0
    } else {
        (done.min(total) * 100 / total) as i64
    }
}

/// The lessons this person has finished in this course.
fn done_set(course: &str, user: &str) -> Result<HashSet<String>> {
    let rows: Vec<Record> = db::find("lms_progress").filter("course", key(course)).filter("user", user).filter("status", "done").limit(20000).all()?;
    Ok(rows.iter().map(|r| key(s(r, "lesson")).to_string()).collect())
}

fn is_locked(course: &Record, user: &str, lesson: &str) -> Result<bool> {
    if !flag(course, "enforce_order") {
        return Ok(false);
    }
    let order: Vec<String> = ordered_lessons(rid(course), false)?.iter().map(|l| rid(l).to_string()).collect();
    Ok(locked_lessons(&order, &done_set(rid(course), user)?).contains(key(lesson)))
}

/// May this person read the lesson? Those who work on the course always; an enrolled learner, unless the course keeps its
/// order and an earlier lesson is not finished; anyone else only a preview lesson of a published course.
pub fn may_open(lesson: &Record, me: &str) -> Result<bool> {
    let Some(course) = db::get::<Record>("lms_course", key(s(lesson, "course")))? else { return Ok(false) };
    if teaches(&course, me)? {
        return Ok(true);
    }
    if flag(lesson, "hidden") {
        return Ok(false);
    }
    if enrollment_of(rid(&course), me)?.is_some() {
        return Ok(!is_locked(&course, me, rid(lesson))?);
    }
    Ok(s(&course, "status") == "published" && flag(lesson, "preview"))
}

fn learner_for(user: &str) -> Result<Record> {
    if let Some(row) = db::find::<Record>("lms_learner").filter("user", user).first()? {
        return Ok(row);
    }
    let name = name_of(&org_people()?, user);
    match db::create::<Record>("lms_learner", &json!({ "user": user, "name_as_printed": name, "joined_at": now()? })) {
        Ok(row) => Ok(row),
        // Another call made it between our look and our write: use theirs.
        Err(e) => db::find::<Record>("lms_learner").filter("user", user).first()?.ok_or(e),
    }
}

/// Works out an enrollment's progress from the lessons finished, and marks the course complete the first time it reaches 100.
fn recompute_one(enrollment: &Record, visible: &HashSet<String>, done: &HashSet<String>) -> Result<i64> {
    let finished = visible.iter().filter(|l| done.contains(*l)).count();
    let pct = percent(visible.len(), finished);
    let mut changes = json!({});
    if pct != int(enrollment, "progress") {
        changes["progress"] = json!(pct);
    }
    let completes = pct == 100 && text(enrollment, "completed_at").is_none();
    if completes {
        changes["completed_at"] = json!(now()?);
    }
    if changes.as_object().is_some_and(|c| !c.is_empty()) {
        db::update::<Record>("lms_enrollment", rid(enrollment), &changes)?;
    }
    if completes {
        events::emit("course_completed", &json!({ "course": key(s(enrollment, "course")), "user": s(enrollment, "user") }))?;
    }
    Ok(pct)
}

/// Recomputes everyone in a course (after lessons were added, hidden or deleted).
pub fn recompute_course(course: &str) -> Result<()> {
    let visible: HashSet<String> = ordered_lessons(course, false)?.iter().map(|l| rid(l).to_string()).collect();
    let mut enrollments: Vec<Record> = db::find("lms_enrollment").filter("course", key(course)).limit(20000).all()?;
    enrollments.retain(|e| text(e, "left_at").is_none());
    if enrollments.is_empty() {
        return Ok(());
    }
    let progress: Vec<Record> = db::find("lms_progress").filter("course", key(course)).filter("status", "done").limit(200_000).all()?;
    let mut done: HashMap<String, HashSet<String>> = HashMap::new();
    for row in &progress {
        done.entry(key(s(row, "user")).to_string()).or_default().insert(key(s(row, "lesson")).to_string());
    }
    let none = HashSet::new();
    for e in &enrollments {
        recompute_one(e, &visible, done.get(key(s(e, "user"))).unwrap_or(&none))?;
    }
    Ok(())
}

// ---- enrolling

#[derive(Deserialize)]
pub struct CourseOnly {
    pub course: String,
}

fn open_for_enrolment(course: &Record) -> Result<()> {
    if s(course, "status") != "published" {
        return Err(Error::msg("this course is not open for enrolment"));
    }
    Ok(())
}

fn enrol(course: &Record, user: &str, source: &str, sponsor: Option<&str>) -> Result<(Record, bool)> {
    if let Some(existing) = enrollment_row(rid(course), user)? {
        if text(&existing, "left_at").is_none() {
            return Ok((existing, false));
        }
        // Coming back: the lessons they finished are still finished.
        let back = db::update::<Record>("lms_enrollment", rid(&existing), &json!({ "left_at": Value::Null }))?.unwrap_or(existing);
        refresh_counts(rid(course))?;
        events::emit("enrolled", &json!({ "course": rid(course), "user": user, "source": source, "returning": true }))?;
        return Ok((back, true));
    }
    learner_for(user)?;
    let mut data = json!({ "course": rid(course), "user": user, "role": "student", "source": source, "progress": 0, "enrolled_at": now()? });
    if let Some(sponsor) = sponsor {
        data["sponsor"] = json!(sponsor);
    }
    let created = match db::create::<Record>("lms_enrollment", &data) {
        Ok(row) => (row, true),
        Err(e) => match enrollment_row(rid(course), user)? {
            Some(row) => (row, false),
            None => return Err(e),
        },
    };
    if created.1 {
        refresh_counts(rid(course))?;
        events::emit("enrolled", &json!({ "course": rid(course), "user": user, "source": source }))?;
    }
    Ok(created)
}

/// The page's *Enrol* and *Leave* buttons send the course as `id`.
pub fn enroll_here(input: IdOnly) -> Result<Value> {
    enroll(CourseOnly { course: input.id })
}

pub fn leave_here(input: IdOnly) -> Result<Value> {
    unenroll(CourseOnly { course: input.id })
}

pub fn enroll(input: CourseOnly) -> Result<Value> {
    let (course, me) = visible_course(&input.course)?;
    open_for_enrolment(&course)?;
    if is_off(&course, "self_paced") {
        return Err(Error::msg("this course is taken through a cohort"));
    }
    let (e, _) = enrol(&course, &me, "self", None)?;
    Ok(json!({ "id": rid(&e), "progress": int(&e, "progress") }))
}

#[derive(Deserialize)]
pub struct EnrolUser {
    course: String,
    user: String,
    #[serde(default)]
    sponsor: Option<String>,
}

/// A teacher, an author or staff puts a person into the course (also when it is only for cohorts).
pub fn enroll_user(input: EnrolUser) -> Result<Value> {
    let (course, me) = visible_course(&input.course)?;
    if !teaches(&course, &me)? {
        return Err(Error::msg("only the people who teach the course can enrol others"));
    }
    open_for_enrolment(&course)?;
    let people = org_people()?;
    let person = people.iter().find(|p| same(&p.id, &input.user)).ok_or_else(|| Error::msg("there is no such person in the organization"))?;
    let sponsor = match input.sponsor.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(party) => Some(id_text(&require("party.party", party, "party")?).to_string()),
        None => None,
    };
    let source = if sponsor.is_some() { "sponsor" } else { "staff" };
    let (e, _) = enrol(&course, &person.id, source, sponsor.as_deref())?;
    Ok(json!({ "id": rid(&e), "progress": int(&e, "progress") }))
}

use aether_sdk::records::{is_off, require};

/// Leaving is always possible. The enrolment stays, marked as left, with every lesson finished and the completion date, so coming back
/// (or an instructor putting the person back) picks up where they were and a completed course is not completed twice.
fn leave(course: &Record, user: &str, by: &str) -> Result<Value> {
    let Some(e) = enrollment_of(rid(course), user)? else { return Ok(json!({ "left": false })) };
    db::update::<Record>("lms_enrollment", rid(&e), &json!({ "left_at": now()? }))?;
    refresh_counts(rid(course))?;
    events::emit("left_course", &json!({ "course": rid(course), "user": user, "by": by }))?;
    Ok(json!({ "left": true }))
}

pub fn unenroll(input: CourseOnly) -> Result<Value> {
    let (course, me) = visible_course(&input.course)?;
    leave(&course, &me, &me)
}

/// A teacher, an author or staff takes a person out of the course (the row id is the enrolment's).
pub fn remove_learner(input: IdOnly) -> Result<Value> {
    let me = me()?;
    let e = db::get::<Record>("lms_enrollment", key(&input.id))?.ok_or_else(|| Error::msg("there is no such enrolment"))?;
    let course = crate::courses::course_for(s(&e, "course"))?;
    if !teaches(&course, &me)? {
        return Err(Error::msg("there is no such enrolment"));
    }
    leave(&course, s(&e, "user"), &me)
}

pub fn my_courses(_: Empty) -> Result<Vec<Value>> {
    let me = me()?;
    let rows: Vec<Record> = db::find("lms_enrollment").filter("user", me.as_str()).limit(1000).all()?;
    let mut out = Vec::new();
    for e in rows.iter().filter(|e| text(e, "left_at").is_none()) {
        let Some(course) = db::get::<Record>("lms_course", key(s(e, "course")))? else { continue };
        let done = text(e, "completed_at").is_some();
        let next = if done { None } else { next_lesson(rid(&course), &me)? };
        out.push((
            done,
            s(e, "enrolled_at").to_string(),
            json!({ "id": rid(&course), "title": s(&course, "title"), "progress": int(e, "progress"),
                    "next": next.map(|n| n.1).unwrap_or_default(),
                    "state": if done { "Completed" } else if int(e, "progress") > 0 { "In progress" } else { "Not started" },
                    "enrolled": s(e, "enrolled_at").chars().take(10).collect::<String>() }),
        ));
    }
    // Unfinished first, newest enrolment first.
    out.sort_by(|a, b| (a.0, std::cmp::Reverse(&a.1)).cmp(&(b.0, std::cmp::Reverse(&b.1))));
    Ok(out.into_iter().map(|r| r.2).collect())
}

// ---- lessons

fn lesson_state(lesson: &Record, enrolled: bool, teacher: bool, locked: &HashSet<String>, done: &HashSet<String>) -> &'static str {
    if teacher {
        return "Open";
    }
    if !enrolled {
        return if flag(lesson, "preview") { "Preview" } else { "Enrol to open" };
    }
    if done.contains(rid(lesson)) {
        "Done"
    } else if locked.contains(rid(lesson)) {
        "Locked"
    } else {
        "To do"
    }
}

/// The first lesson the learner has not finished: where to carry on. It is never a locked one, because the order locks only what
/// comes after the first unfinished lesson.
pub fn next_lesson(course: &str, user: &str) -> Result<Option<(String, String)>> {
    let done = done_set(course, user)?;
    Ok(ordered_lessons(course, false)?.iter().find(|l| !done.contains(rid(l))).map(|l| (rid(l).to_string(), s(l, "title").to_string())))
}

/// The lessons of a course as the caller sees them.
pub fn course_lessons(input: IdOnly) -> Result<Vec<Value>> {
    let (course, me) = visible_course(&input.id)?;
    let teacher = teaches(&course, &me)?;
    let enrolled = enrollment_of(rid(&course), &me)?.is_some();
    let lessons = ordered_lessons(rid(&course), false)?;
    let done = done_set(rid(&course), &me)?;
    let locked = if enrolled && flag(&course, "enforce_order") {
        locked_lessons(&lessons.iter().map(|l| rid(l).to_string()).collect::<Vec<_>>(), &done)
    } else {
        HashSet::new()
    };
    let chapters = crate::content::chapters_of(rid(&course))?;
    Ok(lessons
        .iter()
        .map(|l| {
            let chapter = chapters.iter().find(|c| same(s(l, "chapter"), rid(c))).map(|c| s(c, "title")).unwrap_or_default();
            json!({ "id": rid(l), "chapter": chapter, "title": s(l, "title"), "kind": s(l, "kind"), "minutes": int(l, "minutes"),
                    "state": lesson_state(l, enrolled, teacher, &locked, &done) })
        })
        .collect())
}

fn lesson_for(id: &str) -> Result<Record> {
    db::get::<Record>("lms_lesson", key(id))?.ok_or_else(|| Error::msg("there is no such lesson"))
}

/// The lesson and the course around it, for someone who may open it. Anyone else is told there is no such lesson.
fn openable(id: &str) -> Result<(Record, Record, String)> {
    let me = me()?;
    let lesson = lesson_for(id)?;
    let course = db::get::<Record>("lms_course", key(s(&lesson, "course")))?.ok_or_else(|| Error::msg("there is no such lesson"))?;
    if !may_open(&lesson, &me)? {
        // A locked lesson is a lesson the learner knows about; say why.
        if enrollment_of(rid(&course), &me)?.is_some() && !flag(&lesson, "hidden") {
            return Err(Error::msg("finish the earlier lessons first"));
        }
        return Err(Error::msg("there is no such lesson"));
    }
    Ok((lesson, course, me))
}

const ASSESSED: &[&str] = &["quiz", "assignment"];

/// Whether the caller has passed the quiz or assignment of this lesson, as `lms_assess` (which holds the attempts) says. Without
/// that plugin there is nothing to pass.
fn assessment_passed(lesson: &Record) -> Result<bool> {
    if !aether_sdk::plugins::available("lms_assess")? {
        return Ok(false);
    }
    aether_sdk::plugins::call("lms_assess", "lesson_passed", &json!({ "lesson": rid(lesson) }))
}

fn mark(lesson: &Record, course: &Record, enrollment: &Record, me: &str, done: bool, seconds: Option<i64>) -> Result<()> {
    let existing = db::find::<Record>("lms_progress").filter("user", me).filter("lesson", rid(lesson)).first()?;
    let mut changes = json!({});
    if let Some(sec) = seconds {
        changes["seconds"] = json!(sec.max(existing.as_ref().map_or(0, |p| int(p, "seconds"))));
        changes["reported_at"] = json!(now()?);
    }
    if done {
        changes["status"] = json!("done");
        if existing.as_ref().is_none_or(|p| s(p, "status") != "done") {
            changes["done_at"] = json!(now()?);
        }
    }
    match existing {
        Some(p) => {
            if changes.as_object().is_some_and(|c| !c.is_empty()) {
                db::update::<Record>("lms_progress", rid(&p), &changes)?;
            }
        }
        None => {
            changes["enrollment"] = json!(rid(enrollment));
            changes["course"] = json!(rid(course));
            changes["user"] = json!(me);
            changes["lesson"] = json!(rid(lesson));
            if changes.get("status").is_none() {
                changes["status"] = json!("started");
            }
            if let Err(e) = db::create::<Record>("lms_progress", &changes) {
                // Two tabs at once: the other one made the row; use it.
                let Some(p) = db::find::<Record>("lms_progress").filter("user", me).filter("lesson", rid(lesson)).first()? else { return Err(e) };
                let mut fix = changes.clone();
                for k in ["enrollment", "course", "user", "lesson"] {
                    fix.as_object_mut().map(|o| o.remove(k));
                }
                db::update::<Record>("lms_progress", rid(&p), &fix)?;
            }
        }
    }
    Ok(())
}

/// Opens a lesson. For an enrolled learner this also notes that it was started and where they are in the course.
pub fn open_lesson(input: IdOnly) -> Result<Value> {
    let (lesson, course, me) = openable(&input.id)?;
    let teacher = teaches(&course, &me)?;
    let enrollment = enrollment_of(rid(&course), &me)?;
    if let Some(e) = &enrollment {
        mark(&lesson, &course, e, &me, false, None)?;
        if !same(s(e, "current_lesson"), rid(&lesson)) {
            db::update::<Record>("lms_enrollment", rid(e), &json!({ "current_lesson": rid(&lesson) }))?;
        }
        // A quiz marked or an assignment graded since the learner was last here counts now.
        if ASSESSED.contains(&s(&lesson, "kind")) && !done_set(rid(&course), &me)?.contains(rid(&lesson)) && assessment_passed(&lesson)? {
            finish(&lesson, &course, &me, None, true)?;
        }
    }
    let order: Vec<Record> = ordered_lessons(rid(&course), false)?;
    let at = order.iter().position(|l| same(rid(l), rid(&lesson)));
    let link = |l: &Record| format!("/learning/l/{}", rid(l));
    let mut navigation = Vec::new();
    match s(&lesson, "kind") {
        "quiz" if enrollment.is_some() => navigation.push(format!("[Take the quiz](/assess/quiz/{})", rid(&lesson))),
        "assignment" if enrollment.is_some() => navigation.push(format!("[Open the assignment](/assess/work/{})", rid(&lesson))),
        _ => {}
    }
    if let Some(i) = at {
        if i > 0 {
            navigation.push(format!("Before: [{}]({})", s(&order[i - 1], "title"), link(&order[i - 1])));
        }
        if i + 1 < order.len() {
            navigation.push(format!("Next: [{}]({})", s(&order[i + 1], "title"), link(&order[i + 1])));
        }
    }
    navigation.push(format!("[Back to the course](/learning/c/{})", rid(&course)));
    let done = done_set(rid(&course), &me)?.contains(rid(&lesson));
    let mut out = json!({
        "id": rid(&lesson), "course": rid(&course), "course_title": s(&course, "title"), "title": s(&lesson, "title"),
        "kind": s(&lesson, "kind"), "body": s(&lesson, "body"), "video": lesson.get("video").cloned().unwrap_or(Value::Null),
        "video_link": s(&lesson, "video_link"), "file": lesson.get("file").cloned().unwrap_or(Value::Null),
        "minutes": int(&lesson, "minutes"), "enrolled": enrollment.is_some(), "done": if done { "Done" } else if enrollment.is_some() { "To do" } else { "Preview" },
        "navigation": navigation.join("  ·  "),
    });
    if teacher {
        out["notes"] = json!(s(&lesson, "notes"));
    }
    Ok(out)
}

/// What `lms_assess` needs to know about a course for the caller: whether they teach it, may change it, or are in it.
pub fn course_context(input: IdOnly) -> Result<Value> {
    let (course, me) = visible_course(&input.id)?;
    Ok(json!({
        "id": rid(&course), "title": s(&course, "title"), "status": s(&course, "status"), "author": s(&course, "author"),
        "teaches": teaches(&course, &me)?, "can_edit": is_staff()? || (same(s(&course, "author"), &me) && has_role(AUTHOR)?),
        "enrolled": enrollment_of(rid(&course), &me)?.is_some(), "staff": is_staff()?, "user": me,
    }))
}

/// The same for a lesson: only for someone who may open it (a locked lesson is "no such lesson" here).
pub fn lesson_context(input: IdOnly) -> Result<Value> {
    let (lesson, course, _) = openable(&input.id)?;
    let mut out = course_context(IdOnly { id: rid(&course).to_string() })?;
    out["lesson"] = json!({ "id": rid(&lesson), "title": s(&lesson, "title"), "kind": s(&lesson, "kind"), "course": rid(&course) });
    Ok(out)
}

pub fn lesson_header(input: IdOnly) -> Result<Value> {
    let (lesson, course, _) = openable(&input.id)?;
    Ok(json!({ "title": s(&lesson, "title"), "subtitle": format!("{} · {}", s(&course, "title"), s(&lesson, "kind")) }))
}

#[derive(Deserialize)]
pub struct Watch {
    lesson: String,
    #[serde(default)]
    seconds: i64,
    #[serde(default)]
    ended: bool,
}

/// What a player may claim: it can have moved on by about the time since its last report (twice over, for faster playing) and a
/// few seconds. The first report of a lesson is treated as 30 seconds of playing.
pub fn allowed_seconds(previous: i64, claimed: i64, since_last_report: Option<i64>) -> i64 {
    let elapsed = since_last_report.unwrap_or(30).max(0);
    claimed.min(previous + elapsed * 2 + 5).max(previous)
}

/// Whether a video that was played to its end counts: with a length given, most of it must have been really watched.
pub fn watched_enough(seconds: i64, minutes: i64) -> bool {
    if minutes <= 0 {
        return seconds > 0;
    }
    seconds * 100 >= minutes * 60 * 80
}

fn seconds_between(earlier: &str, later: &str) -> Option<i64> {
    let a = aether_sdk::dates::parse_datetime(earlier).ok()?;
    let b = aether_sdk::dates::parse_datetime(later).ok()?;
    Some((b - a).num_seconds())
}

fn watch(lesson: &Record, course: &Record, me: &str, claimed: i64, ended: bool) -> Result<Value> {
    let claimed = claimed.clamp(0, 86_400);
    if !flag(course, "prevent_skipping") {
        return finish(lesson, course, me, Some(claimed), ended && s(lesson, "kind") == "video");
    }
    let before = db::find::<Record>("lms_progress").filter("user", me).filter("lesson", rid(lesson)).first()?;
    let (previous, since) = match &before {
        Some(p) => (int(p, "seconds"), text(p, "reported_at").and_then(|at| seconds_between(at, &now().unwrap_or_default()))),
        None => (0, None),
    };
    let seconds = allowed_seconds(previous, claimed, since);
    let done = ended && s(lesson, "kind") == "video" && watched_enough(seconds, int(lesson, "minutes"));
    finish(lesson, course, me, Some(seconds), done)
}

fn finish(lesson: &Record, course: &Record, me: &str, seconds: Option<i64>, done: bool) -> Result<Value> {
    let Some(e) = enrollment_of(rid(course), me)? else {
        return Err(Error::msg("enrol in the course first"));
    };
    mark(lesson, course, &e, me, done, seconds)?;
    let visible: HashSet<String> = ordered_lessons(rid(course), false)?.iter().map(|l| rid(l).to_string()).collect();
    let finished = done_set(rid(course), me)?;
    // Read the enrollment again: another call may have completed it meanwhile.
    let current = enrollment_of(rid(course), me)?.unwrap_or(e);
    let pct = recompute_one(&current, &visible, &finished)?;
    if done {
        events::emit("lesson_completed", &json!({ "course": rid(course), "lesson": rid(lesson), "user": me }))?;
    }
    Ok(json!({ "progress": pct, "completed": pct == 100 }))
}

pub fn complete_lesson(input: IdOnly) -> Result<Value> {
    let (lesson, course, me) = openable(&input.id)?;
    if ASSESSED.contains(&s(&lesson, "kind")) && !assessment_passed(&lesson)? {
        return Err(Error::msg(if s(&lesson, "kind") == "quiz" { "pass the quiz to finish this lesson" } else { "this lesson is finished when the assignment is passed" }));
    }
    finish(&lesson, &course, &me, None, true)
}

/// A player reports how far a video got; at the end the lesson counts as finished (with `prevent_skipping`, only when it was
/// really played through).
pub fn report_watch(input: Watch) -> Result<Value> {
    let (lesson, course, me) = openable(&input.lesson)?;
    watch(&lesson, &course, &me, input.seconds, input.ended)
}

/// The page's player sends the lesson as `id`.
pub fn watch_here(input: WatchHere) -> Result<Value> {
    let (lesson, course, me) = openable(&input.id)?;
    watch(&lesson, &course, &me, input.seconds, input.ended)
}

#[derive(Deserialize)]
pub struct WatchHere {
    id: String,
    #[serde(default)]
    seconds: i64,
    #[serde(default)]
    ended: bool,
}

/// What the lesson page's player needs: where the video is, and where this person got to. A video that is a web address is
/// opened on its own site (the plugin cannot see how far it got); an uploaded video plays here and reports.
pub fn lesson_player(input: IdOnly) -> Result<Value> {
    let (lesson, course, me) = openable(&input.id)?;
    let Some(video) = lesson.get("video").filter(|v| !v.is_null()) else {
        return Ok(json!({ "src": "", "link": s(&lesson, "video_link"), "title": s(&lesson, "title") }));
    };
    let progress = db::find::<Record>("lms_progress").filter("user", me.as_str()).filter("lesson", rid(&lesson)).first()?;
    Ok(json!({
        "src": format!("/api/media/{}", video.get("key").and_then(Value::as_str).unwrap_or_default()),
        "mime": video.get("mime").cloned().unwrap_or(Value::Null),
        "title": s(&lesson, "title"),
        "position": progress.as_ref().map_or(0, |p| int(p, "seconds")),
        "no_skipping": flag(&course, "prevent_skipping"),
        "enrolled": enrollment_of(rid(&course), &me)?.is_some(),
    }))
}

// ---- reviews

#[derive(Deserialize)]
pub struct Rate {
    course: String,
    rating: i64,
    #[serde(default)]
    text: Option<String>,
}

pub fn rate_course(input: Rate) -> Result<Value> {
    let (course, me) = visible_course(&input.course)?;
    if !(1..=5).contains(&input.rating) {
        return Err(Error::msg("the rating is 1 to 5"));
    }
    if s(&course, "status") == "draft" || s(&course, "status") == "review" {
        return Err(Error::msg("this course is not published yet"));
    }
    if flag(&settings()?, "reviews_need_enrollment") && enrollment_of(rid(&course), &me)?.is_none() {
        return Err(Error::msg("enrol in the course to review it"));
    }
    let text = optional("the review", input.text.as_deref().unwrap_or(""), 5000)?;
    let data = json!({ "rating": input.rating, "text": text, "at": now()? });
    match db::find::<Record>("lms_review").filter("course", rid(&course)).filter("user", me.as_str()).first()? {
        Some(r) => {
            db::update::<Record>("lms_review", rid(&r), &data)?;
        }
        None => {
            let mut full = data;
            full["course"] = json!(rid(&course));
            full["user"] = json!(me);
            db::create::<Record>("lms_review", &full)?;
        }
    }
    refresh_counts(rid(&course))?;
    Ok(json!({ "rating": input.rating }))
}

pub fn course_reviews(input: IdOnly) -> Result<Vec<Value>> {
    let (course, _) = visible_course(&input.id)?;
    let people = org_people()?;
    let mut rows: Vec<Record> = db::find("lms_review").filter("course", rid(&course)).limit(500).all()?;
    rows.sort_by_key(|r| std::cmp::Reverse(s(r, "at").to_string()));
    Ok(rows
        .iter()
        .map(|r| json!({ "id": rid(r), "name": name_of(&people, s(r, "user")), "rating": int(r, "rating"), "text": s(r, "text"), "at": s(r, "at").chars().take(10).collect::<String>() }))
        .collect())
}

// ---- for the people who teach

pub fn course_students(input: IdOnly) -> Result<Vec<Value>> {
    let (course, me) = visible_course(&input.id)?;
    if !teaches(&course, &me)? {
        return Err(Error::msg("there is no such course"));
    }
    let people = org_people()?;
    let mut rows: Vec<Record> = db::find("lms_enrollment").filter("course", rid(&course)).limit(5000).all()?;
    rows.retain(|e| text(e, "left_at").is_none());
    rows.sort_by_key(|e| name_of(&people, s(e, "user")).to_lowercase());
    Ok(rows
        .iter()
        .map(|e| {
            json!({ "id": rid(e), "name": name_of(&people, s(e, "user")), "progress": int(e, "progress"), "source": s(e, "source"),
                    "enrolled": s(e, "enrolled_at").chars().take(10).collect::<String>(),
                    "completed": s(e, "completed_at").chars().take(10).collect::<String>() })
        })
        .collect())
}

// ---- the learner's own record, and links to parties

pub fn my_profile(_: Empty) -> Result<Value> {
    let me = me()?;
    let learner = learner_for(&me)?;
    Ok(json!({ "id": rid(&learner), "name_as_printed": s(&learner, "name_as_printed") }))
}

#[derive(Deserialize)]
pub struct Profile {
    name_as_printed: String,
}

pub fn update_profile(input: Profile) -> Result<Value> {
    let me = me()?;
    let learner = learner_for(&me)?;
    let name = clean("the name", &input.name_as_printed, 200)?;
    db::update::<Record>("lms_learner", rid(&learner), &json!({ "name_as_printed": name }))?;
    Ok(json!({ "id": rid(&learner) }))
}

#[derive(Deserialize, Default)]
pub struct LearnerSearch {
    #[serde(default)]
    q: Option<String>,
}

/// Administrators: every learner, with the party and sponsor they are linked to.
pub fn learners(input: LearnerSearch) -> Result<Vec<Value>> {
    require_admin()?;
    let people = org_people()?;
    let mut rows: Vec<Record> = db::find("lms_learner").limit(5000).all()?;
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|l| name_of(&people, s(l, "user")).to_lowercase().contains(&q) || s(l, "name_as_printed").to_lowercase().contains(&q));
    }
    rows.sort_by_key(|l| name_of(&people, s(l, "user")).to_lowercase());
    Ok(rows
        .iter()
        .map(|l| json!({ "id": rid(l), "name": name_of(&people, s(l, "user")), "printed": s(l, "name_as_printed"), "party": s(l, "party"), "sponsor": s(l, "sponsor") }))
        .collect())
}

pub fn learner_form(input: IdOnly) -> Result<Value> {
    require_admin()?;
    let l = db::get::<Record>("lms_learner", key(&input.id))?.ok_or_else(|| Error::msg("there is no such learner"))?;
    let people = org_people()?;
    Ok(json!({ "id": rid(&l), "name": name_of(&people, s(&l, "user")), "name_as_printed": s(&l, "name_as_printed"), "party": s(&l, "party"), "sponsor": s(&l, "sponsor") }))
}

#[derive(Deserialize)]
pub struct SetLearner {
    id: String,
    #[serde(default)]
    name_as_printed: Option<String>,
    #[serde(default)]
    party: Option<String>,
    #[serde(default)]
    sponsor: Option<String>,
}

fn party_link(value: &str) -> Result<Value> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(Value::Null);
    }
    Ok(json!(id_text(&require("party.party", v, "party")?)))
}

#[derive(Deserialize, Default)]
pub struct PartySearch {
    #[serde(default)]
    q: Option<String>,
}

/// Parties to pick from: customers, partners, sponsors.
pub fn list_parties(input: PartySearch) -> Result<Vec<Value>> {
    require_admin()?;
    let mut rows: Vec<Record> = db::find("party.party").limit(500).all()?;
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|p| s(p, "display_name").to_lowercase().contains(&q));
    }
    rows.sort_by_key(|p| s(p, "display_name").to_lowercase());
    Ok(rows.iter().map(|p| json!({ "id": rid(p), "display_name": s(p, "display_name") })).collect())
}

pub fn update_learner(input: SetLearner) -> Result<Value> {
    require_admin()?;
    let l = db::get::<Record>("lms_learner", key(&input.id))?.ok_or_else(|| Error::msg("there is no such learner"))?;
    let mut changes = json!({});
    if let Some(n) = input.name_as_printed {
        changes["name_as_printed"] = json!(clean("the name", &n, 200)?);
    }
    if let Some(p) = input.party {
        changes["party"] = party_link(&p)?;
    }
    if let Some(p) = input.sponsor {
        changes["sponsor"] = party_link(&p)?;
    }
    db::update::<Record>("lms_learner", rid(&l), &changes)?;
    Ok(json!({ "id": rid(&l) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_rounds_down_and_reaches_100_only_when_all_are_done() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(3, 1), 33);
        assert_eq!(percent(3, 2), 66);
        assert_eq!(percent(3, 3), 100);
        assert_eq!(percent(3, 7), 100);
    }

    #[test]
    fn a_player_cannot_jump_ahead() {
        // 15 seconds since the last report at 40 s: at most 40 + 30 + 5.
        assert_eq!(allowed_seconds(40, 500, Some(15)), 75);
        assert_eq!(allowed_seconds(40, 60, Some(15)), 60);
        assert_eq!(allowed_seconds(40, 10, Some(15)), 40, "going back never lowers what was watched");
        assert_eq!(allowed_seconds(0, 500, None), 65, "the first report gets 30 seconds of playing");
    }

    #[test]
    fn a_video_counts_when_most_of_it_was_watched() {
        assert!(watched_enough(500, 10));
        assert!(!watched_enough(100, 10));
        assert!(watched_enough(5, 0));
        assert!(!watched_enough(0, 0));
    }

    #[test]
    fn a_lesson_says_what_it_is_to_the_viewer() {
        let lesson = json!({ "id": "lms_lesson:a", "preview": true });
        let none = HashSet::new();
        assert_eq!(lesson_state(&lesson, false, false, &none, &none), "Preview");
        assert_eq!(lesson_state(&json!({ "id": "a" }), false, false, &none, &none), "Enrol to open");
        let done: HashSet<String> = ["a".to_string()].into();
        assert_eq!(lesson_state(&json!({ "id": "a" }), true, false, &none, &done), "Done");
        let locked: HashSet<String> = ["a".to_string()].into();
        assert_eq!(lesson_state(&json!({ "id": "a" }), true, false, &locked, &none), "Locked");
        assert_eq!(lesson_state(&json!({ "id": "a" }), true, true, &locked, &none), "Open");
    }
}
