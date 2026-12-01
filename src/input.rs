//! A new task from what was typed: text, and maybe a due date at the end.

use chrono::NaiveDate;

use crate::{date, tags};

pub struct Parsed {
    pub text: String,
    pub due: Option<NaiveDate>,
    /// Repeat every so many weeks (the weekday is the one of the due date).
    pub every: Option<u32>,
}

/// The due date comes last (`#topic` and `@person` may follow it).
/// That way “cancel appointment tomorrow” stays text without a date, while
/// “prepare presentation tomorrow” is due tomorrow.
pub fn parse_new(input: &str, today: NaiveDate) -> Parsed {
    parse(input, today, 1)
}

/// Like `parse_new`, but the date may stand alone: `focus ändern 4 morgen`.
pub fn parse_change(input: &str, today: NaiveDate) -> Parsed {
    parse(input, today, 0)
}

fn parse(input: &str, today: NaiveDate, min_words: usize) -> Parsed {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let words: Vec<usize> = (0..tokens.len())
        .filter(|&i| !tags::is_tag(tokens[i], '#') && !tags::is_tag(tokens[i], '@'))
        .collect();
    // First a repeat (“jeden montag”, “alle 2 wochen am freitag”) …
    for k in (1..=5).rev() {
        if words.len() < k + min_words {
            continue;
        }
        let tail = &words[words.len() - k..];
        let phrase: Vec<String> = tail.iter().map(|&i| tokens[i].to_string()).collect();
        if let Some((every, due)) = date::parse_recurrence(&phrase, today) {
            return Parsed {
                text: without(&tokens, tail),
                due: Some(due),
                every: Some(every),
            };
        }
    }
    // … otherwise a single date.
    for k in (1..=4).rev() {
        // When writing a task down, at least one word must remain as text.
        if words.len() < k + min_words {
            continue;
        }
        let tail = &words[words.len() - k..];
        let phrase: Vec<String> = tail.iter().map(|&i| tokens[i].to_string()).collect();
        if let Some(due) = date::parse_phrase(&phrase, today) {
            return Parsed {
                text: without(&tokens, tail),
                due: Some(due),
                every: None,
            };
        }
    }
    Parsed {
        text: tokens.join(" "),
        due: None,
        every: None,
    }
}

fn without(tokens: &[&str], skip: &[usize]) -> String {
    (0..tokens.len())
        .filter(|i| !skip.contains(i))
        .map(|i| tokens[i])
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 26).unwrap()
    }

    fn p(s: &str) -> (String, Option<String>) {
        let r = parse_new(s, today());
        (r.text, r.due.map(date::to_file))
    }

    #[test]
    fn a_date_at_the_end_is_recognized() {
        assert_eq!(
            p("Präsentation vorbereiten #arbeit morgen"),
            (
                "Präsentation vorbereiten #arbeit".into(),
                Some("27.11.2026".into())
            )
        );
        assert_eq!(
            p("Bericht abgeben bis 3.12. #arbeit"),
            ("Bericht abgeben #arbeit".into(), Some("03.12.2026".into()))
        );
        assert_eq!(
            p("Urlaub buchen in 2 wochen"),
            ("Urlaub buchen".into(), Some("10.12.2026".into()))
        );
    }

    #[test]
    fn a_date_in_the_middle_of_the_sentence_stays_text() {
        assert_eq!(
            p("Termin morgen absagen"),
            ("Termin morgen absagen".into(), None)
        );
        assert_eq!(
            p("Mit @anna Urlaub abstimmen #familie"),
            ("Mit @anna Urlaub abstimmen #familie".into(), None)
        );
    }

    #[test]
    fn a_date_alone_is_no_task() {
        assert_eq!(p("morgen"), ("morgen".into(), None));
    }

    #[test]
    fn repeat_at_the_end() {
        let r = parse_new("Wochenplan schreiben #arbeit jeden montag", today());
        assert_eq!(r.text, "Wochenplan schreiben #arbeit");
        assert_eq!(r.every, Some(1));
        assert_eq!(r.due.map(date::to_file), Some("30.11.2026".into()));
        let r = parse_new("Pflanzen gießen alle 2 wochen am freitag", today());
        assert_eq!(r.text, "Pflanzen gießen");
        assert_eq!(r.every, Some(2));
        let r = parse_change("alle 4 wochen montag", today());
        assert_eq!(r.text, "");
        assert_eq!(r.every, Some(4));
    }

    #[test]
    fn edit_allows_a_date_on_its_own() {
        let r = parse_change("morgen", today());
        assert_eq!(r.text, "");
        assert_eq!(r.due.map(date::to_file), Some("27.11.2026".into()));
        let r = parse_change("#haus in 2 wochen", today());
        assert_eq!(r.text, "#haus");
        assert!(r.due.is_some());
    }
}
