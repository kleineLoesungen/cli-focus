//! Language: English or German.
//!
//! New installations speak English. Existing ones keep German: if there's no
//! setting yet but already a German task file, Focus remembers German.
//! `FOCUS_SPRACHE=de|en` takes precedence (for tests).
//!
//! Texts are written with `tr!("Deutsch {x}", "English {x}")` right in the code, both
//! side by side. Reading always works in both languages: commands, dates and
//! the task file.

use std::sync::atomic::{AtomicU8, Ordering};

use crate::{config, store};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

/// 0: not decided yet, 1: German, 2: English.
static LANG: AtomicU8 = AtomicU8::new(0);

pub const KEY: &str = "sprache";

/// The language of this call, decided on first use.
pub fn lang() -> Lang {
    match LANG.load(Ordering::Relaxed) {
        1 => Lang::De,
        2 => Lang::En,
        _ => {
            let (l, remember) = detect();
            // Set it first, then remember it: writing the setting itself asks for
            // the language.
            set(l);
            if remember {
                let _ = config::set_str(KEY, Some(code(l)));
            }
            l
        }
    }
}

/// From now on in this language, e.g. right after the question in `focus einrichten`.
pub fn set(l: Lang) {
    LANG.store(if l == Lang::De { 1 } else { 2 }, Ordering::Relaxed);
}

pub fn en() -> bool {
    lang() == Lang::En
}

/// `de`, `deutsch`, `german` · `en`, `englisch`, `english`
pub fn parse(s: &str) -> Option<Lang> {
    match s.trim().to_lowercase().as_str() {
        "de" | "deutsch" | "german" | "d" => Some(Lang::De),
        "en" | "englisch" | "english" | "e" => Some(Lang::En),
        _ => None,
    }
}

pub fn code(l: Lang) -> &'static str {
    match l {
        Lang::De => "de",
        Lang::En => "en",
    }
}

/// The language, and whether it should be remembered.
fn detect() -> (Lang, bool) {
    for var in ["FOCUS_SPRACHE", "FOCUS_LANG"] {
        if let Ok(v) = std::env::var(var)
            && let Some(l) = parse(&v)
        {
            return (l, false);
        }
    }
    if cfg!(test) {
        return (Lang::De, false);
    }
    if let Some(l) = config::get_str(KEY).as_deref().and_then(parse) {
        return (l, false);
    }
    // Anyone already using Focus in German shouldn't suddenly read English
    // after the update.
    let file = store::file_path();
    let german = std::fs::read_to_string(&file).is_ok_and(|t| looks_german(&t));
    if german {
        (Lang::De, store::play_file().is_none())
    } else {
        (Lang::En, false)
    }
}

/// A task file with German headings.
pub fn looks_german(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim().to_lowercase();
        [
            "## themen",
            "## heute",
            "## offen",
            "## eingang",
            "## warte auf",
        ]
        .iter()
        .any(|h| l.starts_with(h))
    })
}

/// Commands: (German, English). Internally Focus works with the German word;
/// both are read, the one of the chosen language is shown.
pub const COMMANDS: &[(&str, &str)] = &[
    ("hilfe", "help"),
    ("einrichten", "setup"),
    ("anleitung", "manual"),
    ("deinstallieren", "uninstall"),
    ("datei", "file"),
    ("heute", "today"),
    ("neu", "new"),
    ("fertig", "done"),
    ("später", "later"),
    ("zurück", "restore"),
    ("archiv", "archive"),
    ("streichen", "drop"),
    ("ändern", "edit"),
    ("abgeben", "delegate"),
    ("jetzt", "now"),
    ("alles", "all"),
    ("termine", "agenda"),
    ("planen", "plan"),
    ("themen", "topics"),
    ("personen", "people"),
    ("warten", "waiting"),
    ("suche", "search"),
    ("aufräumen", "review"),
    ("unterwegs", "mobile"),
    ("notiz", "note"),
    ("öffnen", "open"),
    ("liste", "list"),
];

/// More English words for the same commands and for words within commands.
const ALIASES: &[(&str, &str)] = &[
    ("add", "neu"),
    ("lists", "liste"),
    ("upcoming", "termine"),
    ("calendar", "termine"),
    ("dates", "termine"),
    ("planning", "planen"),
    ("undo", "zurück"),
    ("delete", "streichen"),
    ("change", "ändern"),
    ("find", "suche"),
    ("topic", "themen"),
    ("away", "unterwegs"),
    ("notes", "notiz"),
    ("handoff", "abgeben"),
    ("wait", "warten"),
    ("person", "personen"),
];

/// Words within commands: `file move`, `topics rename`, `mobile off` …
const WORDS: &[(&str, &str)] = &[
    ("move", "verschieben"),
    ("order", "ordnen"),
    ("sort", "ordnen"),
    ("rename", "umbenennen"),
    ("off", "aus"),
    ("sync", "abgleichen"),
    ("delete", "löschen"),
    ("remove", "löschen"),
    ("all", "alle"),
    ("instead", "statt"),
    ("no", "ohne"),
    ("without", "ohne"),
    ("topic", "thema"),
    ("date", "termin"),
    ("due", "termin"),
    ("repeat", "wiederholung"),
];

/// The German command word for an English one; everything else stays as it is.
pub fn canonical(word: &str) -> String {
    let w = word.to_lowercase();
    COMMANDS
        .iter()
        .find(|(_, en)| *en == w)
        .map(|(de, _)| *de)
        .or_else(|| ALIASES.iter().find(|(en, _)| *en == w).map(|(_, de)| *de))
        .map(str::to_string)
        .unwrap_or(w)
}

/// Like `canonical`, for words within a command.
pub fn word(w: &str) -> String {
    let w = w.to_lowercase();
    WORDS
        .iter()
        .find(|(en, _)| *en == w)
        .map(|(_, de)| (*de).to_string())
        .unwrap_or(w)
}

/// The command in the chosen language: `cmd("heute")` is “today” in English.
pub fn cmd(de: &str) -> &str {
    if !en() {
        return de;
    }
    COMMANDS
        .iter()
        .find(|(d, _)| *d == de)
        .map(|(_, e)| *e)
        .unwrap_or(de)
}

/// `tr!("Deutsch", "English")`, also with `{placeholders}` as in `format!`.
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(,)?) => {
        if $crate::i18n::en() {
            format!($en)
        } else {
            format!($de)
        }
    };
    ($de:literal, $en:literal, $($arg:tt)+) => {
        if $crate::i18n::en() {
            format!($en, $($arg)+)
        } else {
            format!($de, $($arg)+)
        }
    };
}

/// Like `tr!`, but without formatting: for fixed texts as `&'static str`.
#[macro_export]
macro_rules! trs {
    ($de:literal, $en:literal $(,)?) => {
        if $crate::i18n::en() { $en } else { $de }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_understood() {
        assert_eq!(parse("EN"), Some(Lang::En));
        assert_eq!(parse("Deutsch"), Some(Lang::De));
        assert_eq!(parse("fr"), None);
    }

    #[test]
    fn english_commands_become_german() {
        assert_eq!(canonical("Today"), "heute");
        assert_eq!(canonical("delete"), "streichen");
        assert_eq!(canonical("heute"), "heute");
        assert_eq!(canonical("#arbeit"), "#arbeit");
        assert_eq!(word("move"), "verschieben");
        assert_eq!(cmd("heute"), "heute");
    }

    #[test]
    fn a_german_file_is_recognized() {
        assert!(looks_german("# Focus\n\n## Themen\n1. Arbeit\n"));
        assert!(!looks_german("# Focus\n\n## Topics\n1. Work\n"));
    }
}
