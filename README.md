# Learning (LMS)

Courses and learning for Aether, built as WASM addons (Rust). This workspace replaces the earlier library stub.

| Plugin | Purpose | State |
|---|---|---|
| [`lms`](./lms) | Categories, courses, chapters, lessons, teachers, learners, enrollments, progress, lesson order, reviews, settings, roles | phase 1 built, end-to-end script passes |
| [`lms_assess`](./lms_assess) | Question bank, quizzes, assignments, marking | built, end-to-end script passes |
| `lms_cohort` | Cohorts, seats, timetable, live classes, attendance | planned |
| `lms_cert` | Certificates, evaluations, badges | planned |
| `lms_path` | Learning paths | planned |
| `lms_shop` | Prices, coupons, orders | planned |
| `lms_portal` | Public catalog and learner pages | planned |
| `lms_hr_link` | Finished courses recorded as training results | planned |

Design, roadmap and platform gaps: `aether/docs/architecture/lms/`.

Roles live in `lms`: `lms_author`, `lms_instructor`, `lms_moderator`, `lms_evaluator`, `lms_admin`; learners need no role.
Build a plugin with `make -C lms`. Load: `aether -c project/test/aether.toml --load-plugins ../../plugins/lms`.
