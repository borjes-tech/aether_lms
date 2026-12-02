//! Learning: courses of chapters and lessons, enrolment, lesson order, progress worked out by the server, reviews, and the
//! roles that write, teach and publish. See docs/design.md.

mod common;
mod content;
mod courses;
mod learning;
mod public;
mod settings;

use aether_sdk::prelude::*;

use common::IdOnly;

handler! {
    // ---- seeding and settings
    /// Settings and a first category; runs on install and upgrade.
    fn seed_lms(input: Empty) -> Value { settings::seed_lms(input) }
    fn get_settings(input: Empty) -> Value { settings::get_settings(input) }
    fn set_settings(input: settings::SetSettings) -> Value { settings::set_settings(input) }
    fn list_categories(input: settings::Search) -> Vec<Value> { settings::list_categories(input) }
    fn get_category(input: IdOnly) -> Value { settings::get_category(input) }
    fn create_category(input: settings::NewCategory) -> Value { settings::create_category(input) }
    fn update_category(input: settings::SetCategory) -> Value { settings::update_category(input) }
    fn delete_category(input: IdOnly) -> Value { settings::delete_category(input) }

    // ---- reading courses
    fn list_courses(input: courses::Search) -> Vec<Value> { courses::list_courses(input) }
    fn course_header(input: IdOnly) -> Value { courses::course_header(input) }
    fn course_info(input: IdOnly) -> Value { courses::course_info(input) }
    fn course_lessons(input: IdOnly) -> Vec<Value> { learning::course_lessons(input) }
    fn course_reviews(input: IdOnly) -> Vec<Value> { learning::course_reviews(input) }

    // ---- learning
    fn enroll(input: learning::CourseOnly) -> Value { learning::enroll(input) }
    fn unenroll(input: learning::CourseOnly) -> Value { learning::unenroll(input) }
    fn enroll_here(input: IdOnly) -> Value { learning::enroll_here(input) }
    fn leave_here(input: IdOnly) -> Value { learning::leave_here(input) }
    fn my_courses(input: Empty) -> Vec<Value> { learning::my_courses(input) }
    fn open_lesson(input: IdOnly) -> Value { learning::open_lesson(input) }
    fn course_context(input: IdOnly) -> Value { learning::course_context(input) }
    fn lesson_context(input: IdOnly) -> Value { learning::lesson_context(input) }
    fn lesson_header(input: IdOnly) -> Value { learning::lesson_header(input) }
    fn complete_lesson(input: IdOnly) -> Value { learning::complete_lesson(input) }
    fn report_watch(input: learning::Watch) -> Value { learning::report_watch(input) }
    fn watch_here(input: learning::WatchHere) -> Value { learning::watch_here(input) }
    fn lesson_player(input: IdOnly) -> Value { learning::lesson_player(input) }
    fn rate_course(input: learning::Rate) -> Value { learning::rate_course(input) }
    fn my_profile(input: Empty) -> Value { learning::my_profile(input) }
    fn update_profile(input: learning::Profile) -> Value { learning::update_profile(input) }

    // ---- writing courses
    fn my_authored(input: courses::Mine) -> Vec<Value> { courses::my_authored(input) }
    fn author_header(input: IdOnly) -> Value { courses::author_header(input) }
    fn course_form(input: IdOnly) -> Value { courses::course_form(input) }
    fn create_course(input: courses::NewCourse) -> Value { courses::create_course(input) }
    fn update_course(input: courses::UpdateCourse) -> Value { courses::update_course(input) }
    fn delete_course(input: IdOnly) -> Value { courses::delete_course(input) }
    fn submit_for_review(input: IdOnly) -> Value { courses::submit_for_review(input) }

    // ---- moderating
    fn review_queue(input: Empty) -> Vec<Value> { courses::review_queue(input) }
    fn publish_course(input: IdOnly) -> Value { courses::publish_course(input) }
    fn send_back(input: courses::SendBack) -> Value { courses::send_back(input) }
    fn archive_course(input: IdOnly) -> Value { courses::archive_course(input) }
    fn restore_course(input: IdOnly) -> Value { courses::restore_course(input) }

    // ---- chapters and lessons
    fn chapter_rows(input: content::CourseOnly) -> Vec<Value> { content::chapter_rows(input) }
    fn lesson_rows(input: content::CourseOnly) -> Vec<Value> { content::lesson_rows(input) }
    fn add_chapter(input: content::NewChapter) -> Value { content::add_chapter(input) }
    fn get_chapter(input: IdOnly) -> Value { content::get_chapter(input) }
    fn update_chapter(input: content::SetChapter) -> Value { content::update_chapter(input) }
    fn delete_chapter(input: IdOnly) -> Value { content::delete_chapter(input) }
    fn chapter_up(input: IdOnly) -> Value { content::move_chapter(&input.id, -1) }
    fn chapter_down(input: IdOnly) -> Value { content::move_chapter(&input.id, 1) }
    fn add_lesson(input: content::NewLesson) -> Value { content::add_lesson(input) }
    fn lesson_form(input: IdOnly) -> Value { content::lesson_form(input) }
    fn update_lesson(input: content::SetLesson) -> Value { content::update_lesson(input) }
    fn delete_lesson(input: IdOnly) -> Value { content::delete_lesson(input) }
    fn restore_lesson(input: IdOnly) -> Value { content::restore_lesson(input) }
    fn lesson_up(input: IdOnly) -> Value { content::move_lesson(&input.id, -1) }
    fn lesson_down(input: IdOnly) -> Value { content::move_lesson(&input.id, 1) }

    // ---- teaching
    fn list_teachers(input: content::CourseOnly) -> Vec<Value> { content::list_teachers(input) }
    fn add_teacher(input: content::NewTeacher) -> Value { content::add_teacher(input) }
    fn remove_teacher(input: IdOnly) -> Value { content::remove_teacher(input) }
    fn people_list(input: Empty) -> Vec<Value> { content::people_list(input) }
    fn course_students(input: IdOnly) -> Vec<Value> { learning::course_students(input) }
    fn remove_learner(input: IdOnly) -> Value { learning::remove_learner(input) }
    fn enroll_user(input: learning::EnrolUser) -> Value { learning::enroll_user(input) }

    // ---- learners and parties
    fn learners(input: learning::LearnerSearch) -> Vec<Value> { learning::learners(input) }
    fn learner_form(input: IdOnly) -> Value { learning::learner_form(input) }
    fn list_parties(input: learning::PartySearch) -> Vec<Value> { learning::list_parties(input) }
    fn update_learner(input: learning::SetLearner) -> Value { learning::update_learner(input) }

    // ---- visitors with no account (the setting `guest_catalog`)
    fn public_courses(input: public::Search) -> Vec<Value> { public::public_courses(input) }
    fn public_categories(input: Empty) -> Vec<Value> { public::public_categories(input) }
    fn public_course(input: IdOnly) -> Value { public::public_course(input) }
    fn public_header(input: IdOnly) -> Value { public::public_header(input) }
    fn public_outline(input: IdOnly) -> Vec<Value> { public::public_outline(input) }
    fn public_lesson(input: IdOnly) -> Value { public::public_lesson(input) }

    // ---- the media guard
    fn can_read_media(input: content::MediaKey) -> Value { content::can_read_media(input) }
}
