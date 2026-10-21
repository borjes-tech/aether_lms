---
title: "Quizzes and assignments"
description: "Add quizzes and assignments to the lessons of a course."
section: plugins
order: 11
---
# Quizzes and assignments

`lms_assess` adds assessments to the learning plugin. It needs `lms`; the learning plugin works without it, but lessons of
kind *quiz* and *assignment* cannot be passed.

## For authors

1. In the outline, add a lesson of kind **quiz** or **assignment**. Open it and use *Set up the quiz* or *Set up the assignment*.
2. Write questions in the **question bank** of the course (Quizzes → Question banks). A question is one of:
   - **single**: one right option;
   - **multiple**: several right options;
   - **short**: a short text; any of the answers you list counts, ignoring capitals and extra spaces;
   - **open**: a longer text a teacher marks by hand.

   Options go one to a line. Start the right ones with `*`, and write a reason after `|`: `* Paris | the capital`.
3. Add questions to the quiz and set the rules: pass mark, attempts, minutes, how many questions to draw, shuffling, partial
   credit for several-answer questions, negative marking (a wrong answer takes a quarter of its marks off; blanks cost nothing),
   whether the right answers are shown (never, after a pass, after the last attempt), and what happens when a learner leaves
   the tab (nothing, logged, or the quiz is handed in after too many leaves).
4. A quiz can open and close at set times. A quiz that has been taken keeps the questions as they were asked: changing the bank
   afterwards does not change old attempts.

## For learners

The lesson links to the quiz. The clock starts when you begin and the server keeps it; answers are saved as you go, so a
dropped connection loses nothing, and when the time is up what you saved is handed in. An attempt left open is closed by a job
that runs every ten minutes.

A passed quiz finishes its lesson. An assignment is handed in as text, a link or a file; a teacher passes it, fails it or returns
it with a comment. An assignment that is not graded is finished by handing it in.

## Marking

*Quizzes* in the menu is the marking queue: open answers and hand-ins waiting for a teacher. When the last open answer of an
attempt is marked, the attempt is scored and the learner is told.

## Events

`attempt_submitted`, `attempt_graded`, `assignment_submitted`, `assignment_graded`.
