---
title: "LMS: models and rules"
description: "The records of each LMS plugin, how lesson gating, progress, quiz scoring, cohorts and certificates behave, and which functions and events each plugin offers."
status: proposal
order: 211
---
# LMS: models and rules

**Status: proposal.** Field lists are the first cut; names follow the other workspaces (a prefix per plugin). `via:self` on
every model unless said otherwise.

## `lms`: courses and learning

| Model | Holds |
|---|---|
| `lms_category` | `name`, `position` |
| `lms_course` | `title`, `slug` (unique), `summary`, `description` (Markdown), `image`, `intro_video`, `category`, `tags`, `status` (`draft`, `review`, `published`, `archived`), `featured`, `self_paced` (off: only through a cohort), `enforce_order`, `certificate` (off, on completion, on evaluation), `published_at`, `lessons`, `enrollments`, `rating` (the last three kept up to date, not typed) |
| `lms_learner` | `user` (unique), `party` (optional: customer, partner), `sponsor` (optional party that pays), `name_as_printed` (used on certificates). Made the first time a person enrols. Only the plugin and the person themselves change it; `party` and `sponsor` only an administrator or instructor of a course the person is in |
| `lms_teacher` | `course`, `user`, `position`: more than one per course |
| `lms_chapter` | `course`, `position`, `title` |
| `lms_lesson` | `chapter`, `course`, `position`, `title`, `kind` (`text`, `video`, `file`, `quiz`, `assignment`), `body` (Markdown), `video` (media key or link), `file`, `quiz`, `assignment`, `preview` (open to visitors), `minutes`, `instructor_notes` (never shown to students) |
| `lms_enrollment` | `course`, `user`, `role` (`student`, `auditor`), `source` (`self`, `cohort`, `path`, `staff`, `shop`, `sponsor`), `sponsor` (party, optional), `current_lesson`, `progress` (0–100), `completed_at`, `enrolled_at` |
| `lms_progress` | `enrollment`, `lesson`, `status` (`started`, `done`), `seconds` (video watched), `done_at` |
| `lms_review` | `course`, `user`, `rating` (1–5), `text` |
| `lms_setting` | singleton: sign-up allowed, guest catalog, default certificate rule, whether authors may publish without review (off), whether reviews need an enrollment |

Unique keys: `slug`; `(course, user)` on enrollment; `(enrollment, lesson)` on progress; `(course, user)` on review. Enrolling twice
answers with the existing enrollment instead of failing. The unique index catches anything that bypasses the function.

### Life of a course

`draft → review → published → archived`. An instructor edits their own drafts and sends them for review (or publishes directly when
the setting allows it, off by default; authors never publish); a moderator publishes, sends back with a reason, archives. A published course keeps its lessons' identity: a
lesson can be reworded and reordered, but one that learners have completed is **hidden, not deleted**, so progress stays true. Deleting
a course with enrollments is refused; archive it.

### Gating and progress

- With `enforce_order`, a student may open a lesson that is at or before the first one they have not finished, or any they already
  finished. Switching the setting on mid-course never takes away work already done.
- A lesson of kind `quiz` or `assignment` is *done* when the assessment is passed (or, for an assignment, graded pass); a `video`
  lesson is *done* when the player reports it watched to the end (and, if the course says so, without skipping ahead); others when the
  student presses *Mark as done*.
- `progress` is done lessons ÷ lessons that count, rounded down, and recomputed from `lms_progress` rather than incremented, so a
  repair or an import cannot drift. Hidden lessons do not count.
- Reaching 100 sets `completed_at` once and announces `course_completed`.
- `preview` lessons are readable by visitors through `lms_portal`; nothing else of a course is.

### Functions (student side)

`list_courses`, `get_course` (outline with progress, no answer keys), `enroll`, `unenroll`, `open_lesson`, `complete_lesson`,
`report_watch`, `my_courses`, `rate_course`. (Instructor side) `save_course`, `save_chapter`, `save_lesson`, `reorder`, `submit_for_review`,
`course_students`, `student_progress`. (Moderator) `review_queue`, `publish_course`, `send_back`, `archive_course`.

## `lms_assess`: questions and marks

| Model | Holds |
|---|---|
| `lms_question` | `owner`, `text` (Markdown), `kind` (`single`, `multiple`, `short`, `open`), `options` (list of `{ text, correct, why }`), `accepted` (answers for `short`, compared without case and spaces), `marks`, `topic` |
| `lms_quiz` | `course`, `title`, `pass_percent`, `max_attempts` (0 = no limit), `minutes` (0 = no limit), `shuffle`, `draw` (ask this many of the questions), `scoring` (`all_or_nothing`, `partial`), `show_answers` (`never`, `after_pass`, `after_last`), `negative` (marks taken off for a wrong answer, off by default), `proctor` (`off`, `log`, `auto_submit`), `max_violations`, `opens_at`, `closes_at` |
| `lms_quiz_question` | `quiz`, `question`, `position` |
| `lms_attempt` | `quiz`, `user`, `number`, `started_at`, `due_at`, `submitted_at`, `status` (`running`, `submitted`, `needs_marking`, `graded`), `drawn` (the question ids asked, in order), `score`, `out_of`, `percent`, `passed`, `violations` |
| `lms_answer` | `attempt`, `question`, `given`, `marks`, `correct`, `marker`, `comment`: the question text and options as they were asked are copied in, so changing a quiz later never rewrites a past result |
| `lms_assignment` | `course`, `title`, `brief`, `accepts` (`text`, `file`, `link`), `graded` (pass or fail with comments), `opens_at`, `closes_at` |
| `lms_submission` | `assignment`, `user`, `answer`, `file`, `link`, `status` (`submitted`, `pass`, `fail`, `returned`), `comment`, `marker`, `submitted_at` |
| `lms_violation` | `attempt`, `kind` (`left_tab`, `left_window`, `paste`), `at` |

### Scoring rules

- The server picks the questions (all, or `draw` at random), fixes their order, and stores them in `drawn`. The student's page gets
  the text and the options **without** `correct`/`why`.
- `single` and `short` are right or wrong. `multiple` follows the quiz's `scoring`: with `all_or_nothing` (default) it is right only when the
  chosen set equals the correct set; with `partial` the marks are the share of correct options chosen minus the share of wrong ones
  chosen, never below zero (with 4 options, 2 correct: both right and nothing else = full, one right = half, one right and one wrong = 0).
  Negative marking applies to a question scored zero or less under `partial`, not on top of it. `open` is held for an instructor (`needs_marking`) and the attempt waits.
- With `negative`, a wrong answer takes marks off, and the total never goes below zero. A blank answer costs nothing.
- `percent = score / out_of`, and `passed` when it reaches `pass_percent`. An attempt that still has `open` answers to mark is not
  `passed` until marked; the lesson stays open meanwhile.
- A timed attempt has `due_at` fixed at the start. A late submission within a short grace is taken; later than that the answers
  already saved (the page saves as it goes) are scored and the attempt is closed by the clock job (`attempt-sweep`). Closing a window
  does not cost the student the attempt they were in.
- `max_attempts` is counted under a lock so two tabs cannot start the same last attempt twice.
- Proctoring is a log, not a guard: the browser reports leaving the tab, and the plugin records it. `auto_submit` ends the attempt at
  `max_violations`. The design page for students says plainly that this can be bypassed.
- `show_answers`: after the allowed point `review_attempt` returns the key and the explanations; before it, only right or wrong at most.

### Functions

`start_attempt`, `save_answer`, `submit_attempt`, `my_attempts`, `review_attempt`, `report_violation`; `submit_assignment`,
`my_submission`; instructor: `save_question`, `question_bank` (search, topic), `save_quiz`, `quiz_stats` (pass rate, average, hardest
questions by share wrong), `marking_queue`, `mark_answer`, `grade_submission`, `return_submission`. Assistant tools may suggest marks
on `open` answers; the instructor accepts them (the kernel's AI facet, off unless configured).

## `lms_cohort`: cohorts

| Model | Holds |
|---|---|
| `lms_cohort` | `title`, `summary`, `status` (`draft`, `open`, `running`, `finished`, `cancelled`), `starts_on`, `ends_on`, `seats` (0 = no limit), `self_enrol`, `waiting_list`, `timezone`, `medium` (`online`, `onsite`), `price` (used by `lms_shop`) |
| `lms_cohort_course` | `cohort`, `course`, `position` |
| `lms_cohort_item` | `cohort`, `quiz` or `assignment`, `opens_at`, `closes_at`: cohort-only assessments |
| `lms_cohort_member` | `cohort`, `user`, `role` (`student`, `mentor`), `status` (`enrolled`, `waiting`, `left`), `joined_at` |
| `lms_session` | `cohort`, `title`, `starts_at`, `minutes`, `room` (Jitsi room key), `event` (the calendar event), `recording` |
| `lms_attendance` | `session`, `user`, `present`, `marked_by` |
| `lms_feedback` | `cohort`, `user`, `rating`, `text` |

Joining a cohort enrolls the person in each of its courses (`source = cohort`); leaving takes the enrolments away only if they have no
progress, otherwise they stay. Seats are counted under a lock; a full cohort with a waiting list promotes the first person when a seat
frees, as `hr_training` does for sessions. A planned session enters the calendar with the members invited, and *Join* asks the Jitsi
bridge for a link made for one person and one room (exactly the `atrium_meet` method). Attendance is marked by the instructor or mentor;
a person who joins the room is not counted automatically (the bridge cannot say).

## `lms_cert`: certificates, evaluations, badges

| Model | Holds |
|---|---|
| `lms_certificate` | `number` (sequence `CERT-{YYYY}-{#####}`), `course`, `cohort`, `user`, `name_as_printed`, `issued_on`, `expires_on`, `key` (random, for the public link), `revoked_at`, `reason` |
| `lms_evaluation` | `course`, `cohort`, `user`, `evaluator`, `starts_at`, `minutes`, `status` (`requested`, `booked`, `pass`, `fail`, `missed`), `rating`, `summary` |
| `lms_badge` | `name`, `icon`, `description`, `rule` (`course_done`, `streak`, `score`, `manual`), `rule_arg`, `once` |
| `lms_badge_award` | `badge`, `user`, `awarded_on`, `why` |

A certificate is **issued by the plugin**: on `course_completed` when the course says "on completion", or when an evaluation passes
when it says "on evaluation". Nobody types their own. Revoking keeps the row and marks it. The public page `/certificate/{key}` shows the
holder's printed name, the course, the date and the status (valid, expired, revoked), and nothing else. The printable certificate uses
the print templates when they exist; until then it is a styled page that prints well (see [Platform gaps](platform_gaps.md)).
Evaluations are booked in the evaluator's free time from the calendar plugin, as bookings are.

## `lms_path`, `lms_shop`, `lms_portal`, `lms_hr_link`

- `lms_path`: `lms_path` (title, `enforce_order`, `published`), `lms_path_course` (path, course, position), `lms_path_member` (path,
  user, `progress`). Joining enrolls in the first course, or all of them unless `enforce_order` (then each opens when the one before is
  complete). Progress is recomputed on `course_completed`.
- `lms_shop`: `lms_price` (`course`/`cohort`/`path`, `amount`, `currency`), `lms_coupon` (`code`, `kind` percent or fixed, `value`,
  `expires_on`, `limit`, `used`, `applies_to`), `lms_order` (`user`, `item`, `amount`, `discount`, `coupon`, `status` (`open`, `paid`,
  `failed`, `refunded`), `reference`). Payment goes through the payments bridge (Paystack, later others); the callback marks the order
  paid and enrolls, **once** (a callback arriving twice, or a redirect and a callback together, must not enroll or count a coupon twice).
  A coupon's `used` is raised under a lock and a payment that lands after the limit was reached is kept and flagged, not refused after
  the money moved. With `gl_payment`, a paid order registers as a document there.
- `lms_portal`: `/learn` (catalog with search, category and rating), `/learn/c/{slug}` (outline, previews, reviews, *Enrol*),
  `/learn/my` (my courses and next lesson), `/learn/l/{lesson}` (the lesson, with *Mark as done*, notes, comments), `/learn/q/{quiz}`
  (the attempt, using a page that reads the questions as data), `/learn/certificate/{key}`. Anonymous functions are in `public_functions`
  and answer only for published courses and preview lessons.
- `lms_hr_link`: on `course_completed` for a person who is an employee and whose course is mapped to a training course, calls
  `record_training_result` as the system; also reads `mandatory_training_gaps` to suggest courses. The mapping is a small table
  (`lms_course` → `trn_course`).

## Roles and screens

Desk: *Courses* (list, edit, outline editor, review queue), *Question bank*, *Quizzes*, *Marking*, *Cohorts* (board by status, sessions,
members, attendance), *Certificates*, *Paths*, *Orders*, *Settings*. Learner: the portal pages above. Each model has a list and form page
in the plugin's `pages/`, as in helpdesk; the outline editor and the attempt page are the two screens that need new widgets
(see [Platform gaps](platform_gaps.md)).
