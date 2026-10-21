//! Scoring. Pure functions, so every rule is tested without a database.

/// One option as it was asked.
#[derive(Debug, Clone, PartialEq)]
pub struct Opt {
    pub text: String,
    pub correct: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    AllOrNothing,
    Partial,
}

impl How {
    pub fn parse(text: &str) -> How {
        if text == "partial" {
            How::Partial
        } else {
            How::AllOrNothing
        }
    }
}

/// How an answer fared: the share of the marks earned (0 to 1) and the word for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Judged {
    pub share: f64,
    pub result: &'static str,
}

const BLANK: Judged = Judged { share: 0.0, result: "blank" };
const WRONG: Judged = Judged { share: 0.0, result: "wrong" };
const RIGHT: Judged = Judged { share: 1.0, result: "right" };

/// Lower case, trimmed, runs of spaces made one: how a short answer is compared.
pub fn normal(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn single(options: &[Opt], given: &str) -> Judged {
    let given = given.trim();
    if given.is_empty() {
        return BLANK;
    }
    if options.iter().any(|o| o.correct && o.text == given) {
        RIGHT
    } else {
        WRONG
    }
}

pub fn multiple(options: &[Opt], given: &[String], how: How) -> Judged {
    if given.is_empty() {
        return BLANK;
    }
    let correct: Vec<&Opt> = options.iter().filter(|o| o.correct).collect();
    if correct.is_empty() {
        return WRONG;
    }
    let mut chosen: Vec<&str> = given.iter().map(String::as_str).collect();
    chosen.sort_unstable();
    chosen.dedup();
    let right = chosen.iter().filter(|g| correct.iter().any(|o| o.text == **g)).count();
    let wrong = chosen.len() - right;
    match how {
        How::AllOrNothing => {
            if wrong == 0 && right == correct.len() {
                RIGHT
            } else {
                WRONG
            }
        }
        How::Partial => {
            let share = ((right as f64 - wrong as f64) / correct.len() as f64).clamp(0.0, 1.0);
            if (share - 1.0).abs() < 1e-9 {
                RIGHT
            } else if share > 0.0 {
                Judged { share, result: "partly" }
            } else {
                WRONG
            }
        }
    }
}

pub fn short_answer(accepted: &[String], given: &str) -> Judged {
    let given = normal(given);
    if given.is_empty() {
        return BLANK;
    }
    if accepted.iter().any(|a| normal(a) == given) {
        RIGHT
    } else {
        WRONG
    }
}

/// The marks one answer earns. A wrong answer, with negative marking on, loses a quarter of the question's marks.
pub fn marks(judged: Judged, out_of: f64, negative: bool) -> f64 {
    if negative && judged.result == "wrong" {
        return -out_of / 4.0;
    }
    judged.share * out_of
}

/// The attempt's total: never below zero.
pub fn total(parts: &[f64]) -> f64 {
    parts.iter().sum::<f64>().max(0.0)
}

/// Whole percent, rounded down (a tiny allowance for sums like 0.1 + 0.2).
pub fn percent(score: f64, out_of: f64) -> i64 {
    if out_of <= 0.0 {
        return 0;
    }
    ((score / out_of) * 100.0 + 1e-9).floor() as i64
}

pub fn passed(percent: i64, pass_percent: i64) -> bool {
    percent >= pass_percent
}

/// Which questions to ask and in what order. `seed` makes the choice repeatable for a test and different for every attempt.
pub fn pick(count: usize, draw: usize, shuffle: bool, seed: u64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count).collect();
    if shuffle || (draw > 0 && draw < count) {
        let mut state = seed | 1;
        for i in (1..order.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            order.swap(i, (state % (i as u64 + 1)) as usize);
        }
    }
    if draw > 0 && draw < count {
        order.truncate(draw);
        if !shuffle {
            order.sort_unstable();
        }
    }
    order
}

/// A repeatable number from some text (the user, the quiz, the attempt number and the time).
pub fn seed_of(text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(list: &[(&str, bool)]) -> Vec<Opt> {
        list.iter().map(|(t, c)| Opt { text: t.to_string(), correct: *c }).collect()
    }

    fn given(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_single_answer_is_right_wrong_or_blank() {
        let o = opts(&[("a", false), ("b", true), ("c", false)]);
        assert_eq!(single(&o, "b").result, "right");
        assert_eq!(single(&o, "a").result, "wrong");
        assert_eq!(single(&o, "  ").result, "blank");
        assert_eq!(single(&o, "zzz").result, "wrong");
    }

    #[test]
    fn several_answers_all_or_nothing() {
        let o = opts(&[("a", true), ("b", true), ("c", false), ("d", false)]);
        assert_eq!(multiple(&o, &given(&["a", "b"]), How::AllOrNothing).result, "right");
        assert_eq!(multiple(&o, &given(&["a"]), How::AllOrNothing).result, "wrong");
        assert_eq!(multiple(&o, &given(&["a", "b", "c"]), How::AllOrNothing).result, "wrong");
        assert_eq!(multiple(&o, &given(&[]), How::AllOrNothing).result, "blank");
        assert_eq!(multiple(&o, &given(&["b", "a", "a"]), How::AllOrNothing).result, "right", "order and repeats do not matter");
    }

    #[test]
    fn several_answers_partial_credit() {
        let o = opts(&[("a", true), ("b", true), ("c", false), ("d", false)]);
        assert_eq!(multiple(&o, &given(&["a", "b"]), How::Partial).share, 1.0);
        assert_eq!(multiple(&o, &given(&["a"]), How::Partial), Judged { share: 0.5, result: "partly" });
        assert_eq!(multiple(&o, &given(&["a", "c"]), How::Partial).share, 0.0, "one right and one wrong earns nothing");
        assert_eq!(multiple(&o, &given(&["c", "d"]), How::Partial).result, "wrong");
        assert_eq!(multiple(&o, &given(&["a", "b", "c"]), How::Partial).share, 0.5);
    }

    #[test]
    fn short_answers_ignore_case_and_spacing() {
        let accepted = given(&["Lagos", "the city of lagos"]);
        assert_eq!(short_answer(&accepted, "  lagos ").result, "right");
        assert_eq!(short_answer(&accepted, "The  City of   LAGOS").result, "right");
        assert_eq!(short_answer(&accepted, "abuja").result, "wrong");
        assert_eq!(short_answer(&accepted, "").result, "blank");
    }

    #[test]
    fn a_wrong_answer_can_cost_a_quarter_but_a_blank_costs_nothing() {
        assert_eq!(marks(WRONG, 4.0, true), -1.0);
        assert_eq!(marks(WRONG, 4.0, false), 0.0);
        assert_eq!(marks(BLANK, 4.0, true), 0.0);
        assert_eq!(marks(RIGHT, 4.0, true), 4.0);
        assert_eq!(marks(Judged { share: 0.5, result: "partly" }, 4.0, true), 2.0);
    }

    #[test]
    fn the_total_never_goes_below_zero() {
        assert_eq!(total(&[1.0, -1.0, -1.0]), 0.0);
        assert_eq!(total(&[2.0, 1.5]), 3.5);
    }

    #[test]
    fn percent_rounds_down_and_the_pass_mark_is_inclusive() {
        assert_eq!(percent(2.0, 3.0), 66);
        assert_eq!(percent(0.1 + 0.2, 0.6), 50);
        assert_eq!(percent(0.0, 0.0), 0);
        assert!(passed(50, 50));
        assert!(!passed(49, 50));
    }

    #[test]
    fn picking_keeps_all_questions_in_order_unless_told_otherwise() {
        assert_eq!(pick(4, 0, false, 7), vec![0, 1, 2, 3]);
        let shuffled = pick(6, 0, true, 7);
        let mut sorted = shuffled.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(pick(6, 0, true, 7), shuffled, "the same seed gives the same order");
    }

    #[test]
    fn drawing_takes_some_questions_without_repeats() {
        let drawn = pick(10, 3, false, 99);
        assert_eq!(drawn.len(), 3);
        assert!(drawn.windows(2).all(|w| w[0] < w[1]), "kept in their own order when not shuffling");
        let mut other = pick(10, 3, false, 100);
        other.sort_unstable();
        other.dedup();
        assert_eq!(other.len(), 3);
        assert_eq!(pick(3, 5, false, 1), vec![0, 1, 2], "asking for more than there are takes all");
    }
}
