---
title: "LMS roadmap"
description: "The order in which the LMS plugins are built, what each phase needs, and when it counts as done."
status: proposal
order: 213
---
# LMS roadmap

**Status: phases 0, 1 and 2 built** (the plugins build and their unit tests pass; the end-to-end scripts have not been run yet). Phases are ordered so that each one is useful alone and uses only what already exists.

| Phase | Delivers | Needs |
|---|---|---|
| 0 Scaffold (built) | Replace the library stub in `plugins/lms`: `workspace.toml` (group *Learning*), `README.md`, folders for the first plugins; this documentation | nothing |
| 1 Courses (built, see the plugin's `docs/design.md`) | `lms`: categories, courses, chapters, lessons, instructors, enrollments, progress, gating, reviews, settings, roles, seed data, desk pages | media, chatter, history |
| 2 Assessments (built) | `lms_assess`: question bank, quizzes (attempts, timer, shuffle, negative marking, violation log), assignments and grading, marking queue, quiz statistics | `<questionnaire>` timed mode (kernel) |
| 3 Portal (folded into `lms`) | learner pages and the attempt page (the public catalog and previews for visitors and the `<player>` widget with watch reports are already in `lms`) | the timed `<questionnaire>` |
| 4 Certificates | `lms_cert`: certificates, public verification, expiry, badges, evaluations booked in free time | `atrium_booking`; print for PDF (later) |
| 5 Cohorts | `lms_cohort`: seats, waiting list, timetable, live classes in Jitsi and the calendar, attendance, feedback | `jitsi` bridge, `atrium_calendar` |
| 6 Paths and shop | `lms_path`; `lms_shop` with coupons and Paystack, `gl_payment` registration | payments bridge |
| 7 Links | `lms_hr_link` into `hr_training`; a Prism pack for the LMS; assistant tools (outline a course, suggest marks) | `hr_training`, `prism_pack`, AI facet |
| 8 Later | `lms_code` (code runner bridge), `lms_scorm` (sandboxed packages), course archive import and export, print templates for certificates | the platform gaps |

## Per-phase definition of done

- Models, rules and pages load with `aether --load-plugins --dry-run`.
- An end-to-end script passes against a throwaway instance (`plugins/lms/tests/`), and covers the cases that go wrong in this area:
  enrolling twice, two tabs starting the last attempt, a quiz changed after an attempt, a late submission, a payment callback that
  arrives twice, a student reading another student's progress, a student asking for an answer key.
- `docs/design.md` for the plugin exists and the status line of this page is updated.
- Events the plugin announces are listed in its `plugin.toml` and its design page.
- No student-facing function returns a correctness flag, a hidden lesson, instructor notes or another person's data. This is a
  test, not a hope.

## Built so far

Phase 0 and phase 1: the workspace `plugins/lms` and the plugin `lms` (10 models, 72 functions, 29 pages, the media guard for lesson files).
One person can write a course, have it reviewed and published, enrol, read lessons in order and finish it. The library stub was moved out.
Also in: leaving and coming back with progress kept, `prevent_skipping`, the `<player>` widget (kernel), and the public catalog for visitors.
Still to do for phase 1: run `plugins/lms/tests/lms_e2e.py` against a throwaway instance.

Phase 2: the plugin `lms_assess` (8 models, 39 functions, 15 pages, a media guard for hand-in files, a sweep job every ten minutes) and the timed `<questionnaire>` (countdown from the server's seconds left, autosave, tab-leave reports). Unit tests cover scoring and question parsing. Still to do: run `plugins/lms/tests/assess_e2e.py`.

Phase 3: no separate `lms_portal` plugin. It would keep no data and nearly every page it listed already lived in `lms` (catalog, course, lesson, player, public pages) or `lms_assess` (the attempt page). What was missing is in `lms`: *My learning* and the course page now say which lesson to carry on with (`next_lesson`).
