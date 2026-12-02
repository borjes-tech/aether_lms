//! A quiz is made for a lesson of kind `quiz` from the questions of its course.

use aether_sdk::prelude::*;

use crate::common::*;

pub fn quiz_for(lesson: &str) -> Result<Option<Record>> {
    db::find::<Record>("lms_quiz").filter("lesson", key(lesson)).first()
}

pub fn quiz_questions_of(quiz: &str) -> Result<Vec<Record>> {
    let mut rows: Vec<Record> = db::find("lms_quiz_question").filter("quiz", key(quiz)).limit(1000).all()?;
    rows.sort_by_key(|r| int(r, "position"));
    Ok(rows)
}

#[derive(Deserialize)]
pub struct SaveQuiz {
    lesson: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    pass_percent: Option<i64>,
    #[serde(default)]
    max_attempts: Option<i64>,
    #[serde(default)]
    minutes: Option<i64>,
    #[serde(default)]
    shuffle: Option<bool>,
    #[serde(default)]
    draw: Option<i64>,
    #[serde(default)]
    scoring: Option<String>,
    #[serde(default)]
    negative: Option<bool>,
    #[serde(default)]
    show_answers: Option<String>,
    #[serde(default)]
    proctor: Option<String>,
    #[serde(default)]
    max_violations: Option<i64>,
    #[serde(default)]
    opens_at: Option<String>,
    #[serde(default)]
    closes_at: Option<String>,
}

fn in_range(label: &str, value: i64, low: i64, high: i64) -> Result<i64> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(Error::msg(format!("{label} is {low} to {high}")))
    }
}

fn one_of(label: &str, value: &str, allowed: &[&str]) -> Result<String> {
    if allowed.contains(&value) {
        Ok(value.to_string())
    } else {
        Err(Error::msg(format!("{label} is {}", allowed.join(", "))))
    }
}

pub fn save_quiz(input: SaveQuiz) -> Result<Value> {
    let c = editable_lesson(&input.lesson, "quiz")?;
    let info = c.lesson.clone().unwrap_or_default();
    let mut changes = json!({});
    if let Some(v) = &input.title {
        changes["title"] = json!(clean("the title", v, 200)?);
    }
    if let Some(v) = input.pass_percent {
        changes["pass_percent"] = json!(in_range("the pass mark", v, 0, 100)?);
    }
    if let Some(v) = input.max_attempts {
        changes["max_attempts"] = json!(in_range("the attempts", v, 0, 100)?);
    }
    if let Some(v) = input.minutes {
        changes["minutes"] = json!(in_range("the minutes", v, 0, 1440)?);
    }
    if let Some(v) = input.shuffle {
        changes["shuffle"] = json!(v);
    }
    if let Some(v) = input.draw {
        changes["draw"] = json!(in_range("the number of questions to ask", v, 0, 500)?);
    }
    if let Some(v) = &input.scoring {
        changes["scoring"] = json!(one_of("the scoring", v, &["all_or_nothing", "partial"])?);
    }
    if let Some(v) = input.negative {
        changes["negative"] = json!(v);
    }
    if let Some(v) = &input.show_answers {
        changes["show_answers"] = json!(one_of("show answers", v, &["never", "after_pass", "after_last"])?);
    }
    if let Some(v) = &input.proctor {
        changes["proctor"] = json!(one_of("the watching", v, &["off", "log", "auto_submit"])?);
    }
    if let Some(v) = input.max_violations {
        changes["max_violations"] = json!(in_range("the leaves allowed", v, 1, 50)?);
    }
    if let Some(v) = &input.opens_at {
        changes["opens_at"] = moment("the opening time", v)?.map_or(Value::Null, |m| json!(m));
    }
    if let Some(v) = &input.closes_at {
        changes["closes_at"] = moment("the closing time", v)?.map_or(Value::Null, |m| json!(m));
    }
    let (opens, closes) = (changes.get("opens_at").and_then(Value::as_str).and_then(at), changes.get("closes_at").and_then(Value::as_str).and_then(at));
    if let (Some(a), Some(b)) = (opens, closes) {
        if b <= a {
            return Err(Error::msg("the quiz must close after it opens"));
        }
    }
    let saved = match quiz_for(&info.id)? {
        Some(q) => db::update::<Record>("lms_quiz", rid(&q), &changes)?.ok_or_else(|| Error::msg("the quiz is gone"))?,
        None => {
            changes["course"] = json!(key(&info.course));
            changes["lesson"] = json!(key(&info.id));
            if changes.get("title").is_none() {
                changes["title"] = json!(info.title);
            }
            db::create::<Record>("lms_quiz", &changes)?
        }
    };
    Ok(json!({ "lesson": key(&info.id), "id": rid(&saved) }))
}

pub fn quiz_form(input: LessonOnly) -> Result<Value> {
    let c = lesson_ctx(&input.lesson)?;
    if !c.teaches {
        return Err(Error::msg("there is no such lesson"));
    }
    let info = c.lesson.unwrap_or_default();
    let q = quiz_for(&info.id)?;
    let g = |f: &str, d: i64| q.as_ref().map_or(d, |q| q.get(f).and_then(Value::as_i64).unwrap_or(d));
    let t = |f: &str, d: &str| q.as_ref().map_or(d.to_string(), |q| s(q, f).to_string());
    Ok(json!({
        "lesson": key(&info.id), "title": q.as_ref().map_or(info.title.clone(), |q| s(q, "title").to_string()),
        "pass_percent": g("pass_percent", 50), "max_attempts": g("max_attempts", 0), "minutes": g("minutes", 0),
        "shuffle": q.as_ref().is_some_and(|q| flag(q, "shuffle")), "draw": g("draw", 0), "scoring": t("scoring", "all_or_nothing"),
        "negative": q.as_ref().is_some_and(|q| flag(q, "negative")), "show_answers": t("show_answers", "never"), "proctor": t("proctor", "off"),
        "max_violations": g("max_violations", 3), "opens_at": t("opens_at", ""), "closes_at": t("closes_at", ""),
    }))
}

pub fn quiz_header(input: LessonOnly) -> Result<Value> {
    let c = lesson_ctx(&input.lesson)?;
    let info = c.lesson.unwrap_or_default();
    let n = match quiz_for(&info.id)? {
        Some(q) => quiz_questions_of(rid(&q))?.len(),
        None => 0,
    };
    Ok(json!({ "title": info.title, "subtitle": format!("{} · {} question(s)", c.title, n) }))
}

// ---- the questions of a quiz

pub fn quiz_question_rows(input: LessonOnly) -> Result<Vec<Value>> {
    let c = lesson_ctx(&input.lesson)?;
    if !c.teaches {
        return Err(Error::msg("there is no such lesson"));
    }
    let info = c.lesson.unwrap_or_default();
    let Some(quiz) = quiz_for(&info.id)? else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for (i, row) in quiz_questions_of(rid(&quiz))?.iter().enumerate() {
        let Some(q) = db::get::<Record>("lms_question", key(s(row, "question")))? else { continue };
        out.push(json!({ "id": rid(row), "number": i + 1, "text": short(s(&q, "text"), 90), "kind": s(&q, "kind"), "marks": int(&q, "marks") }));
    }
    Ok(out)
}

#[derive(Deserialize)]
pub struct AddToQuiz {
    lesson: String,
    question: String,
}

pub fn add_quiz_question(input: AddToQuiz) -> Result<Value> {
    let c = editable_lesson(&input.lesson, "quiz")?;
    let info = c.lesson.clone().unwrap_or_default();
    let quiz = match quiz_for(&info.id)? {
        Some(q) => q,
        None => {
            save_quiz(SaveQuiz { lesson: input.lesson.clone(), title: None, pass_percent: None, max_attempts: None, minutes: None, shuffle: None, draw: None, scoring: None, negative: None, show_answers: None, proctor: None, max_violations: None, opens_at: None, closes_at: None })?;
            quiz_for(&info.id)?.ok_or_else(|| Error::msg("could not make the quiz"))?
        }
    };
    let q = db::get::<Record>("lms_question", key(&input.question))?.ok_or_else(|| Error::msg("there is no such question"))?;
    if !same(s(&q, "course"), &info.course) {
        return Err(Error::msg("that question belongs to another course"));
    }
    if db::find::<Record>("lms_quiz_question").filter("quiz", rid(&quiz)).filter("question", rid(&q)).first()?.is_some() {
        return Err(Error::msg("the question is in the quiz already"));
    }
    let next = quiz_questions_of(rid(&quiz))?.iter().map(|r| int(r, "position") + 1).max().unwrap_or(0);
    let row = db::create::<Record>("lms_quiz_question", &json!({ "quiz": rid(&quiz), "question": rid(&q), "position": next }))?;
    Ok(json!({ "id": rid(&row) }))
}

fn row_for(id: &str) -> Result<(Record, Record)> {
    let row = db::get::<Record>("lms_quiz_question", key(id))?.ok_or_else(|| Error::msg("there is no such question in the quiz"))?;
    let quiz = db::get::<Record>("lms_quiz", key(s(&row, "quiz")))?.ok_or_else(|| Error::msg("there is no such quiz"))?;
    let c = course_ctx(s(&quiz, "course"))?;
    if !c.can_edit {
        return Err(Error::msg("only the author of the course can change the quiz"));
    }
    Ok((row, quiz))
}

pub fn remove_quiz_question(input: IdOnly) -> Result<Value> {
    let (row, _) = row_for(&input.id)?;
    db::delete::<Record>("lms_quiz_question", rid(&row))?;
    Ok(json!({ "deleted": true }))
}

pub fn move_quiz_question(id: &str, by: i64) -> Result<Value> {
    let (row, quiz) = row_for(id)?;
    let rows: Vec<Record> = quiz_questions_of(rid(&quiz))?;
    let at = rows.iter().position(|r| rid(r) == rid(&row)).unwrap_or(0) as i64;
    let to = at + by;
    if to < 0 || to >= rows.len() as i64 {
        return Ok(json!({ "moved": false }));
    }
    // Write the whole order again, with the two swapped, so equal positions never confuse it.
    let mut order: Vec<&Record> = rows.iter().collect();
    order.swap(at as usize, to as usize);
    for (i, r) in order.iter().enumerate() {
        if int(r, "position") != i as i64 {
            db::update::<Record>("lms_quiz_question", rid(r), &json!({ "position": i }))?;
        }
    }
    Ok(json!({ "moved": true }))
}

/// Bank questions of the lesson's course that are not in the quiz yet, to pick from.
pub fn question_choices(input: LessonOnly) -> Result<Vec<Value>> {
    let c = lesson_ctx(&input.lesson)?;
    if !c.teaches {
        return Err(Error::msg("there is no such lesson"));
    }
    let info = c.lesson.unwrap_or_default();
    let taken: Vec<String> = match quiz_for(&info.id)? {
        Some(q) => quiz_questions_of(rid(&q))?.iter().map(|r| key(s(r, "question")).to_string()).collect(),
        None => Vec::new(),
    };
    let rows: Vec<Record> = db::find("lms_question").filter("course", key(&info.course)).limit(2000).all()?;
    Ok(rows
        .iter()
        .filter(|r| !taken.iter().any(|t| t == rid(r)))
        .map(|r| json!({ "id": rid(r), "name": format!("{} ({}, {} marks)", short(s(r, "text"), 70), s(r, "kind"), int(r, "marks")) }))
        .collect())
}

// ---- results

/// How the quiz went: attempts, the average, the pass rate, and the questions most often answered wrongly.
pub fn quiz_stats(input: LessonOnly) -> Result<Value> {
    teaching_lesson(&input.lesson)?;
    let Some(quiz) = quiz_for(&input.lesson)? else { return Ok(json!({ "report": "No quiz has been made for this lesson yet." })) };
    let attempts: Vec<Record> = db::find::<Record>("lms_attempt").filter("quiz", rid(&quiz)).limit(20000).all()?;
    let done: Vec<&Record> = attempts.iter().filter(|a| s(a, "status") == "graded").collect();
    let learners: std::collections::HashSet<&str> = attempts.iter().map(|a| key(s(a, "user"))).collect();
    let passed = done.iter().filter(|a| flag(a, "passed")).count();
    let average = if done.is_empty() { 0.0 } else { done.iter().map(|a| int(a, "percent") as f64).sum::<f64>() / done.len() as f64 };
    let mut report = format!(
        "**{}** attempt(s) by **{}** learner(s). Marked: **{}**. Passed: **{}** ({}%). Average score: **{:.0}%**.\n\n",
        attempts.len(), learners.len(), done.len(), passed,
        if done.is_empty() { 0 } else { passed * 100 / done.len() }, average
    );
    // The hardest questions: the share answered wrongly or left blank, over the graded attempts.
    let mut per: std::collections::HashMap<String, (String, usize, usize)> = std::collections::HashMap::new();
    for a in &done {
        let rows: Vec<Record> = db::find("lms_answer").filter("attempt", rid(a)).limit(1000).all()?;
        for r in rows {
            if s(&r, "result") == "pending" || s(&r, "kind") == "open" {
                continue;
            }
            let e = per.entry(key(s(&r, "question")).to_string()).or_insert((short(s(&r, "text"), 80), 0, 0));
            e.1 += 1;
            if s(&r, "result") == "wrong" || s(&r, "result") == "blank" {
                e.2 += 1;
            }
        }
    }
    let mut hard: Vec<(String, usize, usize)> = per.into_values().collect();
    hard.sort_by(|a, b| (b.2 * 1000 / b.1.max(1)).cmp(&(a.2 * 1000 / a.1.max(1))));
    if !hard.is_empty() {
        report.push_str("Hardest questions (share answered wrong or left blank):\n\n");
        for (text, asked, wrong) in hard.iter().take(10) {
            report.push_str(&format!("- {}: **{}%** of {}\n", text, wrong * 100 / asked.max(&1), asked));
        }
    }
    Ok(json!({ "report": report }))
}

/// Every attempt at the quiz, newest first, for the teachers.
pub fn quiz_attempts(input: LessonOnly) -> Result<Vec<Value>> {
    teaching_lesson(&input.lesson)?;
    let Some(quiz) = quiz_for(&input.lesson)? else { return Ok(Vec::new()) };
    let people = org_people()?;
    let mut rows: Vec<Record> = db::find("lms_attempt").filter("quiz", rid(&quiz)).limit(5000).all()?;
    rows.sort_by(|a, b| s(b, "started_at").cmp(s(a, "started_at")));
    Ok(rows
        .iter()
        .map(|a| {
            json!({
                "id": rid(a), "learner": name_of(&people, s(a, "user")), "number": int(a, "number"), "started_at": s(a, "started_at"),
                "status": s(a, "status"), "percent": if s(a, "status") == "graded" { json!(int(a, "percent")) } else { Value::Null },
                "violations": int(a, "violations"),
            })
        })
        .collect())
}
