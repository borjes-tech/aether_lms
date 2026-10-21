---
title: "Quizzes and assignments: design"
description: "How attempts, scoring and the answer key are kept honest."
section: plugins
order: 12
---
# Design

- **The key stays on the server.** The attempt page gets the question text and the option texts, nothing else. The right options
  are in `lms_answer.options`, a copy made when the attempt started, and are read back only by `review_attempt` when the quiz
  allows it or the reader teaches the course.
- **The server clock rules.** `due_at` is set when the attempt starts. The page is told `seconds_left`; answers sent more than
  20 seconds after the deadline are dropped (what was saved on the way still counts). `attempt_sweep` closes forgotten attempts.
- **One running attempt.** `(quiz, user, number)` is unique, so two tabs that start at once end with one attempt.
- **Snapshots.** Each attempt copies the question, options, marks, the pass mark and the show-answers rule. Editing the quiz
  later changes no past attempt.
- **Pull model for completion.** The course asks `lesson_passed`; the quiz also tells the course when the learner's own call
  passes it. A scheduled close or a teacher's marking cannot finish a lesson for someone; the next time they open it, it is done.
- **Scoring** is in `score.rs` as pure functions with tests: all-or-nothing or partial credit, negative marking, floor at zero.
- **Files** handed in are read by their owner and by the teachers of the course (`can_read_media`).
- All models are closed (`via:self`); other plugins reach them only through this plugin's functions.
