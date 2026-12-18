//! Completion with the Tab key (zsh).
//!
//! On every Tab the shell asks `focus _complete <words so far>` and gets
//! `group<Tab>value<Tab>shown` per line back. That way completion always knows
//! the current numbers, topics and people without a list of its own. zsh shows
//! consecutive lines of the same group under one heading, in exactly this
//! order.

use std::path::Path;

use crate::store::{Status, Store, Task};
use crate::{date, i18n, tags, term, tr, trs};

/// One suggestion: under which heading, what gets inserted, what is shown.
pub struct Item {
    pub group: String,
    pub value: String,
    pub shown: String,
}

fn item(group: &str, value: impl Into<String>, shown: impl Into<String>) -> Item {
    Item {
        group: group.to_string(),
        value: value.into(),
        shown: shown.into(),
    }
}

/// Value on the left, explanation next to it – as in the help.
fn described(group: &str, value: &str, what: &str) -> Item {
    item(group, value, format!("{value:<16}{what}"))
}

/// The commands for the Tab key, in the chosen language.
fn commands() -> &'static [(&'static str, &'static str, &'static str)] {
    if i18n::en() { COMMANDS_EN } else { COMMANDS }
}

const COMMANDS_EN: &[(&str, &str, &str)] = &[
    ("For today", "+", "write down a task"),
    ("For today", "today", "put a task on today"),
    ("For today", "done", "check off a task"),
    ("For today", "later", "take a task off today"),
    ("For today", "now", "just one task, with a clock"),
    ("For today", "plan", "candidates for today, by due date"),
    ("View", "all", "all tasks in four quadrants"),
    ("View", "agenda", "everything with a due date, by day"),
    ("View", "topics", "your topics"),
    ("View", "people", "everyone with open tasks"),
    ("View", "waiting", "everything that's with others"),
    ("View", "search", "find tasks and topic notes"),
    ("View", "archive", "done and dropped, 14 days"),
    ("Change", "edit", "change text, topic, person or date"),
    ("Change", "delegate", "hand a task to someone"),
    ("Change", "drop", "drop a task"),
    ("Change", "restore", "bring back from the archive"),
    ("Change", "review", "go through what got stuck"),
    ("Change", "list", "gather tasks for a meeting"),
    ("Notes", "note", "note or link for a task or topic"),
    ("Notes", "open", "open a link from the notes"),
    ("File and setup", "file", "open or move the task file"),
    (
        "File and setup",
        "mobile",
        "a page for your phone, a file for new tasks",
    ),
    ("File and setup", "setup", "language, shortcut and Tab key"),
    ("File and setup", "web", "Focus in a browser tab"),
    ("File and setup", "uninstall", "remove Focus"),
    ("File and setup", "help", "all commands"),
    (
        "File and setup",
        "manual",
        "the whole manual, also for a keyword",
    ),
];

const COMMANDS: &[(&str, &str, &str)] = &[
    ("Für heute", "+", "Aufgabe aufschreiben"),
    ("Für heute", "heute", "Aufgabe auf heute legen"),
    ("Für heute", "fertig", "Aufgabe abhaken"),
    ("Für heute", "später", "Aufgabe von heute nehmen"),
    ("Für heute", "jetzt", "nur eine Aufgabe, mit Uhr"),
    (
        "Für heute",
        "planen",
        "Kandidaten für heute, nach Fälligkeit",
    ),
    ("Ansehen", "alles", "alle Aufgaben in vier Feldern"),
    ("Ansehen", "termine", "alles mit Termin, nach Tagen"),
    ("Ansehen", "themen", "deine Themen"),
    ("Ansehen", "personen", "alle Personen mit offenen Aufgaben"),
    ("Ansehen", "warten", "alles, was bei anderen liegt"),
    ("Ansehen", "suche", "Aufgaben und Notizen an Themen finden"),
    ("Ansehen", "archiv", "Erledigtes und Gestrichenes, 14 Tage"),
    ("Ändern", "ändern", "Text, Thema, Person oder Termin ändern"),
    ("Ändern", "abgeben", "Aufgabe an jemanden geben"),
    ("Ändern", "streichen", "Aufgabe streichen"),
    ("Ändern", "zurück", "aus dem Archiv zurückholen"),
    ("Ändern", "aufräumen", "Liegengebliebenes durchgehen"),
    ("Ändern", "liste", "Aufgaben für einen Termin sammeln"),
    ("Notizen", "notiz", "Notiz oder Link zu Aufgabe oder Thema"),
    ("Notizen", "öffnen", "Link aus den Notizen öffnen"),
    (
        "Datei und Einrichtung",
        "datei",
        "Aufgabendatei öffnen oder verschieben",
    ),
    (
        "Datei und Einrichtung",
        "unterwegs",
        "Seite fürs Handy, Datei für Neues",
    ),
    (
        "Datei und Einrichtung",
        "einrichten",
        "Sprache, Kurzbefehl und Tab-Taste",
    ),
    ("Datei und Einrichtung", "web", "Focus im Browser-Tab"),
    ("Datei und Einrichtung", "deinstallieren", "Focus entfernen"),
    ("Datei und Einrichtung", "hilfe", "alle Befehle"),
    (
        "Datei und Einrichtung",
        "anleitung",
        "die ganze Anleitung, auch zu einem Stichwort",
    ),
];

/// Instead of our own suggestions: the shell should offer folders and files.
const FILES: &str = "__dateien__";
/// Only shown, never inserted: for places where the next word is free text.
const HINT: &str = "__hinweis__";

fn hint(text: &str) -> Item {
    item("", HINT, text)
}

/// Suggestions for the last word in `words` (it may be empty).
pub fn candidates(store: &Store, words: &[String]) -> Vec<Item> {
    let (prev, cur) = match words.split_last() {
        Some((cur, prev)) => (prev, cur.as_str()),
        None => (&[][..], ""),
    };
    // English commands use the German names internally.
    let Some(first) = prev.first().map(|s| i18n::canonical(s)) else {
        if cur.starts_with('@') {
            return persons(store);
        }
        if cur.starts_with('#') {
            return topics_or_none(store);
        }
        return commands()
            .iter()
            .map(|(g, c, d)| described(g, c, d))
            .collect();
    };
    let mentioned: Vec<u32> = prev[1..].iter().filter_map(|w| w.parse().ok()).collect();
    let nrs = |filter: &dyn Fn(&Task) -> bool| -> Vec<Item> {
        numbers(store, |t| filter(t) && !mentioned.contains(&t.nr))
    };
    match first.as_str() {
        "heute" => {
            if prev.last().is_some_and(|w| i18n::word(w) == "statt") {
                return nrs(&|t| t.status == Status::Today);
            }
            let mut v = nrs(&|t| t.status != Status::Today);
            if prev.len() == 2 && store.today_open().len() >= crate::store::today_limit() {
                v.insert(
                    0,
                    described(
                        "",
                        trs!("statt", "instead"),
                        trs!(
                            "eine Aufgabe von heute dafür herunter",
                            "take a task off today for it"
                        ),
                    ),
                );
            }
            v
        }
        "fertig" | "erledigt" | "streichen" | "löschen" | "loeschen" => nrs(&|_| true),
        "später" | "spaeter" => nrs(&|t| t.status == Status::Today),
        "zurück" | "zurueck" | "rückgängig" => archived(store, &mentioned),
        "archiv" if prev.len() == 1 => vec![described(
            "",
            trs!("löschen", "delete"),
            trs!(
                "endgültig löschen: einzelne oder alle",
                "delete for good: single tasks or all"
            ),
        )],
        "archiv" if prev.len() >= 2 && i18n::word(&prev[1]) == "löschen" => {
            let mut v = Vec::new();
            if prev.len() == 2 {
                v.push(described(
                    "",
                    trs!("alle", "all"),
                    trs!(
                        "alles im Archiv endgültig löschen",
                        "delete everything in the archive for good"
                    ),
                ));
            }
            v.extend(archived(store, &mentioned));
            v
        }
        "liste" | "listen" if prev.len() == 1 => {
            // A new name can't be completed, so say how to make a list.
            let mut v = vec![hint(trs!(
                "neue Liste: focus liste <Name> bis <Termin>",
                "new list: focus list <name> until <date>"
            ))];
            v.extend(store.lists.iter().map(|l| {
                described(
                    "",
                    &l.name,
                    &tr!("bis {}", "until {}", crate::list::until_label(l.until)),
                )
            }));
            v
        }
        "liste" | "listen" => match crate::list::find(store, &prev[1]) {
            // A new list needs its date first.
            None if prev.len() == 2 => {
                let mut v = vec![described(
                    "",
                    trs!("bis", "until"),
                    trs!("bis wann die Liste gilt", "how long the list lasts"),
                )];
                v.extend(list_dates(store.today, &prev[2..], cur));
                v
            }
            None => list_dates(store.today, &prev[2..], cur),
            Some(i) => {
                let on = &store.lists[i].nrs;
                if prev.len() >= 3 && i18n::word(&prev[2]) == "ohne" {
                    return nrs(&|t| on.contains(&t.nr));
                }
                let mut v = Vec::new();
                if prev.len() == 2 {
                    v.push(described(
                        "",
                        trs!("ohne", "without"),
                        trs!("Aufgabe herausnehmen", "take a task off"),
                    ));
                    v.push(described(
                        "",
                        trs!("löschen", "delete"),
                        trs!("Liste jetzt löschen", "delete the list now"),
                    ));
                }
                v.extend(nrs(&|t| !on.contains(&t.nr)));
                v
            }
        },
        "jetzt" if prev.len() == 1 => nrs(&|t| t.status != Status::Waiting),
        "abgeben" if prev.len() == 1 => nrs(&|t| t.status != Status::Waiting),
        "abgeben" if prev.len() == 2 => persons(store),
        "themen" | "thema" if prev.len() == 1 => vec![
            described(
                "",
                trs!("ordnen", "order"),
                trs!("die wichtigen Themen wählen", "pick the important topics"),
            ),
            described(
                "",
                trs!("umbenennen", "rename"),
                trs!(
                    "ein Thema umbenennen oder zusammenlegen",
                    "rename or merge a topic"
                ),
            ),
        ],
        "themen" | "thema" if prev.len() == 2 && i18n::word(&prev[1]) == "umbenennen" => {
            bare(topics(store))
        }
        "themen" | "thema" if i18n::word(&prev[1]) == "ordnen" => {
            let given = &prev[2..];
            let mut v: Vec<Item> = store
                .numbered_topics()
                .iter()
                .enumerate()
                .map(|(i, n)| (i + 1, n))
                .filter(|(i, _)| !given.contains(&i.to_string()))
                .map(|(i, n)| {
                    let g = if store.important.contains(n) {
                        trs!("Wichtig", "Important")
                    } else {
                        trs!("Weitere", "More")
                    };
                    described(g, &i.to_string(), &tags::topic_label(n))
                })
                .collect();
            if given.len() == 1 && given[0].parse::<usize>().is_ok() {
                v.push(described(
                    "",
                    trs!("statt", "instead"),
                    trs!("gegen ein wichtiges tauschen", "swap for an important one"),
                ));
            }
            v
        }
        "notiz" | "notizen" if prev.len() == 1 => note_targets(store, cur, false),
        "notiz" | "notizen" if prev.len() == 2 && prev[1].contains('.') => {
            vec![described(
                "",
                trs!("löschen", "delete"),
                trs!("diese Notiz löschen", "delete this note"),
            )]
        }
        "öffnen" | "oeffnen" | "link" if prev.len() == 1 => note_targets(store, cur, true),
        "datei" if prev.len() == 1 => {
            vec![described(
                "",
                trs!("verschieben", "move"),
                trs!("an einen anderen Ort legen", "move it somewhere else"),
            )]
        }
        "datei" if prev.len() == 2 => vec![item("", FILES, "")],
        "unterwegs" if prev.len() == 1 => {
            let words = [
                (trs!("aus", "off"), trs!("abschalten", "turn off")),
                (
                    trs!("abgleichen", "sync"),
                    trs!("jetzt mit dem Link abgleichen", "sync with the link now"),
                ),
            ];
            let typed = cur.to_lowercase();
            let hits: Vec<Item> = words
                .iter()
                .filter(|(w, _)| !cur.is_empty() && w.starts_with(&typed))
                .map(|(w, what)| described("", w, what))
                .collect();
            if hits.is_empty() {
                vec![item("", FILES, "")]
            } else {
                hits
            }
        }
        "ändern" | "aendern" | "bearbeiten" if prev.len() == 1 => nrs(&|_| true),
        "ändern" | "aendern" | "bearbeiten" => {
            if cur.starts_with('#') {
                topics_or_none(store)
            } else if cur.starts_with('@') {
                persons(store)
            } else if prev.last().is_some_and(|w| i18n::word(w) == "ohne") {
                let g = trs!("Entfernen", "Remove");
                let mut v = vec![
                    described(
                        g,
                        trs!("termin", "date"),
                        trs!("Termin entfernen", "remove the date"),
                    ),
                    described(
                        g,
                        trs!("thema", "topic"),
                        trs!("Thema entfernen", "remove the topic"),
                    ),
                    described(
                        g,
                        trs!("wiederholung", "repeat"),
                        trs!("Wiederholung beenden", "end the repeat"),
                    ),
                ];
                v.extend(persons(store));
                v
            } else {
                let mut v = dates(store.today, &prev[2..], cur);
                let no = trs!("ohne", "no");
                if no.starts_with(&cur.to_lowercase()) {
                    v.insert(
                        0,
                        described(
                            trs!("Entfernen", "Remove"),
                            no,
                            trs!("etwas entfernen", "remove something"),
                        ),
                    );
                }
                v
            }
        }
        f if f == "neu" || f.starts_with('+') => {
            // Without text there's nothing yet a due date could belong to.
            let has_text = prev.len() > 1 || prev[0].len() > 1;
            if cur.starts_with('#') {
                topics(store)
            } else if cur.starts_with('@') {
                persons(store)
            } else if has_text || !cur.is_empty() {
                dates(store.today, &prev[1..], cur)
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

/// Without the leading `#`, for `focus themen umbenennen`.
fn bare(items: Vec<Item>) -> Vec<Item> {
    items
        .into_iter()
        .map(|mut i| {
            i.value = i.value.trim_start_matches('#').to_string();
            i
        })
        .collect()
}

/// “Mo 1.12.” · “Mon Dec 1” – short, so it fits next to the word.
fn day(d: jiff::civil::Date) -> String {
    let wd = date::weekday(d);
    let n = if i18n::en() { 3 } else { 2 };
    format!("{} {}", &wd[..n], date::short(d))
}

const WEEKDAY_WORDS: [&str; 7] = [
    "montag",
    "dienstag",
    "mittwoch",
    "donnerstag",
    "freitag",
    "samstag",
    "sonntag",
];
const WEEKDAY_WORDS_EN: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

fn weekday_words() -> [&'static str; 7] {
    if i18n::en() {
        WEEKDAY_WORDS_EN
    } else {
        WEEKDAY_WORDS
    }
}

/// Due dates for the Tab key: what the date grammar allows at this point,
/// with the day next to it. Step by step: after `jeden` the weekdays, after
/// `alle` a number, after `alle 2` “wochen”, after `in 2` days/weeks/months.
/// The date is computed by the same function that later reads the due date –
/// so suggestion and result always match.
fn dates(today: jiff::civil::Date, before: &[String], cur: &str) -> Vec<Item> {
    let low: Vec<String> = before.iter().map(|w| w.to_lowercase()).collect();
    let tail = |n: usize| -> Vec<String> { low[low.len().saturating_sub(n)..].to_vec() };
    let with = |n: usize, w: &str| -> Vec<String> {
        let mut v = tail(n);
        v.push(w.to_string());
        v
    };
    let repeats = trs!("Wiederholungen", "Repeats");
    let dates = trs!("Termine", "Dates");
    let since = |d| tr!("ab {}", "from {}", day(d));
    let en = i18n::en();

    // Weekdays after a started repeat: `jeden`, `alle 2 wochen`, `every 2 weeks`.
    let weekdays_after = |n: usize| -> Vec<Item> {
        weekday_words()
            .iter()
            .filter_map(|wd| {
                let (_, d) = date::parse_recurrence(&with(n, wd), today)?;
                Some(described(repeats, wd, &since(d)))
            })
            .collect()
    };
    let numbers = |make: &dyn Fn(&str) -> String, from: u32| -> Vec<Item> {
        (from..from + 3)
            .map(|n| n.to_string())
            .map(|n| {
                let what = make(&n);
                described(repeats, &n, &what)
            })
            .collect()
    };
    let is_count =
        |w: &str| date::parse_phrase(&["in".into(), w.into(), "tage".into()], today).is_some();

    let items: Vec<Item> = match tail(3)
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        // After `jeden` / `every`: the weekdays (and more in English).
        [.., "jeden"] => weekdays_after(1),
        [.., "jede"] => vec![described(
            repeats,
            "woche",
            &tr!("jede woche, ab heute", "every week"),
        )],
        [.., "every"] => {
            let mut v = weekdays_after(1);
            v.push(described(repeats, "week", "every week"));
            v.push(described(repeats, "other", "every other week"));
            v.extend(numbers(&|n| format!("every {n} weeks"), 2));
            v
        }
        [.., "every", "other"] => vec![described(repeats, "week", "every other week")],
        // After `alle` a number, then “wochen”, then the weekday.
        [.., "alle"] => numbers(&|n| format!("alle {n} wochen"), 2),
        [.., "alle", n] | [.., "every", n] if is_count(n) => {
            let w = if en { "weeks" } else { "wochen" };
            let what = date::parse_recurrence(&with(2, w), today)
                .map(|(_, d)| since(d))
                .unwrap_or_default();
            vec![described(repeats, w, &what)]
        }
        [.., "alle", _, "wochen" | "woche"] | [.., "every", _, "weeks" | "week"] => {
            weekdays_after(3)
        }
        [.., "jede", "woche"] | [.., "every", "week"] => weekdays_after(2),
        // `in 2 tagen` …
        [.., "in"] => numbers(
            &|n| {
                if n == "1" {
                    tr!("in 1 tag, woche oder monat", "in 1 day, week or month")
                } else {
                    tr!(
                        "in {n} tagen, wochen oder monaten",
                        "in {n} days, weeks or months"
                    )
                }
            },
            1,
        )
        .into_iter()
        .map(|mut i| {
            i.group = dates.into();
            i
        })
        .collect(),
        [.., "in", n] if is_count(n) => {
            let one = *n == "1";
            let units: [&str; 3] = match (en, one) {
                (true, true) => ["day", "week", "month"],
                (true, false) => ["days", "weeks", "months"],
                (false, true) => ["tag", "woche", "monat"],
                (false, false) => ["tagen", "wochen", "monaten"],
            };
            units
                .iter()
                .filter_map(|u| {
                    let d = date::parse_phrase(&with(2, u), today)?;
                    Some(described(dates, u, &day(d)))
                })
                .collect()
        }
        // `nächste woche`, `nächsten freitag`
        [.., n] if matches!(*n, "nächste" | "nächsten" | "nächster" | "next") => {
            let week = if en { "week" } else { "woche" };
            std::iter::once(week)
                .chain(weekday_words())
                .filter_map(|w| {
                    let d = date::parse_phrase(&with(1, w), today)?;
                    Some(described(dates, w, &day(d)))
                })
                .collect()
        }
        _ => {
            // If a complete due date is already at the end, nothing more is added.
            let done = (1..=4).any(|n| {
                n <= low.len()
                    && (date::parse_recurrence(&tail(n), today).is_some()
                        || (n <= 3 && date::parse_phrase(&tail(n), today).is_some()))
            });
            if done && cur.is_empty() {
                return Vec::new();
            }
            first_dates(today, en)
        }
    };
    let c = cur.to_lowercase();
    items
        .into_iter()
        .filter(|i| i.value.to_lowercase().starts_with(&c))
        .collect()
}

/// Like `dates`, without repeats: a list lasts until one day.
fn list_dates(today: jiff::civil::Date, before: &[String], cur: &str) -> Vec<Item> {
    let repeats = trs!("Wiederholungen", "Repeats");
    dates(today, before, cur)
        .into_iter()
        .filter(|i| i.group != repeats)
        .collect()
}

/// The first step: fixed days, weekdays, then the beginnings of longer dates.
fn first_dates(today: jiff::civil::Date, en: bool) -> Vec<Item> {
    let dates = trs!("Termine", "Dates");
    let repeats = trs!("Wiederholungen", "Repeats");
    let fixed: &[&str] = if en {
        &["today", "tomorrow"]
    } else {
        &["heute", "morgen", "übermorgen"]
    };
    let weekend = if en { "weekend" } else { "wochenende" };
    let dated = |w: &'static str| date::parse_phrase(&[w.to_string()], today).map(|d| (d, w));
    // The weekdays in the order they come: from today.
    let mut days: Vec<_> = weekday_words().iter().filter_map(|w| dated(w)).collect();
    days.sort();
    let mut v: Vec<Item> = fixed
        .iter()
        .filter_map(|w| dated(w))
        .chain(days)
        .chain(dated(weekend))
        .map(|(d, w)| described(dates, w, &day(d)))
        .collect();
    if en {
        v.push(described(dates, "next", "next week · next friday"));
        v.push(described(
            dates,
            "in",
            "in 3 days · in 2 weeks · in 1 month",
        ));
        v.push(described(
            repeats,
            "every",
            "every monday · every 2 weeks friday",
        ));
    } else {
        v.push(described(
            dates,
            "nächste",
            "nächste woche · nächsten freitag",
        ));
        v.push(described(
            dates,
            "in",
            "in 3 tagen · in 2 wochen · in 1 monat",
        ));
        v.push(described(repeats, "jeden", "jeden montag"));
        v.push(described(repeats, "alle", "alle 2 wochen freitag"));
    }
    v
}

/// Numbers with text, grouped the way you think: today, urgent, per topic
/// (important ones first), no topic, with others – within each by due date.
fn numbers(store: &Store, keep: impl Fn(&Task) -> bool) -> Vec<Item> {
    let today = store.today;
    let group = |t: &Task| -> (usize, String) {
        if t.status == Status::Today {
            return (0, tr!("Heute", "Today"));
        }
        if t.status == Status::Waiting {
            return (usize::MAX, tr!("Bei anderen", "With others"));
        }
        if store.is_urgent(t) {
            return (1, tr!("Dringend", "Urgent"));
        }
        match store.topic_name(t) {
            Some(name) if store.is_important(t) => (
                2 + store.topic_rank(t),
                tr!("{} · wichtig", "{} · important", tags::topic_label(&name)),
            ),
            Some(name) => (2 + store.topic_rank(t), tags::topic_label(&name)),
            None => (usize::MAX - 1, tr!("Ohne Thema", "No topic")),
        }
    };
    let mut tasks: Vec<(&Task, (usize, String))> = store
        .tasks
        .iter()
        .filter(|t| t.is_active() && keep(t))
        .map(|t| (t, group(t)))
        .collect();
    tasks.sort_by(|(a, ga), (b, gb)| {
        (ga.0, &ga.1, a.due.is_none(), a.due, a.nr).cmp(&(
            gb.0,
            &gb.1,
            b.due.is_none(),
            b.due,
            b.nr,
        ))
    });
    tasks
        .into_iter()
        .map(|(t, (_, g))| {
            let mut d = format!("{:<4}{}", t.nr, t.display());
            if let Some(due) = t.due {
                d.push_str(&format!("  · {}", date::due_short(due, today)));
            }
            if let Some(p) = &t.waiting_for {
                d.push_str(&tr!("  · bei {}", "  · with {}", tags::person_label(p)));
            }
            item(&g, t.nr.to_string(), term::truncate(&d, 70))
        })
        .collect()
}

/// What's in the archive, with text – for `focus zurück`. Newest first.
fn archived(store: &Store, skip: &[u32]) -> Vec<Item> {
    let today = store.today;
    let mut tasks: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.is_restorable(today) && !skip.contains(&t.nr))
        .collect();
    tasks.sort_by_key(|t| {
        (
            t.status != Status::Done,
            std::cmp::Reverse(t.done_on.or(t.archived_on)),
            t.nr,
        )
    });
    tasks
        .iter()
        .map(|t| {
            let g = if t.status == Status::Done {
                trs!("Erledigt", "Done")
            } else {
                trs!("Gestrichen", "Dropped")
            };
            let when = match t
                .done_on
                .or(t.archived_on)
                .map(|d| crate::date::diff(today, d))
            {
                Some(0) => tr!("heute", "today"),
                Some(1) => tr!("gestern", "yesterday"),
                Some(n) => tr!("vor {n} Tagen", "{n} days ago"),
                None => String::new(),
            };
            let d = format!("{:<4}{}  · {when}", t.nr, t.display());
            item(g, t.nr.to_string(), term::truncate(&d, 70))
        })
        .collect()
}

/// For `notiz` and `öffnen`: first tasks and topics, after the dot the
/// single notes with their text. `links`: only where there is a link.
fn note_targets(store: &Store, cur: &str, links: bool) -> Vec<Item> {
    use crate::notes::{self, Target};
    let has_link = |v: &[String]| v.iter().any(|n| !crate::store::links(n).is_empty());
    if let Some((head, _)) = cur.rsplit_once('.')
        && let Some(target) = Target::parse(head)
    {
        let name = head.to_string();
        return notes::notes(store, &target)
            .iter()
            .enumerate()
            .filter(|(_, n)| !links || !crate::store::links(n).is_empty())
            .map(|(k, n)| {
                let v = format!("{name}.{}", k + 1);
                item(
                    trs!("Notizen", "Notes"),
                    v.clone(),
                    format!("{v:<10}{}", term::truncate(n, 60)),
                )
            })
            .collect();
    }
    let mut v = if cur.starts_with('#') {
        Vec::new()
    } else {
        numbers(store, |t| {
            !links || has_link(&t.notes) || !crate::store::links(&t.text).is_empty()
        })
    };
    v.extend(
        topics(store)
            .into_iter()
            .filter(|i| !links || has_link(store.notes_of_topic(&i.value))),
    );
    v
}

fn topics(store: &Store) -> Vec<Item> {
    store
        .important
        .iter()
        .map(|n| (trs!("Wichtig", "Important"), n))
        .chain(store.other.iter().map(|n| (trs!("Weitere", "More"), n)))
        .map(|(g, n)| {
            let v = safe(&format!("#{}", tags::to_tag(n)));
            described(g, &v, n)
        })
        .collect()
}

/// The topics plus `#ohne`: for viewing and editing.
fn topics_or_none(store: &Store) -> Vec<Item> {
    let mut v = topics(store);
    let none = tags::no_topic_tag();
    v.push(described(
        trs!("Weitere", "More"),
        &none,
        trs!("kein Thema", "no topic"),
    ));
    v
}

/// People, the ones with the most open tasks first.
fn persons(store: &Store) -> Vec<Item> {
    let mut list: Vec<(String, String, usize)> = Vec::new();
    for t in store.tasks.iter().filter(|t| t.is_active()) {
        for p in t.persons().into_iter().chain(t.waiting_for.clone()) {
            let k = tags::key(&p);
            match list.iter_mut().find(|(key, _, _)| *key == k) {
                Some(e) => e.2 += 1,
                None => list.push((k, p, 1)),
            }
        }
    }
    list.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    list.into_iter()
        .map(|(_, p, n)| {
            let v = safe(&tags::person_label(&p));
            let what = tr!("{v} · {n} offen", "{v} · {n} open");
            described(trs!("Personen", "People"), &v, &what)
        })
        .collect()
}

/// The shell inserts suggestions unchanged (`compadd -Q`), so that `#arbeit`
/// doesn't become `\#arbeit`. So only characters that mean nothing to the shell.
fn safe(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '#' | '@'))
        .collect()
}

/// The script `focus einrichten` pulls into `.zshrc` via `eval`.
pub fn zsh_script(exe: &Path) -> String {
    let exe = format!("'{}'", exe.display().to_string().replace('\'', r"'\''"));
    let files = FILES;
    let hint = HINT;
    format!(
        r#"# Tab-Vervollständigung für focus. Erzeugt von „focus _zsh“.
# Jede Gruppe bekommt eine eigene Überschrift; die Reihenfolge kommt von focus.
_focus() {{
  local -a vals disp expl
  local g v d grp="" started=0
  local -i ret=1 n=0
  while IFS=$'\t' read -r g v d; do
    if [[ $v == {files} ]]; then
      _files
      return
    fi
    if [[ $v == {hint} ]]; then
      _message -r "$d"
      continue
    fi
    if (( started )) && [[ $g != $grp ]]; then
      (( n++ ))
      expl=()
      [[ -n $grp ]] && expl=(-X "%B$grp%b")
      compadd -Q -V "focus-$n" "${{expl[@]}}" -l -d disp -a vals && ret=0
      vals=() disp=()
    fi
    started=1 grp=$g
    vals+=("$v")
    disp+=("$d")
  done < <({exe} _complete "${{(@)words[2,CURRENT]}}" 2>/dev/null)
  if (( ${{#vals}} )); then
    (( n++ ))
    expl=()
    [[ -n $grp ]] && expl=(-X "%B$grp%b")
    compadd -Q -V "focus-$n" "${{expl[@]}}" -l -d disp -a vals && ret=0
  fi
  return ret
}}
# -i: Ordner mit lockeren Rechten still überspringen, statt beim Start nachzufragen.
if ! (( $+functions[compdef] )); then
  autoload -Uz compinit && compinit -i
fi
compdef _focus focus f
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn store() -> Store {
        let text = "\
## Themen
1. Arbeit
2. Eigenes Projekt
---
- Haus

## Heute · 26.11.2026
- [ ] Präsentation #arbeit  [Nr. 1 · seit 26.11.2026]

## Warte auf
- [ ] Fotos  [Nr. 3 · wartet auf @anna · seit 26.11.2026]

## Offen
- [ ] Keller #haus  [Nr. 2 · seit 26.11.2026]
- [ ] Urlaub @tom #eigenes-projekt  [Nr. 4 · seit 26.11.2026]
";
        Store::parse(text, PathBuf::from("t.md"), jiff::civil::date(2026, 11, 26))
    }

    fn values(words: &[&str]) -> Vec<String> {
        let w: Vec<String> = words.iter().map(|s| s.to_string()).collect();
        candidates(&store(), &w)
            .into_iter()
            .map(|i| i.value)
            .collect()
    }

    #[test]
    fn commands_come_first() {
        let v = values(&[""]);
        assert!(v.contains(&"heute".to_string()));
        assert!(v.contains(&"deinstallieren".to_string()));
        assert_eq!(values(&["@"]), vec!["@anna", "@tom"]);
        assert_eq!(
            values(&["#"]),
            vec!["#arbeit", "#eigenes-projekt", "#haus", "#ohne"]
        );
        assert!(values(&[""]).contains(&"warten".to_string()));
    }

    #[test]
    fn the_shell_shows_a_hint_but_never_inserts_it() {
        let script = zsh_script(Path::new("/bin/focus"));
        assert!(
            script.contains(&format!(
                "[[ $v == {HINT} ]]; then\n      _message -r \"$d\"\n      continue"
            )),
            "{script}"
        );
    }

    #[test]
    fn a_new_list_shows_how_and_then_offers_until() {
        // No list yet: only the hint, which the shell shows but never inserts.
        assert_eq!(values(&["liste", ""]), vec![HINT]);
        let after_name = values(&["liste", "jourfixe", ""]);
        assert_eq!(after_name[0], "bis");
        assert!(after_name.contains(&"morgen".to_string()), "{after_name:?}");
        assert!(values(&["liste", "jourfixe", "bis", ""]).contains(&"morgen".to_string()));
        // A list lasts until one day; repeats don't fit.
        assert!(!after_name.contains(&"jeden".to_string()), "{after_name:?}");
    }

    #[test]
    fn numbers_match_the_command() {
        // Today, then per topic (Eigenes Projekt before Haus), finally with others.
        assert_eq!(values(&["fertig", ""]), vec!["1", "4", "2", "3"]);
        assert_eq!(values(&["fertig", "2", ""]), vec!["1", "4", "3"]);
        assert_eq!(values(&["später", ""]), vec!["1"]);
        assert_eq!(values(&["heute", ""]), vec!["4", "2", "3"]);
        assert_eq!(values(&["abgeben", ""]), vec!["1", "4", "2"]);
        assert_eq!(values(&["abgeben", "2", ""]), vec!["@anna", "@tom"]);
    }

    #[test]
    fn adding_offers_topics_people_and_dates() {
        assert_eq!(
            values(&["+", "Bericht", "#"]),
            vec!["#arbeit", "#eigenes-projekt", "#haus"]
        );
        assert_eq!(values(&["+", "Bericht", "@t"]), vec!["@anna", "@tom"]);
        assert_eq!(values(&["+", "Bericht", "mo"]), vec!["morgen", "montag"]);
        // No dates without text yet.
        assert!(values(&["+", ""]).is_empty());
    }

    /// Value and shown text, for the date suggestions.
    fn mit_anzeige(words: &[&str]) -> Vec<String> {
        let w: Vec<String> = words.iter().map(|s| s.to_string()).collect();
        candidates(&store(), &w)
            .into_iter()
            .map(|i| i.shown.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn dates_with_day_in_the_order_of_the_days() {
        // Today is Thursday, 2026-11-26.
        let v = mit_anzeige(&["+", "Bericht", ""]);
        assert_eq!(v[0], "heute Do 26.11.");
        assert_eq!(v[1], "morgen Fr 27.11.");
        let tage: Vec<&str> = v[3..10]
            .iter()
            .map(|s| s.split(' ').next().unwrap())
            .collect();
        assert_eq!(
            tage,
            [
                "donnerstag",
                "freitag",
                "samstag",
                "sonntag",
                "montag",
                "dienstag",
                "mittwoch"
            ]
        );
        assert!(v.contains(&"wochenende Sa 28.11.".to_string()));
        assert!(values(&["+", "Bericht", ""]).ends_with(&[
            "nächste".to_string(),
            "in".into(),
            "jeden".into(),
            "alle".into()
        ]));
    }

    #[test]
    fn repeats_step_by_step() {
        assert_eq!(
            mit_anzeige(&["+", "Plan", "jeden", "mo"]),
            ["montag ab Mo 30.11."]
        );
        assert_eq!(values(&["+", "Plan", "alle", ""]), ["2", "3", "4"]);
        assert_eq!(
            mit_anzeige(&["+", "Plan", "alle", "2", ""]),
            ["wochen ab Do 26.11."]
        );
        assert_eq!(
            mit_anzeige(&["+", "Plan", "alle", "2", "wochen", "fr"]),
            ["freitag ab Fr 27.11."]
        );
        // Once the repeat is complete, nothing more is added.
        assert!(values(&["+", "Plan", "jeden", "montag", ""]).is_empty());
    }

    #[test]
    fn in_and_next_with_date() {
        assert_eq!(
            mit_anzeige(&["+", "Urlaub", "in", "2", ""]),
            ["tagen Sa 28.11.", "wochen Do 10.12.", "monaten Di 26.1."]
        );
        assert_eq!(
            values(&["+", "Urlaub", "in", "1", ""]),
            ["tag", "woche", "monat"]
        );
        assert_eq!(
            mit_anzeige(&["+", "Urlaub", "nächste", "wo"]),
            ["woche Mo 30.11."]
        );
        assert!(values(&["+", "Urlaub", "freitag", ""]).is_empty());
    }

    #[test]
    fn edit_offers_dates_and_none() {
        let v = values(&["ändern", "2", ""]);
        assert_eq!(v[0], "ohne");
        assert_eq!(v[1], "heute");
        assert!(v.contains(&"jeden".to_string()));
    }

    #[test]
    fn suggestions_contain_no_shell_characters() {
        assert_eq!(safe("#haus-&-garten"), "#haus--garten");
        assert_eq!(safe("@o'brien"), "@obrien");
        assert_eq!(safe("#übermorgen"), "#übermorgen");
        assert_eq!(safe("@michael.l"), "@michael.l");
    }

    #[test]
    fn edit_offers_numbers_then_topics_people_and_none() {
        assert_eq!(values(&["ändern", ""]), vec!["1", "4", "2", "3"]);
        assert_eq!(
            values(&["ändern", "2", "#"]),
            vec!["#arbeit", "#eigenes-projekt", "#haus", "#ohne"]
        );
        assert_eq!(values(&["ändern", "2", "oh"]), vec!["ohne"]);
        assert_eq!(
            values(&["ändern", "2", "ohne", ""]),
            vec!["termin", "thema", "wiederholung", "@anna", "@tom"]
        );
        assert_eq!(values(&["themen", ""]), vec!["ordnen", "umbenennen"]);
        assert_eq!(
            values(&["themen", "umbenennen", ""]),
            vec!["arbeit", "eigenes-projekt", "haus"]
        );
        assert!(values(&["themen", "umbenennen", "haus", ""]).is_empty());
    }

    #[test]
    fn restore_offers_only_the_archive() {
        let mut s = store();
        crate::ops::done(&mut s, 2).unwrap();
        let w: Vec<String> = ["zurück", ""].iter().map(|s| s.to_string()).collect();
        let v: Vec<String> = candidates(&s, &w).into_iter().map(|i| i.value).collect();
        assert_eq!(v, vec!["2"]);
        assert_eq!(values(&["+", "Plan", "je"]), vec!["jeden"]);
    }

    fn groups(words: &[&str]) -> Vec<String> {
        let w: Vec<String> = words.iter().map(|s| s.to_string()).collect();
        let mut g: Vec<String> = Vec::new();
        for i in candidates(&store(), &w) {
            if g.last() != Some(&i.group) {
                g.push(i.group);
            }
        }
        g
    }

    #[test]
    fn suggestions_come_in_groups() {
        assert_eq!(
            groups(&[""]),
            vec![
                "Für heute",
                "Ansehen",
                "Ändern",
                "Notizen",
                "Datei und Einrichtung"
            ]
        );
        assert_eq!(
            groups(&["fertig", ""]),
            vec![
                "Heute",
                "#eigenes-projekt · wichtig",
                "#haus",
                "Bei anderen"
            ]
        );
        assert_eq!(groups(&["+", "x", "#"]), vec!["Wichtig", "Weitere"]);
        assert_eq!(groups(&["+", "x", "mo"]), vec!["Termine"]);
    }

    #[test]
    fn topic_order_offers_numbers() {
        // Alphabetical: 1 Arbeit, 2 Eigenes Projekt, 3 Haus.
        assert_eq!(values(&["themen", "ordnen", ""]), vec!["1", "2", "3"]);
        assert_eq!(
            values(&["themen", "ordnen", "3", ""]),
            vec!["1", "2", "statt"]
        );
        assert_eq!(values(&["themen", "ordnen", "3", "1", ""]), vec!["2"]);
    }
}
