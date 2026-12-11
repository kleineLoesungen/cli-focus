//! `focus liste`: a short-lived collection of tasks for one occasion, such as
//! preparing a meeting. A list has a one-word name, a date until which it is
//! kept, and task numbers. It never changes the tasks themselves; the day after
//! its date the list disappears and the tasks stay.
//!
//! In the task file a list is one line in its own section:
//! `- jourfixe · bis 15.12.2026 · 3, 7, 12`.

use jiff::civil::Date;

use crate::store::Store;
use crate::{date, i18n, ops, tags, term, tr, trs, view};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    /// One word, as typed when the list was made.
    pub name: String,
    /// The last day the list is kept.
    pub until: Date,
    /// Task numbers in the order they were added.
    pub nrs: Vec<u32>,
}

impl List {
    /// The line in the task file.
    pub fn to_line(&self) -> String {
        let nrs: Vec<String> = self.nrs.iter().map(u32::to_string).collect();
        let mut s = format!(
            "- {} · {} {}",
            self.name,
            trs!("bis", "until"),
            date::to_file(self.until)
        );
        if !nrs.is_empty() {
            s.push_str(" · ");
            s.push_str(&nrs.join(", "));
        }
        s.push('\n');
        s
    }

    /// Reads a line written by `to_line`, in either language. `None` if it
    /// isn't one; the caller keeps such lines as notes so nothing is lost.
    pub fn from_line(line: &str) -> Option<List> {
        let body = line.trim().strip_prefix("- ")?;
        let mut parts = body.split('·').map(str::trim);
        let name = parts.next().filter(|n| is_valid_name(n))?.to_string();
        let until = parts.next().and_then(|p| {
            let (_, d) = p.split_once(char::is_whitespace)?;
            date::from_file(d)
        })?;
        let nrs = match parts.next() {
            None => Vec::new(),
            Some(p) => p
                .split(',')
                .map(|n| n.trim().parse::<u32>().ok().filter(|&n| n > 0))
                .collect::<Option<Vec<u32>>>()?,
        };
        Some(List { name, until, nrs })
    }
}

/// A name is one word with at least one letter. Numbers and the words used
/// inside the command can't be names, or `focus liste ohne 3` would be ambiguous.
fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(char::is_whitespace)
        // `·` separates the parts of the line in the file.
        && !name.contains('·')
        && !name.starts_with(['#', '@', '+'])
        && name.chars().any(char::is_alphabetic)
        && !matches!(i18n::word(name).as_str(), "ohne" | "löschen" | "bis")
}

fn same(a: &str, b: &str) -> bool {
    tags::key(a) == tags::key(b)
}

/// The list with this name, if there is one.
pub fn find(store: &Store, name: &str) -> Option<usize> {
    store.lists.iter().position(|l| same(&l.name, name))
}

/// `Freitag 15.12.`
pub fn until_label(d: Date) -> String {
    format!("{} {}", date::weekday(d), date::short(d))
}

/// Everything after `focus liste`.
pub fn command(store: &mut Store, rest: &[String]) -> Result<(), String> {
    let Some((name, tail)) = rest.split_first() else {
        print!("{}", view::lists(store));
        return Ok(());
    };
    if !is_valid_name(name) {
        return Err(tr!(
            "„{name}“ geht nicht als Name einer Liste: ein Wort mit Buchstaben. Zum Beispiel: focus liste jourfixe bis freitag",
            "“{name}” doesn't work as a list name: one word with letters. For example: focus list standup until friday"
        ));
    }
    let found = find(store, name);
    let first = tail.first().map(|w| i18n::word(w));
    match (found, first.as_deref()) {
        (Some(i), None) => print!("{}", view::list(store, i)),
        (None, None | Some("löschen" | "ohne")) => return Err(missing(name)),
        (Some(i), Some("löschen")) if tail.len() == 1 => {
            let l = store.lists.remove(i);
            println!(
                " {}",
                tr!(
                    "Liste {} gelöscht. Die Aufgaben bleiben.",
                    "List {} deleted. The tasks stay.",
                    l.name
                )
            );
        }
        (Some(i), Some("ohne")) => {
            let nrs = numbers(&tail[1..], name)?;
            store.lists[i].nrs.retain(|n| !nrs.contains(n));
            print!("{}", view::list(store, i));
        }
        (found, _) if tail.iter().all(|w| ops::parse_nr(w).is_ok()) => {
            let i = found.ok_or_else(|| missing(name))?;
            add(store, i, &numbers(tail, name)?)?;
            print!("{}", view::list(store, i));
            print!("{}", view::list_candidates(store, i));
        }
        (found, _) => set_until(store, found, name, tail)?,
    }
    Ok(())
}

/// `focus liste name bis freitag`: makes the list, or gives an existing one a new date.
fn set_until(
    store: &mut Store,
    found: Option<usize>,
    name: &str,
    words: &[String],
) -> Result<(), String> {
    let until = date::parse_phrase(words, store.today).ok_or_else(|| {
        tr!(
            "„{}“ verstehe ich hier nicht. Zum Beispiel: focus liste {name} bis freitag · focus liste {name} 3 7 · focus liste {name} ohne 7",
            "I don't understand “{}” here. For example: focus list {name} until friday · focus list {name} 3 7 · focus list {name} without 7",
            words.join(" ")
        )
    })?;
    if until < store.today {
        return Err(tr!(
            "{} ist schon vorbei. Eine Liste gilt bis heute oder später.",
            "{} has already passed. A list lasts until today or later.",
            until_label(until)
        ));
    }
    let Some(i) = found else {
        return create(store, name, until);
    };
    store.lists[i].until = until;
    println!(
        " {}",
        tr!(
            "Liste {} gilt jetzt bis {}",
            "List {} now lasts until {}",
            store.lists[i].name,
            until_label(until)
        )
    );
    Ok(())
}

fn missing(name: &str) -> String {
    tr!(
        "Eine Liste „{name}“ gibt es nicht. Anlegen: focus liste {name} bis freitag",
        "There's no list “{name}”. To make one: focus list {name} until friday"
    )
}

fn numbers(words: &[String], name: &str) -> Result<Vec<u32>, String> {
    if words.is_empty() {
        return Err(tr!(
            "Welche Aufgabe? Zum Beispiel: focus liste {name} ohne 3",
            "Which task? For example: focus list {name} without 3"
        ));
    }
    words.iter().map(|w| ops::parse_nr(w)).collect()
}

/// Adds open or waiting tasks; a number that is already on the list stays where it is.
fn add(store: &mut Store, i: usize, nrs: &[u32]) -> Result<(), String> {
    for &nr in nrs {
        // `find` only knows open, today's and waiting tasks.
        if store.find(nr).is_none() {
            return Err(tr!(
                "Eine offene Aufgabe {nr} gibt es nicht. Die Nummern stehen unter der Liste.",
                "There's no open task {nr}. The numbers are below the list."
            ));
        }
        if !store.lists[i].nrs.contains(&nr) {
            store.lists[i].nrs.push(nr);
        }
    }
    Ok(())
}

/// Makes the list, shows every task to pick from and, in a terminal, asks for
/// the numbers right away. Elsewhere (browser, pipes) nothing can wait for
/// input, so a hint shows the command instead.
fn create(store: &mut Store, name: &str, until: Date) -> Result<(), String> {
    store.lists.push(List {
        name: name.to_string(),
        until,
        nrs: Vec::new(),
    });
    let i = store.lists.len() - 1;
    println!(
        " {}",
        term::green(&tr!(
            "✓ Liste {name} angelegt, bis {}",
            "✓ List {name} made, until {}",
            until_label(until)
        ))
    );
    print!("{}", view::list_candidates(store, i));
    if !term::is_interactive() {
        return Ok(());
    }
    let answer = term::read_line(trs!(
        "\n Nummern für die Liste (Enter: später): ",
        "\n Numbers for the list (Enter: later): "
    ))
    .map_err(term::io_err)?
    .unwrap_or_default();
    let words: Vec<String> = answer
        .split([' ', ','])
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect();
    if words.is_empty() {
        return Ok(());
    }
    add(store, i, &numbers(&words, name)?)?;
    print!("{}", view::list(store, i));
    Ok(())
}

/// While loading and before saving: lists past their date go, and numbers
/// whose task is gone for good leave the list. Numbers are given out again
/// later, so a stale number would otherwise point at a different task.
/// Returns the names of the lists that expired.
pub fn tidy(store: &mut Store) -> Vec<String> {
    let today = store.today;
    let mut expired = Vec::new();
    store.lists.retain(|l| {
        let keep = l.until >= today;
        if !keep {
            expired.push(l.name.clone());
        }
        keep
    });
    let known: Vec<u32> = store
        .tasks
        .iter()
        .filter(|t| t.nr > 0 && (t.is_active() || t.is_restorable(today)))
        .map(|t| t.nr)
        .collect();
    for l in &mut store.lists {
        let mut seen = Vec::new();
        l.nrs.retain(|n| {
            known.contains(n) && !seen.contains(n) && {
                seen.push(*n);
                true
            }
        });
    }
    expired
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i16, m: i8, d: i8) -> Date {
        Date::new(y, m, d).unwrap()
    }

    #[test]
    fn a_list_line_reads_back_the_same() {
        let l = List {
            name: "jourfixe".into(),
            until: day(2026, 12, 15),
            nrs: vec![3, 7, 12],
        };
        assert_eq!(List::from_line(&l.to_line()), Some(l.clone()));
        let empty = List { nrs: vec![], ..l };
        assert_eq!(List::from_line(&empty.to_line()), Some(empty));
    }

    #[test]
    fn a_list_line_is_read_in_both_languages() {
        let de = List::from_line("- jourfixe · bis 15.12.2026 · 3, 7").unwrap();
        let en = List::from_line("- jourfixe · until 2026-12-15 · 3, 7").unwrap();
        assert_eq!(de, en);
    }

    #[test]
    fn other_lines_are_no_lists() {
        assert_eq!(List::from_line("irgendein Gedanke"), None);
        assert_eq!(List::from_line("- jourfixe · bis gestern"), None);
        assert_eq!(List::from_line("- jourfixe · bis 15.12.2026 · drei"), None);
    }

    #[test]
    fn names_are_one_word_with_letters() {
        assert!(is_valid_name("jourfixe"));
        assert!(is_valid_name("Q4-Planung"));
        assert!(!is_valid_name("3"));
        assert!(!is_valid_name("ohne"));
        assert!(!is_valid_name("#arbeit"));
        assert!(!is_valid_name("a·b"));
    }
}
