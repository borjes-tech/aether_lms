//! The bank of questions of a course.

use aether_sdk::prelude::*;

use crate::common::*;

pub const KINDS: &[&str] = &["single", "multiple", "short", "open"];
const MAX_OPTIONS: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub text: String,
    pub correct: bool,
    pub why: String,
}

/// Options written one to a line: `* Paris | the capital` marks Paris right and gives the reason it is.
pub fn parse_options(text: &str) -> Result<Vec<Choice>> {
    let mut out: Vec<Choice> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (correct, rest) = match line.strip_prefix('*') {
            Some(rest) => (true, rest.trim()),
            None => (false, line),
        };
        let (answer, why) = rest.split_once('|').map_or((rest, ""), |(a, w)| (a.trim(), w.trim()));
        if answer.is_empty() {
            return Err(Error::msg("an option has no words"));
        }
        if answer.chars().count() > 300 {
            return Err(Error::msg("an option is at most 300 characters"));
        }
        if out.iter().any(|c| c.text.to_lowercase() == answer.to_lowercase()) {
            return Err(Error::msg(format!("the option “{answer}” is written twice")));
        }
        out.push(Choice { text: answer.to_string(), correct, why: why.to_string() });
    }
    if out.len() > MAX_OPTIONS {
        return Err(Error::msg(format!("a question has at most {MAX_OPTIONS} options")));
    }
    Ok(out)
}

pub fn options_text(options: &Value) -> String {
    options
        .as_array()
        .map(|list| {
            list.iter()
                .map(|o| {
                    let mark = if o.get("correct").and_then(Value::as_bool).unwrap_or(false) { "* " } else { "" };
                    let why = o.get("why").and_then(Value::as_str).filter(|w| !w.is_empty()).map(|w| format!(" | {w}")).unwrap_or_default();
                    format!("{mark}{}{why}", o.get("text").and_then(Value::as_str).unwrap_or_default())
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

pub fn accepted_list(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !out.iter().any(|a| crate::score::normal(a) == crate::score::normal(line)) {
            out.push(line.chars().take(300).collect());
        }
    }
    out
}

/// Checks a question's shape for its kind.
pub fn check_shape(kind: &str, options: &[Choice], accepted: &[String]) -> Result<()> {
    let right = options.iter().filter(|o| o.correct).count();
    match kind {
        "single" => {
            if options.len() < 2 {
                return Err(Error::msg("a question with one answer needs at least two options"));
            }
            if right != 1 {
                return Err(Error::msg("mark exactly one option as right with a * at the start of its line"));
            }
        }
        "multiple" => {
            if options.len() < 2 {
                return Err(Error::msg("a question with several answers needs at least two options"));
            }
            if right == 0 {
                return Err(Error::msg("mark at least one option as right with a * at the start of its line"));
            }
        }
        "short" => {
            if accepted.is_empty() {
                return Err(Error::msg("write at least one answer that counts as right"));
            }
        }
        _ => {}
    }
    Ok(())
}

fn question_for(id: &str) -> Result<Record> {
    db::get::<Record>("lms_question", key(id))?.ok_or_else(|| Error::msg("there is no such question"))
}

fn editable(question: &Record) -> Result<Context> {
    let c = course_ctx(s(question, "course"))?;
    if !c.can_edit {
        return Err(Error::msg("only the author of the course can change its questions"));
    }
    Ok(c)
}

#[derive(Deserialize)]
pub struct SaveQuestion {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    course: Option<String>,
    text: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    options_text: Option<String>,
    #[serde(default)]
    accepted_text: Option<String>,
    #[serde(default)]
    marks: Option<i64>,
    #[serde(default)]
    topic: Option<String>,
}

pub fn save_question(input: SaveQuestion) -> Result<Value> {
    let existing = match input.id.as_deref().filter(|i| !i.trim().is_empty()) {
        Some(id) => Some(question_for(id)?),
        None => None,
    };
    let course = match (&existing, &input.course) {
        (Some(q), _) => key(s(q, "course")).to_string(),
        (None, Some(c)) if !c.trim().is_empty() => key(c).to_string(),
        _ => return Err(Error::msg("say which course the question is for")),
    };
    let c = course_ctx(&course)?;
    if !c.can_edit {
        return Err(Error::msg("only the author of the course can add questions"));
    }
    let text = clean("the question", &input.text, 5000)?;
    let kind = input.kind.unwrap_or_else(|| existing.as_ref().map_or("single".to_string(), |q| s(q, "kind").to_string()));
    if !KINDS.contains(&kind.as_str()) {
        return Err(Error::msg("the kind is single, multiple, short or open"));
    }
    let options = if matches!(kind.as_str(), "single" | "multiple") {
        parse_options(&input.options_text.unwrap_or_else(|| existing.as_ref().map(|q| options_text(&q["options"])).unwrap_or_default()))?
    } else {
        Vec::new()
    };
    let accepted = if kind == "short" {
        accepted_list(&input.accepted_text.unwrap_or_else(|| {
            existing.as_ref().and_then(|q| q["accepted"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"))).unwrap_or_default()
        }))
    } else {
        Vec::new()
    };
    check_shape(&kind, &options, &accepted)?;
    let marks = input.marks.unwrap_or_else(|| existing.as_ref().map_or(1, |q| int(q, "marks")));
    if !(1..=100).contains(&marks) {
        return Err(Error::msg("a question is worth 1 to 100 marks"));
    }
    let data = json!({
        "text": text, "kind": kind, "marks": marks,
        "options": options.iter().map(|o| json!({ "text": o.text, "correct": o.correct, "why": o.why })).collect::<Vec<_>>(),
        "accepted": accepted,
        "topic": optional("the topic", input.topic.as_deref().unwrap_or_else(|| existing.as_ref().map_or("", |q| s(q, "topic"))), 120)?,
    });
    let saved = match existing {
        Some(q) => db::update::<Record>("lms_question", rid(&q), &data)?.ok_or_else(|| Error::msg("the question is gone"))?,
        None => {
            let mut full = data;
            full["course"] = json!(course);
            full["owner"] = json!(me()?);
            db::create::<Record>("lms_question", &full)?
        }
    };
    Ok(json!({ "id": rid(&saved), "course": course }))
}

pub fn get_question(input: IdOnly) -> Result<Value> {
    let q = question_for(&input.id)?;
    editable(&q)?;
    Ok(json!({
        "id": rid(&q), "course": key(s(&q, "course")), "text": s(&q, "text"), "kind": s(&q, "kind"), "marks": int(&q, "marks"), "topic": s(&q, "topic"),
        "options_text": options_text(&q["options"]),
        "accepted_text": q["accepted"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
    }))
}

pub fn delete_question(input: IdOnly) -> Result<Value> {
    let q = question_for(&input.id)?;
    editable(&q)?;
    // Answers already given keep a copy of the question, so nothing past is lost.
    let uses: Vec<Record> = db::find("lms_quiz_question").filter("question", rid(&q)).limit(500).all()?;
    for u in uses {
        db::delete::<Record>("lms_quiz_question", rid(&u))?;
    }
    db::delete::<Record>("lms_question", rid(&q))?;
    Ok(json!({ "deleted": true }))
}

#[derive(Deserialize)]
pub struct Bank {
    pub id: String,
    #[serde(default)]
    q: Option<String>,
}

/// The questions of a course (the page's `id` is the course).
pub fn question_list(input: Bank) -> Result<Vec<Value>> {
    let c = course_ctx(&input.id)?;
    if !c.teaches {
        return Err(Error::msg("there is no such course"));
    }
    let mut rows: Vec<Record> = db::find("lms_question").filter("course", key(&input.id)).limit(5000).all()?;
    if let Some(q) = input.q.as_deref().map(|q| q.trim().to_lowercase()).filter(|q| !q.is_empty()) {
        rows.retain(|r| s(r, "text").to_lowercase().contains(&q) || s(r, "topic").to_lowercase().contains(&q));
    }
    rows.sort_by_key(|r| (s(r, "topic").to_lowercase(), s(r, "text").to_lowercase()));
    let mut out = Vec::new();
    for r in &rows {
        let used = db::find::<Record>("lms_quiz_question").filter("question", rid(r)).count()?;
        out.push(json!({ "id": rid(r), "text": short(s(r, "text"), 90), "kind": s(r, "kind"), "marks": int(r, "marks"), "topic": s(r, "topic"), "used": used }));
    }
    Ok(out)
}

/// The courses the caller writes or teaches, to pick a question bank from.
pub fn banks(_input: Value) -> Result<Vec<Value>> {
    let rows: Vec<Value> = aether_sdk::plugins::call("lms", "my_authored", &json!({}))?;
    Ok(rows
        .iter()
        .map(|c| {
            let id = c["id"].as_str().unwrap_or_default();
            let count = db::find::<Record>("lms_question").filter("course", key(id)).count().unwrap_or(0);
            json!({ "id": id, "title": c["title"], "status": c["status"], "questions": count })
        })
        .collect())
}

pub fn bank_header(input: IdOnly) -> Result<Value> {
    let c = course_ctx(&input.id)?;
    if !c.teaches {
        return Err(Error::msg("there is no such course"));
    }
    Ok(json!({ "title": c.title, "subtitle": "Question bank" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_read_one_to_a_line() {
        let o = parse_options("* Paris | the capital\nLyon\n  Nice  ").unwrap();
        assert_eq!(o.len(), 3);
        assert!(o[0].correct && o[0].why == "the capital" && o[0].text == "Paris");
        assert!(!o[1].correct && o[2].text == "Nice");
    }

    #[test]
    fn options_must_be_distinct_and_not_empty() {
        assert!(parse_options("a\nA").is_err());
        assert!(parse_options("*\nb").is_err());
        assert!(parse_options(&(0..11).map(|n| format!("o{n}")).collect::<Vec<_>>().join("\n")).is_err());
    }

    #[test]
    fn a_question_has_the_right_shape_for_its_kind() {
        let two = parse_options("* a\nb").unwrap();
        assert!(check_shape("single", &two, &[]).is_ok());
        assert!(check_shape("single", &parse_options("a\nb").unwrap(), &[]).is_err(), "one right answer is needed");
        assert!(check_shape("single", &parse_options("* a\n* b").unwrap(), &[]).is_err(), "and only one");
        assert!(check_shape("multiple", &parse_options("* a\n* b").unwrap(), &[]).is_ok());
        assert!(check_shape("multiple", &parse_options("a\nb").unwrap(), &[]).is_err());
        assert!(check_shape("short", &[], &[]).is_err());
        assert!(check_shape("short", &[], &["x".to_string()]).is_ok());
        assert!(check_shape("open", &[], &[]).is_ok());
    }

    #[test]
    fn options_round_trip_through_text() {
        let o = parse_options("* Paris | the capital\nLyon").unwrap();
        let json = Value::Array(o.iter().map(|c| json!({ "text": c.text, "correct": c.correct, "why": c.why })).collect());
        assert_eq!(options_text(&json), "* Paris | the capital\nLyon");
    }

    #[test]
    fn accepted_answers_are_unique_by_meaning() {
        assert_eq!(accepted_list("Lagos\n lagos \n\nAbuja"), vec!["Lagos".to_string(), "Abuja".to_string()]);
    }
}
