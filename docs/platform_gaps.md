---
title: "LMS: platform gaps"
description: "What the kernel already gives the LMS plugins, and what has to be built for them: a lesson player that reports progress, an attempt page, printable certificates, a code runner bridge."
status: proposal
order: 212
---
# LMS: platform gaps

**Status: proposal.**

## Built and ready to use

| Need | Provided by |
|---|---|
| Uploaded lesson files, videos, images, S3 or local storage | Media |
| Viewing PDF, Office, audio and video files in the page | Document viewer (`<viewer>`) |
| Comments, mentions and followers on a course or lesson | Chatter |
| A history of a lesson's text with restore | History (`"history": true`) |
| Reminders, clock jobs (attempt timeouts, cohort start, expiring certificates) | Scheduler |
| Numbers like `CERT-2026-00001`, never skipped | `number_sequence` in `base`, or `sequence` on a field |
| Video classes with a link made for one person | the `jitsi` bridge (Bridges), as in `atrium_meet` |
| Events in people's calendars, free time for evaluations | `atrium_calendar`, `atrium_booking` |
| Taking money (Paystack) and posting it | the `paystack` bridge, `gl_payment` |
| Email and SMS (cohort reminders, certificate issued) | Communication |
| Anonymous catalog, previews, certificate check | `public_functions` with their own checks, as the help centre does |
| A survey-shaped form fed by data | the `<questionnaire>` widget (usable for end-of-cohort feedback) |
| Search through lessons, including text inside files | `ai::index` and `ai::search` (AI), OCR |
| Dashboards of enrolments and pass rates | `prism` with a pack for the LMS models |
| Sharing a record by link | Sharing (proposal; certificates use their own random key until then) |

## To build, for the LMS but as general features

| Need | What to build | Used by | Without it |
|---|---|---|---|
| **A lesson player that reports** (built) | The page widget `<player>` (Pages) plays an uploaded video or audio file and calls a plugin function every N seconds with the furthest point *played*; `lms` limits how fast that can grow. A video on another site cannot report | `lms` (`watch_here`) | "Mark as done" by hand |
| **An attempt page** | A widget like `<questionnaire>` but with a timer from the server's `due_at`, autosave of each answer, a leave-the-tab report, and no correctness in what it receives. Probably the `<questionnaire>` widget grown a `timed` mode, not a new widget | `lms_assess` | An attempt as a long form, no timer shown, no autosave |
| **An outline editor** | A tree widget with drag to reorder chapters and lessons; `tree` views exist in the proposal for Views and reports | `lms` | Position numbers typed in a form, up and down buttons |
| **Printable certificates** | Print templates and PDF (proposal, nothing built). Needs a template bound to `lms_certificate` with a QR of the verification link | `lms_cert` | A styled HTML page that prints from the browser, and the public verification page |
| **A code runner bridge** | A bridge category `code_execution`: send source, language, input and limits; get output, exit code and time. Runs in a separate process or service, never in the kernel. Candidates: a self-hosted sandbox service the organization runs | a later `lms_code` plugin | No programming exercises |
| **Rich text** | Markdown is what every plugin uses; lessons with tables, images and embedded video are fine with Markdown plus the media link. A sanitized rich-text field would help non-technical authors | `lms` | Markdown |
| **Packages (SCORM, xAPI)** | Running third-party JavaScript means the sandboxed frame that plugin viewers already use, plus a way to receive the package's progress messages. Large and risky; not before the rest | a later `lms_scorm` | No packages |
| **Course import and export** | Import and export for the tables; a course as one archive (JSON plus media) so a course moves between sites | `lms` | Export each table |
| **Mentions and live updates in a live class** | Present: realtime and chatter. Nothing to build | | |

## Order of the kernel work

Nothing blocks the first three phases (`lms`, `lms_assess`, `lms_portal`). The `<questionnaire>` timed mode and the `<player>` widget
come with phase 2 and phase 1. Print waits on its own proposal, and `lms_cert` ships its fallback first.

## Decisions

1. **Learners are users with an optional party link** (decided). Identity stays the caller; `lms_learner.party` and a sponsor
   serve CRM links and paid seats. Not covered: learners who start from an emailed link with no account (later, with magic links).
2. **Partial credit on multiple-answer questions** (decided): a quiz setting, `all_or_nothing` by default, `partial` on request.
3. **Who may create courses** (decided): the separate role `lms_author`; instructors teach, moderators publish.
4. **Where the tests run.** As in the other workspaces: one `tests/` folder with an end-to-end script per plugin against a throwaway
   instance.
