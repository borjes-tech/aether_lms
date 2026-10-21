//! Quizzes and assignments for the courses of the learning plugin.

mod attempts;
mod common;
mod marking;
mod questions;
mod quizzes;
mod score;
mod work;

use aether_sdk::prelude::*;
use common::{IdOnly, LessonOnly};

handler! {
    // ---- the question bank
    fn save_question(input: questions::SaveQuestion) -> Value { questions::save_question(input) }
    fn get_question(input: IdOnly) -> Value { questions::get_question(input) }
    fn delete_question(input: IdOnly) -> Value { questions::delete_question(input) }
    fn question_list(input: questions::Bank) -> Vec<Value> { questions::question_list(input) }
    fn banks(input: Value) -> Vec<Value> { questions::banks(input) }
    fn bank_header(input: IdOnly) -> Value { questions::bank_header(input) }

    // ---- quizzes
    fn save_quiz(input: quizzes::SaveQuiz) -> Value { quizzes::save_quiz(input) }
    fn quiz_form(input: LessonOnly) -> Value { quizzes::quiz_form(input) }
    fn quiz_header(input: LessonOnly) -> Value { quizzes::quiz_header(input) }
    fn quiz_question_rows(input: LessonOnly) -> Vec<Value> { quizzes::quiz_question_rows(input) }
    fn add_quiz_question(input: quizzes::AddToQuiz) -> Value { quizzes::add_quiz_question(input) }
    fn remove_quiz_question(input: IdOnly) -> Value { quizzes::remove_quiz_question(input) }
    fn quiz_question_up(input: IdOnly) -> Value { quizzes::move_quiz_question(&input.id, -1) }
    fn quiz_question_down(input: IdOnly) -> Value { quizzes::move_quiz_question(&input.id, 1) }
    fn question_choices(input: LessonOnly) -> Vec<Value> { quizzes::question_choices(input) }
    fn quiz_attempts(input: LessonOnly) -> Vec<Value> { quizzes::quiz_attempts(input) }
    fn quiz_stats(input: LessonOnly) -> Value { quizzes::quiz_stats(input) }

    // ---- taking a quiz
    fn quiz_intro(input: LessonOnly) -> Value { attempts::quiz_intro(input) }
    fn my_attempts(input: LessonOnly) -> Vec<Value> { attempts::my_attempts(input) }
    fn start_attempt(input: LessonOnly) -> Value { attempts::start_attempt(input) }
    fn attempt_questionnaire(input: attempts::AttemptOnly) -> Value { attempts::attempt_questionnaire(input) }
    fn save_answer(input: attempts::SaveAnswer) -> Value { attempts::save_answer(input) }
    fn submit_attempt(input: attempts::Submit) -> Value { attempts::submit_attempt(input) }
    fn report_violation(input: attempts::Violation) -> Value { attempts::report_violation(input) }
    fn review_attempt(input: attempts::AttemptOnly) -> Value { attempts::review_attempt(input) }
    fn attempt_sweep(input: Value) -> Value { attempts::attempt_sweep(input) }
    fn lesson_passed(input: LessonOnly) -> bool { attempts::lesson_passed(input) }

    // ---- assignments
    fn save_assignment(input: work::SaveAssignment) -> Value { work::save_assignment(input) }
    fn assignment_form(input: LessonOnly) -> Value { work::assignment_form(input) }
    fn assignment_view(input: LessonOnly) -> Value { work::assignment_view(input) }
    fn submit_work(input: work::SubmitWork) -> Value { work::submit_work(input) }
    fn submissions(input: LessonOnly) -> Vec<Value> { work::submissions(input) }
    fn submission_form(input: IdOnly) -> Value { work::submission_form(input) }
    fn grade_submission(input: work::Grade) -> Value { work::grade_submission(input) }

    // ---- marking
    fn marking_queue(input: Value) -> Vec<Value> { marking::marking_queue(input) }
    fn work_queue(input: Value) -> Vec<Value> { marking::work_queue(input) }
    fn answer_to_mark(input: IdOnly) -> Value { marking::answer_to_mark(input) }
    fn mark_answer(input: marking::Mark) -> Value { marking::mark_answer(input) }

    // ---- the media guard
    fn can_read_media(input: work::MediaKey) -> Value { work::can_read_media(input) }
}
