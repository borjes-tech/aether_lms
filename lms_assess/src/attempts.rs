//! A learner takes a quiz: start, answer, hand in, and see the result.
//!
//! The server holds the clock and the key. The page is only told the question, its options and the seconds left;
//! an answer is judged when the attempt is handed in, from the copy of the question made when it started.

use aether_sdk::prelude::*;
use serde_json::Map;

use crate::common::*;
use crate::quizzes::{quiz_for, quiz_questions_of};
use crate::score::{self, How, Opt};

/// Seconds after the deadline in which answers are still taken, for the browser's last send and slow networks.
const GRACE: i64 = 20;

#[derive(Deserialize)]
pub struct AttemptOnly {
    pub attempt: String,
}

fn attempt_row(id: &str) -> Result<Record> {
    db::get::<Record>("lms_attempt", key(id))?.ok_or_else(|| Error::msg("there is no such attempt"))
}

/// An attempt that belongs to the caller.
fn own_attempt(id: &str) -> Result<Record> {
    let a = attempt_row(id)?;
    if !same(s(&a, "user"), &me()?) {
        return Err(Error::msg("there is no such attempt"));
    }
    Ok(a)
}

fn answers_of(attempt: &str) -> Result<Vec<Record>> {
    let mut rows: Vec<Record> = db::find("lms_answer").filter("attempt", key(attempt)).limit(1000).all()?;
    rows.sort_by_key(|r| int(r, "position"));
    Ok(rows)
}

fn expired(a: &Record, now: &str, grace: i64) -> bool {
    let due = s(a, "due_at");
    !due.is_empty() && seconds_between(due, now).is_some_and(|late| late > grace)
}

fn window(quiz: &Record, now: &str) -> Option<String> {
    let (opens, closes) = (s(quiz, "opens_at"), s(quiz, "closes_at"));
    if !opens.is_empty() && seconds_between(now, opens).is_some_and(|d| d > 0) {
        return Some(format!("This quiz opens on {opens}."));
    }
    if !closes.is_empty() && seconds_between(closes, now).is_some_and(|d| d > 0) {
        return Some(format!("This quiz closed on {closes}."));
    }
    None
}

fn attempts_of(quiz: &str, user: &str) -> Result<Vec<Record>> {
    let mut rows: Vec<Record> = db::find("lms_attempt").filter("quiz", key(quiz)).filter("user", key(user)).limit(500).all()?;
    rows.sort_by_key(|r| int(r, "number"));
    Ok(rows)
}

// ---- before: the intro and starting

pub fn quiz_intro(input: LessonOnly) -> Result<Value> {
    let c = lesson_ctx(&input.lesson)?;
    let info = c.lesson.clone().ok_or_else(|| Error::msg("there is no such lesson"))?;
    if info.kind != "quiz" {
        return Err(Error::msg("this lesson is not a quiz"));
    }
    let Some(quiz) = quiz_for(&info.id)? else {
        return Ok(json!({ "title": info.title, "course": key(&info.course), "summary": "This quiz has not been set up yet.", "can_start": false, "running": "" }));
    };
    let count = quiz_questions_of(rid(&quiz))?.len();
    let asked = match int(&quiz, "draw") {
        d if d > 0 && (d as usize) < count => d as usize,
        _ => count,
    };
    let mut lines = vec![format!("**{asked}** question(s) · pass mark **{}%**", int(&quiz, "pass_percent"))];
    if int(&quiz, "minutes") > 0 {
        lines.push(format!("Time limit: **{} minutes**. The clock starts when you begin and does not stop.", int(&quiz, "minutes")));
    }
    let max = int(&quiz, "max_attempts");
    lines.push(if max > 0 { format!("Attempts allowed: **{max}**") } else { "Attempts allowed: as many as you need".to_string() });
    if flag(&quiz, "negative") {
        lines.push("A wrong answer takes a quarter of its marks off.".to_string());
    }
    if s(&quiz, "proctor") != "off" {
        lines.push(format!(
            "Leaving this tab during the quiz is recorded{}.",
            if s(&quiz, "proctor") == "auto_submit" { format!(" and after {} leaves the quiz is handed in", int(&quiz, "max_violations")) } else { String::new() }
        ));
    }
    let user = me()?;
    let past = attempts_of(rid(&quiz), &user)?;
    let running = past.iter().find(|a| s(a, "status") == "running").map(|a| rid(a).to_string()).unwrap_or_default();
    let best = past.iter().filter(|a| s(a, "status") != "running").map(|a| int(a, "percent")).max();
    if let Some(b) = best {
        lines.push(format!("Your best score so far: **{b}%** in {} attempt(s).", past.iter().filter(|a| s(a, "status") != "running").count()));
    }
    let now = now()?;
    let blocked = window(&quiz, &now);
    let used_up = max > 0 && past.len() as i64 >= max && running.is_empty();
    if let Some(w) = &blocked {
        lines.push(w.clone());
    } else if used_up {
        lines.push("You have used all your attempts.".to_string());
    }
    Ok(json!({
        "title": info.title, "course": key(&info.course), "lesson": key(&info.id),
        "summary": lines.join("\n\n"),
        "can_start": c.enrolled && count > 0 && blocked.is_none() && (!used_up || !running.is_empty()),
        "running": running,
    }))
}

pub fn my_attempts(input: LessonOnly) -> Result<Vec<Value>> {
    let c = lesson_ctx(&input.lesson)?;
    let info = c.lesson.ok_or_else(|| Error::msg("there is no such lesson"))?;
    let Some(quiz) = quiz_for(&info.id)? else { return Ok(Vec::new()) };
    Ok(attempts_of(rid(&quiz), &me()?)?
        .iter()
        .map(|a| {
            json!({
                "id": rid(a), "number": int(a, "number"), "started_at": s(a, "started_at"), "status": s(a, "status"),
                "percent": if s(a, "status") == "running" { Value::Null } else { json!(int(a, "percent")) },
                "passed": flag(a, "passed"),
            })
        })
        .collect())
}

pub fn start_attempt(input: LessonOnly) -> Result<Value> {
    let c = lesson_ctx(&input.lesson)?;
    let info = c.lesson.clone().ok_or_else(|| Error::msg("there is no such lesson"))?;
    if info.kind != "quiz" {
        return Err(Error::msg("this lesson is not a quiz"));
    }
    if !c.enrolled {
        return Err(Error::msg("enrol in the course to take its quiz"));
    }
    let quiz = quiz_for(&info.id)?.ok_or_else(|| Error::msg("this quiz has not been set up yet"))?;
    let user = me()?;
    let now = now()?;
    let past = attempts_of(rid(&quiz), &user)?;
    // Two tabs, or a double click: the attempt that is running is the one to carry on with.
    if let Some(a) = past.iter().find(|a| s(a, "status") == "running") {
        if !expired(a, &now, GRACE) {
            return Ok(json!({ "attempt": rid(a), "lesson": key(&info.id) }));
        }
        finalize(rid(a))?;
    }
    if let Some(w) = window(&quiz, &now) {
        return Err(Error::msg(w));
    }
    let max = int(&quiz, "max_attempts");
    let number = past.iter().map(|a| int(a, "number")).max().unwrap_or(0) + 1;
    if max > 0 && number > max {
        return Err(Error::msg("you have used all your attempts"));
    }
    let rows = quiz_questions_of(rid(&quiz))?;
    if rows.is_empty() {
        return Err(Error::msg("this quiz has no questions yet"));
    }
    let seed = score::seed_of(&format!("{user}{}{number}{now}", rid(&quiz)));
    let chosen = score::pick(rows.len(), int(&quiz, "draw").max(0) as usize, flag(&quiz, "shuffle"), seed);
    let minutes = int(&quiz, "minutes");
    let due = if minutes > 0 { json!(plus_seconds(&now, minutes * 60)?) } else { Value::Null };
    let attempt = match db::create::<Record>(
        "lms_attempt",
        &json!({
            "quiz": rid(&quiz), "course": key(&info.course), "lesson": key(&info.id), "user": key(&user), "number": number,
            "started_at": now, "due_at": due, "status": "running", "pass_percent": int(&quiz, "pass_percent"),
            "show_answers": s(&quiz, "show_answers"), "last_attempt": max > 0 && number >= max,
        }),
    ) {
        Ok(a) => a,
        // The unique number was taken by the other tab a moment ago: use its attempt.
        Err(e) => {
            return match attempts_of(rid(&quiz), &user)?.into_iter().find(|a| s(a, "status") == "running") {
                Some(a) => Ok(json!({ "attempt": rid(&a), "lesson": key(&info.id) })),
                None => Err(e),
            };
        }
    };
    let mut out_of = 0.0;
    for (position, index) in chosen.iter().enumerate() {
        let row = &rows[*index];
        let Some(q) = db::get::<Record>("lms_question", key(s(row, "question")))? else { continue };
        let marks = int(&q, "marks").max(1) as f64;
        out_of += marks;
        db::create::<Record>(
            "lms_answer",
            &json!({
                "attempt": rid(&attempt), "question": rid(&q), "position": position, "text": s(&q, "text"), "kind": s(&q, "kind"),
                "options": q["options"], "accepted": q["accepted"], "out_of": marks, "result": "pending",
            }),
        )?;
    }
    db::update::<Record>("lms_attempt", rid(&attempt), &json!({ "out_of": out_of }))?;
    Ok(json!({ "attempt": rid(&attempt), "lesson": key(&info.id) }))
}

// ---- during

/// The questions for the attempt page. The key is never in it.
pub fn attempt_questionnaire(input: AttemptOnly) -> Result<Value> {
    let a = own_attempt(&input.attempt)?;
    let now = now()?;
    if s(&a, "status") == "running" && expired(&a, &now, GRACE) {
        finalize(rid(&a))?;
        return Ok(json!({ "questions": [], "locked": "The time for this attempt ran out, and your answers were handed in." }));
    }
    if s(&a, "status") != "running" {
        return Ok(json!({ "questions": [], "locked": "This attempt was handed in." }));
    }
    let mut questions = Vec::new();
    let mut saved = Map::new();
    for r in answers_of(rid(&a))? {
        let kind = match s(&r, "kind") {
            "single" => "choice",
            "multiple" => "multi",
            "short" => "text",
            _ => "long",
        };
        let options: Vec<String> = r["options"].as_array().map(|l| l.iter().filter_map(|o| o["text"].as_str().map(String::from)).collect()).unwrap_or_default();
        let help = if kind == "multi" { "Choose every answer that is right." } else { "" };
        questions.push(json!({ "id": rid(&r), "label": s(&r, "text"), "kind": kind, "required": false, "help": help, "options": options, "points": num(&r, "out_of") }));
        if !r["given"].is_null() {
            saved.insert(rid(&r).to_string(), r["given"].clone());
        }
    }
    let left = if s(&a, "due_at").is_empty() { Value::Null } else { json!(seconds_between(&now, s(&a, "due_at")).unwrap_or(0).max(0)) };
    Ok(json!({ "questions": questions, "locked": null, "intro": "", "seconds_left": left, "saved": saved, "thanks": "Handed in." }))
}

/// Only options that exist in the question are kept, so nothing odd is stored.
fn tidy(kind: &str, options: &Value, given: &Value) -> Value {
    let known = |t: &str| options.as_array().is_some_and(|l| l.iter().any(|o| o["text"].as_str() == Some(t)));
    match (kind, given) {
        ("single", Value::String(t)) if known(t) => json!(t),
        ("multiple", Value::Array(list)) => Value::Array(list.iter().filter_map(Value::as_str).filter(|t| known(t)).map(|t| json!(t)).collect()),
        ("short", Value::String(t)) => json!(t.chars().take(300).collect::<String>()),
        ("open", Value::String(t)) => json!(t.chars().take(20000).collect::<String>()),
        _ => Value::Null,
    }
}

fn store(a: &Record, answer_id: &str, given: &Value) -> Result<()> {
    let Some(r) = db::get::<Record>("lms_answer", key(answer_id))? else { return Ok(()) };
    if !same(s(&r, "attempt"), rid(a)) {
        return Err(Error::msg("that question is not in this attempt"));
    }
    let value = tidy(s(&r, "kind"), &r["options"], given);
    db::update::<Record>("lms_answer", rid(&r), &json!({ "given": value }))?;
    Ok(())
}

#[derive(Deserialize)]
pub struct SaveAnswer {
    attempt: String,
    question: String,
    #[serde(default)]
    answer: Value,
}

pub fn save_answer(input: SaveAnswer) -> Result<Value> {
    let a = own_attempt(&input.attempt)?;
    if s(&a, "status") != "running" || expired(&a, &now()?, GRACE) {
        return Err(Error::msg("this attempt is over"));
    }
    store(&a, &input.question, &input.answer)?;
    Ok(json!({ "saved": true }))
}

#[derive(Deserialize)]
pub struct Submit {
    attempt: String,
    #[serde(default)]
    answers: Map<String, Value>,
}

pub fn submit_attempt(input: Submit) -> Result<Value> {
    let a = own_attempt(&input.attempt)?;
    let lesson = key(s(&a, "lesson")).to_string();
    if s(&a, "status") == "running" {
        // Answers sent after the deadline and its grace are dropped; what was saved on the way still counts.
        if !expired(&a, &now()?, GRACE) {
            for (question, given) in &input.answers {
                store(&a, question, given)?;
            }
        }
        finalize(rid(&a))?;
    }
    Ok(json!({ "attempt": rid(&a), "lesson": lesson }))
}

#[derive(Deserialize)]
pub struct Violation {
    attempt: String,
    #[serde(default)]
    kind: Option<String>,
}

pub fn report_violation(input: Violation) -> Result<Value> {
    let a = own_attempt(&input.attempt)?;
    if s(&a, "status") != "running" {
        return Ok(json!({ "violations": int(&a, "violations") }));
    }
    let quiz = db::get::<Record>("lms_quiz", key(s(&a, "quiz")))?.ok_or_else(|| Error::msg("there is no such quiz"))?;
    if s(&quiz, "proctor") == "off" {
        return Ok(json!({ "violations": 0 }));
    }
    let kind = match input.kind.as_deref() {
        Some(k @ ("left_tab" | "left_window" | "paste")) => k,
        _ => "left_tab",
    };
    db::create::<Record>("lms_violation", &json!({ "attempt": rid(&a), "kind": kind, "at": now()? }))?;
    let count = int(&a, "violations") + 1;
    db::update::<Record>("lms_attempt", rid(&a), &json!({ "violations": count }))?;
    let over = s(&quiz, "proctor") == "auto_submit" && count > int(&quiz, "max_violations");
    if over {
        finalize(rid(&a))?;
    }
    Ok(json!({ "violations": count, "handed_in": over }))
}

// ---- after

/// Judges what can be judged by the machine and closes the attempt. Safe to call twice.
pub fn finalize(attempt: &str) -> Result<Value> {
    let a = attempt_row(attempt)?;
    if s(&a, "status") != "running" {
        return Ok(json!({ "status": s(&a, "status") }));
    }
    let quiz = db::get::<Record>("lms_quiz", key(s(&a, "quiz")))?;
    let how = How::parse(quiz.as_ref().map_or("", |q| s(q, "scoring")));
    let negative = quiz.as_ref().is_some_and(|q| flag(q, "negative"));
    let mut parts = Vec::new();
    let mut pending = false;
    for r in answers_of(rid(&a))? {
        let options: Vec<Opt> = r["options"].as_array().map(|l| l.iter().map(|o| Opt { text: o["text"].as_str().unwrap_or_default().to_string(), correct: o["correct"].as_bool().unwrap_or(false) }).collect()).unwrap_or_default();
        let accepted: Vec<String> = r["accepted"].as_array().map(|l| l.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default();
        let given = &r["given"];
        let out_of = num(&r, "out_of");
        if s(&r, "kind") == "open" {
            let blank = given.as_str().is_none_or(|t| t.trim().is_empty());
            if blank {
                db::update::<Record>("lms_answer", rid(&r), &json!({ "result": "blank", "marks": 0 }))?;
            } else {
                pending = true;
            }
            continue;
        }
        let judged = match s(&r, "kind") {
            "single" => score::single(&options, given.as_str().unwrap_or_default()),
            "multiple" => score::multiple(&options, &given.as_array().map(|l| l.iter().filter_map(Value::as_str).map(String::from).collect::<Vec<_>>()).unwrap_or_default(), how),
            _ => score::short_answer(&accepted, given.as_str().unwrap_or_default()),
        };
        let earned = score::marks(judged, out_of, negative);
        parts.push(earned);
        db::update::<Record>("lms_answer", rid(&r), &json!({ "result": judged.result, "marks": earned }))?;
    }
    let now = now()?;
    db::update::<Record>("lms_attempt", rid(&a), &json!({ "submitted_at": now, "status": "running" }))?;
    let status = if pending { "needs_marking" } else { "graded" };
    db::update::<Record>("lms_attempt", rid(&a), &json!({ "status": status }))?;
    events::emit("attempt_submitted", &json!({ "attempt": rid(&a), "course": key(s(&a, "course")), "lesson": key(s(&a, "lesson")), "user": s(&a, "user"), "needs_marking": pending }))?;
    if !pending {
        tally(rid(&a))?;
    }
    Ok(json!({ "status": status }))
}

/// Adds up a closed attempt whose answers are all judged, and tells the course when it was passed.
pub fn tally(attempt: &str) -> Result<()> {
    let a = attempt_row(attempt)?;
    let rows = answers_of(rid(&a))?;
    let parts: Vec<f64> = rows.iter().map(|r| num(r, "marks")).collect();
    let (out_of, got) = (rows.iter().map(|r| num(r, "out_of")).sum::<f64>(), score::total(&parts));
    let percent = score::percent(got, out_of);
    let passed = score::passed(percent, int(&a, "pass_percent"));
    db::update::<Record>("lms_attempt", rid(&a), &json!({ "status": "graded", "score": got, "out_of": out_of, "percent": percent, "passed": passed }))?;
    events::emit("attempt_graded", &json!({ "attempt": rid(&a), "course": key(s(&a, "course")), "lesson": key(s(&a, "lesson")), "user": s(&a, "user"), "percent": percent, "passed": passed }))?;
    // Only the learner's own call can finish the lesson for them; a sweep leaves it to the next time they open it.
    if passed && !is_system()? && same(s(&a, "user"), &me()?) {
        let _ = aether_sdk::plugins::call::<Value>("lms", "complete_lesson", &json!({ "id": key(s(&a, "lesson")) }));
    }
    Ok(())
}

/// Closes attempts whose time ran out while no one was looking.
pub fn attempt_sweep(_input: Value) -> Result<Value> {
    let now = now()?;
    let running: Vec<Record> = db::find("lms_attempt").filter("status", "running").limit(500).all()?;
    let mut closed = 0;
    for a in running.iter().filter(|a| expired(a, &now, GRACE)) {
        finalize(rid(a))?;
        closed += 1;
    }
    Ok(json!({ "closed": closed }))
}

/// Asked by the course: has the caller passed this lesson's quiz or assignment?
pub fn lesson_passed(input: LessonOnly) -> Result<bool> {
    let user = me()?;
    let lesson = key(&input.lesson);
    if let Some(quiz) = quiz_for(lesson)? {
        return Ok(attempts_of(rid(&quiz), &user)?.iter().any(|a| s(a, "status") == "graded" && flag(a, "passed")));
    }
    if let Some(work) = db::find::<Record>("lms_assignment").filter("lesson", lesson).first()? {
        let mine = db::find::<Record>("lms_submission").filter("assignment", rid(&work)).filter("user", key(&user)).first()?;
        return Ok(mine.is_some_and(|m| if flag(&work, "graded") { s(&m, "status") == "pass" } else { true }));
    }
    Ok(false)
}

fn shows_key(a: &Record) -> bool {
    match s(a, "show_answers") {
        "after_pass" => flag(a, "passed"),
        "after_last" => flag(a, "passed") || flag(a, "last_attempt"),
        _ => false,
    }
}

/// The result of an attempt for its owner, or for the staff of the course.
pub fn review_attempt(input: AttemptOnly) -> Result<Value> {
    let a = attempt_row(&input.attempt)?;
    let user = me()?;
    let own = same(s(&a, "user"), &user);
    let staff = !own && course_ctx(s(&a, "course"))?.teaches;
    if !own && !staff {
        return Err(Error::msg("there is no such attempt"));
    }
    let info = lesson_ctx(s(&a, "lesson")).ok().and_then(|c| c.lesson).unwrap_or_default();
    let status = s(&a, "status");
    if status == "running" {
        return Ok(json!({ "title": info.title, "lesson": key(s(&a, "lesson")), "report": "This attempt is still running.", "running": true }));
    }
    let mut text = String::new();
    if status == "needs_marking" {
        text.push_str("Handed in. Some answers are marked by a person, so the score is not final yet.\n\n");
    } else {
        text.push_str(&format!(
            "Score: **{}%** ({} of {} marks) · {}\n\n",
            int(&a, "percent"), num(&a, "score"), num(&a, "out_of"), if flag(&a, "passed") { "**passed**" } else { "not passed" }
        ));
    }
    let show = staff || shows_key(&a);
    if staff && int(&a, "violations") > 0 {
        text.push_str(&format!("Left the tab **{}** time(s).\n\n", int(&a, "violations")));
    }
    for (i, r) in answers_of(rid(&a))?.iter().enumerate() {
        let given = match &r["given"] {
            Value::String(t) => t.clone(),
            Value::Array(l) => l.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
            _ => String::new(),
        };
        text.push_str(&format!("**{}. {}**\n\n", i + 1, s(r, "text")));
        text.push_str(&format!("Your answer: {}\n\n", if given.is_empty() { "_none_" } else { &given }));
        if show && s(r, "result") != "pending" {
            text.push_str(&format!("{} · {} of {} marks\n\n", s(r, "result"), num(r, "marks"), num(r, "out_of")));
        }
        if show {
            let right: Vec<&str> = r["options"].as_array().map(|l| l.iter().filter(|o| o["correct"].as_bool().unwrap_or(false)).filter_map(|o| o["text"].as_str()).collect()).unwrap_or_default();
            if !right.is_empty() {
                text.push_str(&format!("Right: {}\n\n", right.join(", ")));
            }
            if let Some(list) = r["accepted"].as_array().filter(|l| !l.is_empty()) {
                text.push_str(&format!("Accepted: {}\n\n", list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")));
            }
            for o in r["options"].as_array().into_iter().flatten() {
                if let Some(why) = o["why"].as_str().filter(|w| !w.is_empty()) {
                    text.push_str(&format!("- {}: {}\n", o["text"].as_str().unwrap_or_default(), why));
                }
            }
            text.push('\n');
        }
        if let Some(c) = text_of(r, "comment") {
            text.push_str(&format!("> {c}\n\n"));
        }
    }
    let lesson = key(s(&a, "lesson"));
    text.push_str(&format!("[Back to the lesson](/learning/l/{lesson})"));
    if own && !flag(&a, "last_attempt") && !flag(&a, "passed") && status != "needs_marking" {
        text.push_str(&format!(" · [Try again](/assess/quiz/{lesson})"));
    }
    Ok(json!({ "title": info.title, "lesson": lesson, "report": text, "running": false, "again": own && !flag(&a, "last_attempt") && !flag(&a, "passed") }))
}

fn text_of<'a>(r: &'a Record, field: &str) -> Option<&'a str> {
    Some(s(r, field)).filter(|t| !t.is_empty())
}
