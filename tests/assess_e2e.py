"""Quizzes and assignments, end to end over HTTP: the answer key stays on the server, attempts are counted and timed by the
server, scoring, open answers waiting for a teacher, a passed quiz finishing its lesson, assignments handed in and graded, and
who may see another person's work. Run after setup.sh (which installs both plugins) and with the server up."""
from e2e_lib import *

ORG = "lms_org"


def login(user):
    b = Browser()
    b.call("GET", "/api/auth/methods")
    code, body = b.call("POST", "/api/auth/login", {"username": user, "password": PASSWORD})
    assert code == 200, (user, code, body)
    return b


def call(b, plugin, fn, body=None):
    return b.call("POST", f"/api/plugins/{plugin}/{fn}", body or {})


def ok(b, plugin, fn, body=None):
    code, out = call(b, plugin, fn, body)
    assert code == 200, (fn, code, out)
    return out


def fails(b, plugin, fn, body=None):
    code, out = call(b, plugin, fn, body)
    return code != 200, out


ann, mia, bob, cy = login("ann"), login("mia"), login("bob"), login("cy")
L, A = "lms", "lms_assess"

# --- a course with a quiz lesson and an assignment lesson
c = ok(ann, L, "create_course", {"title": "Assess " + RUN})["id"]
ch = ok(ann, L, "add_chapter", {"course": c, "title": "Start"})["id"]
lq = ok(ann, L, "add_lesson", {"chapter": ch, "title": "Quiz", "kind": "quiz"})["id"]
lw = ok(ann, L, "add_lesson", {"chapter": ch, "title": "Essay", "kind": "assignment"})["id"]
lt = ok(ann, L, "add_lesson", {"chapter": ch, "title": "Text", "kind": "text"})["id"]
ok(ann, L, "update_course", {"id": c, "enforce_order": False})

# --- the bank
bad, out = fails(bob, A, "save_question", {"course": c, "text": "Mine", "kind": "open"})
check("a learner cannot write questions", bad, out)
bad, out = fails(ann, A, "save_question", {"course": c, "text": "No key", "kind": "single", "options_text": "a\nb"})
check("a one-answer question needs a right answer", bad, out)
bad, out = fails(ann, A, "save_question", {"course": c, "text": "Twice", "kind": "single", "options_text": "* a\n* b"})
check("and only one", bad, out)
q1 = ok(ann, A, "save_question", {"course": c, "text": "Capital of France?", "kind": "single", "options_text": "* Paris | the capital\nLyon\nNice", "marks": 2})["id"]
q2 = ok(ann, A, "save_question", {"course": c, "text": "Which are even?", "kind": "multiple", "options_text": "* 2\n* 4\n3\n5", "marks": 2})["id"]
q3 = ok(ann, A, "save_question", {"course": c, "text": "Largest city of Nigeria?", "kind": "short", "accepted_text": "Lagos", "marks": 1})["id"]
q4 = ok(ann, A, "save_question", {"course": c, "text": "Explain why.", "kind": "open", "marks": 5})["id"]
check("the bank lists them", len(ok(ann, A, "question_list", {"id": c})) == 4)
bad, out = fails(bob, A, "question_list", {"id": c})
check("a learner does not see the bank", bad, out)

# --- the quiz
ok(ann, A, "save_quiz", {"lesson": lq, "pass_percent": 50, "max_attempts": 2, "shuffle": True, "show_answers": "after_pass", "scoring": "partial"})
for q in (q1, q2, q3, q4):
    ok(ann, A, "add_quiz_question", {"lesson": lq, "question": q})
bad, out = fails(ann, A, "add_quiz_question", {"lesson": lq, "question": q1})
check("a question is in a quiz once", bad, out)
bad, out = fails(bob, A, "save_quiz", {"lesson": lq, "pass_percent": 0})
check("a learner cannot change a quiz", bad, out)
ok(ann, L, "submit_for_review", {"id": c})
ok(mia, L, "publish_course", {"id": c})
ok(bob, L, "enroll", {"course": c})
bad, out = fails(cy, A, "start_attempt", {"lesson": lq})
check("someone not enrolled cannot start", bad, out)

# --- an attempt
a1 = ok(bob, A, "start_attempt", {"lesson": lq})["attempt"]
check("starting again in another tab gives the same attempt", ok(bob, A, "start_attempt", {"lesson": lq})["attempt"] == a1)
form = ok(bob, A, "attempt_questionnaire", {"attempt": a1})
text = json.dumps(form)
check("the questions come without the key", "correct" not in text and "accepted" not in text and "the capital" not in text, text)
check("all four are asked", len(form["questions"]) == 4)
ids = {x["label"]: x["id"] for x in form["questions"]}
bad, out = fails(cy, A, "attempt_questionnaire", {"attempt": a1})
check("another learner cannot open it", bad, out)
ok(bob, A, "save_answer", {"attempt": a1, "question": ids["Capital of France?"], "answer": "Paris"})
check("a saved answer comes back", ok(bob, A, "attempt_questionnaire", {"attempt": a1})["saved"].get(ids["Capital of France?"]) == "Paris")
v = ok(bob, A, "report_violation", {"attempt": a1, "kind": "left_tab"})
check("leaving the tab is counted only when the quiz watches", v["violations"] == 0, v)
bad, out = fails(bob, A, "save_answer", {"attempt": "nope", "question": ids["Explain why."], "answer": "x"})
check("an answer for an unknown attempt is refused", bad, out)
r = ok(bob, A, "submit_attempt", {"attempt": a1, "answers": {ids["Capital of France?"]: "Paris", ids["Which are even?"]: ["2", "4"], ids["Largest city of Nigeria?"]: " lagos ", ids["Explain why."]: "Because."}})
rev = ok(bob, A, "review_attempt", {"attempt": a1})
check("an open answer keeps the attempt waiting", "not final" in rev["report"], rev)
bad, out = fails(bob, A, "save_answer", {"attempt": a1, "question": ids["Explain why."], "answer": "changed"})
check("no answer changes after handing in", bad, out)
bad, out = fails(cy, A, "review_attempt", {"attempt": a1})
check("another learner cannot read the result", bad, out)
queue = ok(ann, A, "marking_queue")
check("the open answer waits for a teacher", len(queue) == 1 and queue[0]["question"].startswith("Explain"), queue)
check("a learner's queue is empty", ok(bob, A, "marking_queue") == [])
bad, out = fails(bob, A, "mark_answer", {"id": queue[0]["id"], "marks": 5})
check("a learner cannot mark", bad, out)
bad, out = fails(ann, A, "mark_answer", {"id": queue[0]["id"], "marks": 9})
check("marks cannot pass the question's marks", bad, out)
ok(ann, A, "mark_answer", {"id": queue[0]["id"], "marks": 4, "comment": "Good"})
rev = ok(bob, A, "review_attempt", {"attempt": a1})
check("then the score is worked out: 2+2+1+4 of 10 = 90%", "90%" in rev["report"] and "passed" in rev["report"], rev)
check("the right answers show after a pass", "Right: Paris" in rev["report"], rev)
ok(bob, L, "open_lesson", {"id": lq})
check("and the lesson is finished by the pass", any(x["title"] == "Quiz" and x["state"] == "Done" for x in ok(bob, L, "course_lessons", {"id": c})))
second = call(bob, A, "start_attempt", {"lesson": lq})
check("a second attempt is allowed", second[0] == 200, second)
ok(bob, A, "submit_attempt", {"attempt": second[1]["attempt"], "answers": {}})
stats = ok(ann, A, "quiz_stats", {"lesson": lq})
check("the teacher sees statistics", "attempt" in stats["report"], stats)
bad, out = fails(bob, A, "quiz_stats", {"lesson": lq})
check("a learner does not", bad, out)

# --- a quiz that is not open
ok(ann, A, "save_quiz", {"lesson": lq, "closes_at": "2020-01-01T00:00"})
bad, out = fails(bob, A, "start_attempt", {"lesson": lq})
check("a closed quiz starts nothing", bad, out)

# --- assignments
ok(ann, A, "save_assignment", {"lesson": lw, "brief": "Write 100 words", "accepts": "text", "graded": True})
bad, out = fails(cy, A, "submit_work", {"lesson": lw, "answer": "x"})
check("only the enrolled hand in", bad, out)
bad, out = fails(bob, A, "submit_work", {"lesson": lw, "answer": "  "})
check("an empty hand-in is refused", bad, out)
s = ok(bob, A, "submit_work", {"lesson": lw, "answer": "My essay"})["id"]
check("a graded assignment is not finished by handing in", not any(x["title"] == "Essay" and x["state"] == "Done" for x in ok(bob, L, "course_lessons", {"id": c})))
bad, out = fails(bob, A, "submit_work", {"lesson": lw, "answer": "again"})
check("work waiting for a teacher is not replaced", bad, out)
check("it is in the queue", s in [x["id"] for x in ok(ann, A, "work_queue")])
bad, out = fails(bob, A, "grade_submission", {"id": s, "status": "pass"})
check("a learner cannot grade", bad, out)
bad, out = fails(ann, A, "grade_submission", {"id": s, "status": "fail"})
check("a fail needs a comment", bad, out)
ok(ann, A, "grade_submission", {"id": s, "status": "returned", "comment": "More detail"})
ok(bob, A, "submit_work", {"lesson": lw, "answer": "My longer essay"})
ok(ann, A, "grade_submission", {"id": s, "status": "pass", "comment": "Good"})
check("a passed assignment finishes its lesson", ok(bob, A, "lesson_passed", {"lesson": lw}) is True)
check("and is not passed for someone else", ok(cy, A, "lesson_passed", {"lesson": lw}) is False)
bad, out = fails(cy, A, "submission_form", {"id": s})
check("another learner cannot open a hand-in", bad, out)

finish()
