---
title: "LMS: a learning platform"
description: "Courses, lessons, quizzes, cohorts, certificates and learning paths for Aether: which parts to build, how they split into plugins, and how they use the platform that exists."
status: proposal
order: 210
---
# LMS: a learning platform

**Status: phase 1 built** (the plugin `lms`; see the [roadmap](roadmap.md)). The workspace `plugins/lms/` held a stub for a *library*
(books in a room); it is replaced by this **learning** management system, plugins named `lms_*`. The library idea is parked, not
lost; it would be its own workspace.

Pages: [Roadmap](roadmap.md) · [Models](models.md) · [Platform gaps](platform_gaps.md).

## What was studied

An open-source learning platform (courses, batches, quizzes, certificates) was read for its data model and its rules, and the
HR training plugin (`hr_training`) for what already exists in Aether. The ideas worth keeping:

- A course is chapters, a chapter is lessons; progress is one row per lesson and learner, and the course percentage is
  computed from it.
- *Cohorts* ("batches") are separate from courses: a cohort has a start, an end, seats, a timetable, live classes and its own
  list of courses and assessments. Self-paced learning and cohort learning share the same courses.
- Assessments are quizzes (with attempts, a pass mark, shuffling, a time limit, negative marking, proctoring), assignments
  (upload or text, graded by an instructor) and programming exercises (run against test cases).
- A certificate is issued on completion or after an evaluation (an oral or practical check by an evaluator).
- Learning paths ("programs") order several courses.
- Paid courses with coupons; reviews; badges; discussions.

What is **not** worth copying:

- Quiz questions with ten fixed `option_N` / `is_correct_N` / `explanation_N` columns. Options are a list.
- Payment, coupon and tax code inside the learning code. Aether has a payments bridge and `gl_payment`.
- A built-in code runner or video conferencing. Both are servers the organization runs (see [Platform gaps](platform_gaps.md)).
- Offline package standards (SCORM) in the first versions: they run foreign JavaScript. Left for a later, sandboxed phase.

## Who the learners are

A learner is a **signed-in user** who may also be linked to a **party**. They log in, are enrolled, and see only their own
progress; every function works from the caller's identity. The link is optional and lives on the learner's record
(`lms_learner.party`): empty for staff and ordinary students, filled for customers and partners, so their training history can be
read from the party's record (CRM, helpdesk) and a **sponsor** (another party, such as a company paying for seats) can be named on an
enrollment, an order or a cohort seat. A sponsor sees counts and progress of the seats it paid for, never a learner's answers.
Visitors without an account may browse the public catalog and read previews (`preview` lessons); enrolling asks them to sign up.
Where a company enrolls staff, the person is the user attached to the employee. Learners who must start from an emailed link without
an account are not covered in version 1.

Roles (in `lms`), by job; a person can hold several:

| Role | Does |
|---|---|
| `lms_author` | Writes and edits own draft courses, lessons and questions; submits for review. Cannot publish |
| `lms_instructor` | Runs courses they teach: sees students, marks work, runs cohorts and sessions. Does not get authoring from this |
| `lms_moderator` | Reviews, publishes, sends back, archives; sees every course |
| `lms_evaluator` | Does certification checks |
| `lms_admin` | Settings, everything |

Students need no role. Who may write courses is decided only by giving the `lms_author` role.

## The plugins

Every plugin besides `lms` and `lms_assess` is optional and talks to the others through events, like the helpdesk workspace.

| Plugin | Purpose | Depends on |
|---|---|---|
| `lms` | Categories, courses, chapters, lessons (Markdown, video, file), instructors, learners (user and optional party), enrollments, progress, lesson gating, reviews, settings, roles, seed data | `company` |
| `lms_assess` | Question bank, quizzes (attempts, timer, pass mark, negative marking, shuffle), assignments with grading, results, violation log | `lms` |
| `lms_cohort` | Cohorts with seats, waiting list, timetable, live classes (Jitsi, calendar), attendance, cohort-only assessments, feedback | `lms`, `lms_assess` |
| `lms_cert` | Certificates with numbers and a public verification page, expiry, evaluations, badges | `lms` |
| `lms_path` | Learning paths: ordered courses, per-person progress | `lms` |
| `lms_shop` | Prices, coupons, orders, enrolment on payment, invoices through `gl_payment` | `lms` (optional `gl_payment`) |
| `lms_portal` | Public catalog and learner pages; keeps no data of its own | `lms` (and the others it shows) |
| `lms_hr_link` | A finished course records a training result for the employee in `hr_training` | `lms`, `hr_training` |

Discussions need no plugin: a course and a lesson already have the kernel's chatter (comments, mentions, followers).
Analytics need no plugin either: `prism_pack` can carry an LMS dashboard pack (enrolments over time, completion, pass rate per
quiz, hardest questions).

## How the pieces behave

- **Closed by default.** Every model is closed to everything but the plugin's own functions (`via:self`), as in helpdesk and
  Atrium. Functions check who is calling and say "there is no such course" rather than "forbidden".
- **Answer keys never leave the server** until the quiz allows it. A student's function returns questions with no correctness
  flags; scoring is done on the server from the stored key.
- **Results are written by the server.** A student cannot write their own progress, score or certificate: they call
  `complete_lesson`, `submit_attempt`; the plugin decides.
- **Events** announce what happened (`course_published`, `enrolled`, `lesson_completed`, `course_completed`, `attempt_submitted`,
  `certificate_issued`, `cohort_started`); other plugins and webhooks listen.
- **Time** is stored in UTC and shown in the reader's zone (the calendar plugin's setting), as `atrium_meet` does.

## Boundaries

- Not a content authoring suite: lessons are Markdown, a video (link or uploaded file), an audio or document file, or a quiz.
- Not a school information system: no timetables of rooms, grade books across years, or fees by term.
- The video, the conferencing and the code runner are things the organization runs; Aether talks to them through bridges.
- `hr_training` stays the record of classroom training, budgets and mandatory certificates. `lms_hr_link` feeds it; it does not
  replace it.
