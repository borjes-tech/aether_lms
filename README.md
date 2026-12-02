<p align="center">
  <img src="./assets/lms.svg" alt="Aether Learning" width="96">
</p>

<h1 align="center">Aether Learning (LMS)</h1>

<p align="center">
  <strong>Courses, lessons, progress and assessments, with progress worked out by the server and never typed by the learner.</strong><br>
  2 plugins built, 6 more planned, on the Aether platform.
</p>

---

## Why teams choose it

| | |
|---|---|
| **Progress you can trust** | The server works out progress. Learners cannot type their own. |
| **Clear roles** | Authors write courses, a moderator publishes them, instructors teach and evaluators mark. Learners need no role. |
| **Learners can be customers or partners** | A learner is a signed-in user who may link to a party and to a sponsor that pays for their seats. |
| **Assessment included** | A question bank, quizzes with attempts, a timer and a pass mark, and assignments that are handed in and graded. |
| **Modular** | Assessment is its own plugin. The planned plugins add cohorts, certificates, paths, a shop, a portal and an HR link. |

## What it covers

**Teaching**
Categories, courses with chapters and lessons, teachers and learners, lesson order, reviews and settings.

**Learning**
Enrollment and progress that the server works out.

**Assessment**
A bank of questions, quizzes with attempts, a timer and a pass mark, assignments handed in and graded, and a marking queue.

## The plugins

| Plugin | What it does | State |
|---|---|---|
| [`lms`](./lms) | Categories, courses, chapters, lessons, teachers, learners, enrollments, progress, lesson order, reviews, settings, roles | built, end-to-end script passes |
| [`lms_assess`](./lms_assess) | Question bank, quizzes, assignments, marking | built, end-to-end script passes |
| `lms_cohort` | Cohorts, seats, timetable, live classes, attendance | planned |
| `lms_cert` | Certificates, evaluations, badges | planned |
| `lms_path` | Learning paths | planned |
| `lms_shop` | Prices, coupons, orders | planned |
| `lms_portal` | Public catalog and learner pages | planned |
| `lms_hr_link` | Finished courses recorded as training results | planned |

## Getting started

Build a plugin with `make -C lms`. Load the workspace:

```sh
aether -c project/test/aether.toml --load-plugins ../../plugins/lms
```

Roles live in `lms`: `lms_author`, `lms_instructor`, `lms_moderator`, `lms_evaluator` and `lms_admin`. Learners need no role. The members of the workspace are declared in [`workspace.toml`](./workspace.toml).

## Documentation

- **Design:** [`docs/`](./docs) holds the whole design: [models](./docs/models.md), [roadmap](./docs/roadmap.md) and [platform gaps](./docs/platform_gaps.md). Each plugin also keeps `docs/design.md` next to its code.
- **Tests:** end-to-end scripts are in [`tests/`](./tests).
- **Changes:** see [`CHANGELOG.md`](./CHANGELOG.md).

## Status

Version 0.1.0. Licensed under the Business Source License 1.1, see [`LICENSE`](./LICENSE). This workspace replaces the earlier library stub.
