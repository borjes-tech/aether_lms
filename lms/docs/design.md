---
title: "Learning: design"
description: "The models, rules, functions and events of the lms plugin."
order: 2
---
# Learning (`lms`)

Courses, lessons, enrolment, progress and reviews. Rust → WASM. Depends on `party`. The wider plan (quizzes, cohorts, certificates,
paths, shop, portal) is in `aether/docs/architecture/lms`; this page is only what the plugin does today (phase 1).

## Models

| Model | Holds |
|---|---|
| `lms_category` | `name` (unique), `position` |
| `lms_course` | `title`, `slug` (unique), `summary`, `description` (Markdown), `image`, `intro_video`, `category`, `tags`, `status`, `author`, `featured`, `self_paced`, `enforce_order`, `prevent_skipping`, `certificate`, `review_note`, `published_at`, `edited_at`, and the figures `lessons`, `enrollments`, `rating_sum`, `rating_count` (counted by the plugin, never typed). History on |
| `lms_teacher` | `course`, `user` (unique together): the people who teach it; the author is added at once |
| `lms_chapter` | `course`, `position`, `title` |
| `lms_lesson` | `chapter`, `course`, `position`, `title`, `kind` (`text`, `video`, `file`), `body` (Markdown), `video`, `video_link`, `file`, `preview`, `minutes`, `notes` (teachers only), `hidden`, and `video_key`, `file_key` for the media guard. History on |
| `lms_learner` | `user` (unique), `party`, `sponsor`, `name_as_printed`, `joined_at`. Made the first time a person enrols |
| `lms_enrollment` | `course`, `user` (unique together), `role`, `source`, `sponsor`, `current_lesson`, `progress`, `enrolled_at`, `completed_at`, `left_at` |
| `lms_progress` | `enrollment`, `course`, `user`, `lesson` (user and lesson unique together), `status` (`started`, `done`), `seconds`, `reported_at`, `done_at` |
| `lms_review` | `course`, `user` (unique together), `rating`, `text`, `at` |
| `lms_setting` | one row, `key = main`: `guest_catalog`, `reviews_need_enrollment`, `authors_publish`, `default_certificate` |

Every model is closed by its rules to everything but the plugin's own functions (`via:self`). Functions check who is calling and
answer "there is no such course" for what the caller may not know about.

## Life of a course

`draft → review → published → archived`.

- An **author** (role `lms_author`) makes a course, adds chapters and lessons, and sends it for review. A course needs a lesson
  first. The author can change a draft or a published course; not one that is under review or archived.
- A **moderator** (`lms_moderator`) or an administrator publishes it, or sends it back with a reason (it returns to draft with the reason
  shown). A moderator can also feature, archive and restore. With the setting `authors_publish`, sending for review publishes at once.
- An **instructor** (`lms_instructor`) or any teacher named on the course sees its learners and can enrol people; they cannot change the course.
- Only a draft with no enrolments is deleted. A published course is archived: it leaves the catalog, learners already in it keep reading.

## Lessons and order

A lesson is text (Markdown), a video (an uploaded file or a web address) or a file. Uploaded files are **guarded**: the media guard
(`can_read_media`) lets a learner read the file of a lesson only when they could open that lesson. People who write, teach or moderate
read every lesson file.

With `enforce_order` a learner may open a lesson that comes at or before the first one they have not finished, or any they
finished. Switching the order on in the middle of a course never takes finished work away. A lesson marked `preview` can be read without
enrolling, in a published course.

A lesson learners have worked on is **hidden** when its author deletes it, never removed, so what they did stays true; a lesson nobody
opened is deleted. Hidden lessons do not count toward progress and can be put back.

## Progress

The learner presses *Mark as done* (`complete_lesson`), or the lesson page's `<player>` reports an uploaded video watched to the end
(`watch_here`). Progress is finished lessons ÷ lessons that count, rounded down, and is **recomputed from the rows**, never
incremented, so adding or hiding a lesson corrects everyone. It reaches 100 once; `completed_at` is set then and stays even if the
author adds a lesson later. A learner cannot write their own progress.

**Videos.** The player starts where the person stopped and reports the furthest point reached by *playing*, every 15 seconds and on
pause and end. A video that is a web address plays on its own site: the page shows a link, and the learner presses the button.
With the course setting `prevent_skipping` the player undoes a jump ahead, and the server does not trust it either: between two
reports the watched time can grow by about twice the time that passed (faster playing) plus five seconds, and a lesson counts as
watched at the end only when at least 80% of its length (`minutes`) was really played. Without that setting what the player says is taken
as it comes.

**Leaving.** A learner can leave a course at any time, and a teacher can take a person out. The enrolment stays, marked `left_at`, with
every finished lesson and the completion date; coming back (or being put back with `enroll_user`) picks up where they were and a
completed course is not completed twice. Left learners are not counted and do not show in lists.

## Learners and parties

A learner is a signed-in user. The record `lms_learner` may link a **party** (a customer or partner) and a **sponsor** (who pays for
the seats); both are set by an administrator, or by a teacher enrolling someone with a sponsor. `name_as_printed` is what certificates will say.

## Functions

Learner: `list_courses`, `course_info`, `course_header`, `course_lessons`, `course_reviews`, `enroll`, `enroll_here`, `unenroll`, `leave_here`, `lesson_player`, `watch_here`,
`my_courses`, `open_lesson`, `lesson_header`, `complete_lesson`, `report_watch`, `rate_course`, `my_profile`, `update_profile`.
Author: `my_authored`, `author_header`, `course_form`, `create_course`, `update_course`, `delete_course`, `submit_for_review`,
`chapter_rows`, `lesson_rows`, `add_chapter`, `get_chapter`, `update_chapter`, `delete_chapter`, `chapter_up`, `chapter_down`, `add_lesson`,
`lesson_form`, `update_lesson`, `delete_lesson`, `restore_lesson`, `lesson_up`, `lesson_down`, `list_teachers`, `add_teacher`,
`remove_teacher`, `people_list`. Teaching: `course_students`, `enroll_user`, `remove_learner`. Moderator: `review_queue`, `publish_course`, `send_back`,
`archive_course`, `restore_course`, categories (`list_categories`, `get_category`, `create_category`, `update_category`, `delete_category`).
Visitors (no account): `public_courses`, `public_categories`, `public_course`, `public_header`, `public_outline`, `public_lesson`.
Administrator: `get_settings`, `set_settings`, `learners`, `learner_form`, `update_learner`, `list_parties`. Kernel: `can_read_media`, `seed_lms`.

## Events

`course_published`, `enrolled`, `lesson_completed`, `left_course`, `course_completed` (each carries the course and, where it applies, the user and lesson).

## Screens

Learners: `/learning` (my courses), `/learning/catalog`, `/learning/c/{id}` (the course and its lessons, *Enrol*, *Leave*),
`/learning/l/{id}` (the lesson with its player, *Mark as done*), reviews, *My name on certificates*; for visitors `/learn`, `/learn/c/{id}`, `/learn/l/{id}`. Desk: `/learning/author` (my courses, outline,
chapters, lessons, teachers, learners), `/learning/review` (the queue), `/learning/setup`, categories and learners.

## Visitors

With the setting `guest_catalog` on, a visitor with no account can open `/learn` (published courses), `/learn/c/{id}` (the description
and the lesson titles) and `/learn/l/{id}` (a lesson marked `preview`: its text and the web address of its video). The public
functions show no names of people, no notes and no uploaded files, and answer "there is no such course" for anything not published.
Switched off, they ask for a sign-in. Enrolling always needs an account.

## Not yet

Quizzes and assignments (`lms_assess`), cohorts, certificates, paths, prices. Lessons whose video is a web address cannot report
watching. `report_watch` and `watch_here` also accept a report for a lesson of a course without `prevent_skipping`, which is then trusted
as it comes.
