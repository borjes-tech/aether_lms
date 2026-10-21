//! Open answers wait here for a teacher.

use aether_sdk::prelude::*;

use crate::attempts::tally;
use crate::common::*;

/// Open answers of closed attempts in courses the caller teaches, oldest first.
pub fn marking_queue(_input: Value) -> Result<Vec<Value>> {
    let people = org_people()?;
    let mut waiting: Vec<Record> = db::find("lms_attempt").filter("status", "needs_marking").limit(500).all()?;
    waiting.sort_by(|a, b| s(a, "submitted_at").cmp(s(b, "submitted_at")));
    let mut courses: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let mut out = Vec::new();
    for a in &waiting {
        let course = key(s(a, "course")).to_string();
        let teaches = match courses.get(&course) {
            Some(t) => *t,
            None => {
                let t = course_ctx(&course).map(|c| c.teaches).unwrap_or(false);
                courses.insert(course.clone(), t);
                t
            }
        };
        if !teaches {
            continue;
        }
        let rows: Vec<Record> = db::find("lms_answer").filter("attempt", rid(a)).limit(1000).all()?;
        for r in rows.iter().filter(|r| s(r, "kind") == "open" && s(r, "result") == "pending") {
            out.push(json!({
                "id": rid(r), "learner": name_of(&people, s(a, "user")), "question": short(s(r, "text"), 80),
                "answer": short(r["given"].as_str().unwrap_or_default(), 100), "submitted_at": s(a, "submitted_at"),
            }));
        }
    }
    Ok(out)
}

/// Hand-ins of graded assignments that wait for a teacher, oldest first.
pub fn work_queue(_input: Value) -> Result<Vec<Value>> {
    let people = org_people()?;
    let mut out = Vec::new();
    let mut courses: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    let mut submitted: Vec<Record> = db::find("lms_submission").filter("status", "submitted").limit(500).all()?;
    submitted.sort_by(|a, b| s(a, "submitted_at").cmp(s(b, "submitted_at")));
    for r in &submitted {
        let course = key(s(r, "course")).to_string();
        let teaches = match courses.get(&course) {
            Some(t) => *t,
            None => {
                let t = course_ctx(&course).map(|c| c.teaches).unwrap_or(false);
                courses.insert(course.clone(), t);
                t
            }
        };
        if !teaches {
            continue;
        }
        let a = db::get::<Record>("lms_assignment", key(s(r, "assignment")))?;
        if a.as_ref().is_some_and(|a| flag(a, "graded")) {
            out.push(json!({ "id": rid(r), "learner": name_of(&people, s(r, "user")), "assignment": a.as_ref().map_or("", |a| s(a, "title")), "submitted_at": s(r, "submitted_at") }));
        }
    }
    Ok(out)
}

fn answer_row(id: &str) -> Result<(Record, Record)> {
    let r = db::get::<Record>("lms_answer", key(id))?.ok_or_else(|| Error::msg("there is no such answer"))?;
    let a = db::get::<Record>("lms_attempt", key(s(&r, "attempt")))?.ok_or_else(|| Error::msg("there is no such attempt"))?;
    if !course_ctx(s(&a, "course"))?.teaches {
        return Err(Error::msg("there is no such answer"));
    }
    Ok((r, a))
}

pub fn answer_to_mark(input: IdOnly) -> Result<Value> {
    let (r, a) = answer_row(&input.id)?;
    let people = org_people()?;
    Ok(json!({
        "id": rid(&r), "learner": name_of(&people, s(&a, "user")), "question": s(&r, "text"), "answer": r["given"].as_str().unwrap_or_default(),
        "out_of": num(&r, "out_of"), "marks": num(&r, "marks"), "comment": s(&r, "comment"),
    }))
}

#[derive(Deserialize)]
pub struct Mark {
    id: String,
    marks: f64,
    #[serde(default)]
    comment: Option<String>,
}

pub fn mark_answer(input: Mark) -> Result<Value> {
    let (r, a) = answer_row(&input.id)?;
    let out_of = num(&r, "out_of");
    if !(0.0..=out_of).contains(&input.marks) {
        return Err(Error::msg(format!("the marks are 0 to {out_of}")));
    }
    let result = if input.marks >= out_of { "right" } else if input.marks > 0.0 { "partly" } else { "wrong" };
    db::update::<Record>(
        "lms_answer",
        rid(&r),
        &json!({ "marks": input.marks, "result": result, "marker": me()?, "comment": optional("the comment", input.comment.as_deref().unwrap_or_default(), 5000)? }),
    )?;
    let rows: Vec<Record> = db::find("lms_answer").filter("attempt", rid(&a)).limit(1000).all()?;
    if rows.iter().all(|x| s(x, "result") != "pending") {
        tally(rid(&a))?;
        aether_sdk::notify::Notification::new("Your quiz has been marked")
            .link(format!("/assess/attempt/{}/review", rid(&a)))
            .to(aether_sdk::notify::Audience::Actors(vec![actor(s(&a, "user"))]))
            .send()?;
    }
    Ok(json!({ "attempt": rid(&a) }))
}
