//! Notes and links for tasks and topics: `focus notiz …`, `focus öffnen …`.
//!
//! A note is a line of text or a link, without fields. It is named after its
//! task: `5.2` is the second note of task 5, `#arbeit.1` the first one of the
//! topic Arbeit. In the file they are indented below.

use std::process::Command;

use crate::store::{self, Store};
use crate::{i18n, tags, term, tr, trs, view};

/// What a note belongs to, and which one is meant (from 1).
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Task(u32, Option<usize>),
    Topic(String, Option<usize>),
}

impl Target {
    /// `5`, `5.2`, `#arbeit`, `#arbeit.2`
    pub fn parse(s: &str) -> Option<Target> {
        let (head, idx) = match s.rsplit_once('.') {
            Some((h, i)) if !i.is_empty() => (h, Some(i.parse::<usize>().ok()?)),
            Some((h, _)) => (h, None),
            None => (s, None),
        };
        if idx == Some(0) {
            return None;
        }
        if head.starts_with('#') {
            let name = tags::clean(head);
            return (!tags::key(name).is_empty()).then(|| Target::Topic(name.to_string(), idx));
        }
        let nr = head.parse::<u32>().ok().filter(|&n| n > 0)?;
        Some(Target::Task(nr, idx))
    }

    fn index(&self) -> Option<usize> {
        match self {
            Target::Task(_, i) | Target::Topic(_, i) => *i,
        }
    }

    fn whole(&self) -> Target {
        match self {
            Target::Task(n, _) => Target::Task(*n, None),
            Target::Topic(t, _) => Target::Topic(t.clone(), None),
        }
    }
}

/// The task number from `5` or `5.2`.
pub fn task_nr(s: &str) -> Option<u32> {
    match Target::parse(s)? {
        Target::Task(nr, _) => Some(nr),
        Target::Topic(..) => None,
    }
}

/// How the thing is called in messages: “5” or “#arbeit”.
fn label(store: &Store, t: &Target) -> String {
    match t {
        Target::Task(n, _) => n.to_string(),
        Target::Topic(name, _) => format!("#{}", tags::to_tag(&topic_name(store, name))),
    }
}

fn topic_name(store: &Store, name: &str) -> String {
    store
        .all_topics()
        .find(|n| tags::key(n) == tags::key(name))
        .cloned()
        .unwrap_or_else(|| tags::display(name))
}

/// Does the thing the note should belong to exist?
fn check(store: &Store, t: &Target) -> Result<(), String> {
    match t {
        Target::Task(n, _) => store.find(*n).map(|_| ()).ok_or_else(|| {
            tr!(
                "Eine offene Aufgabe {n} gibt es nicht. Die Nummern stehen in: focus alles",
                "There's no open task {n}. The numbers are in: focus all"
            )
        }),
        Target::Topic(name, _) => {
            if tags::is_no_topic_key(&tags::key(name)) {
                return Err(tr!(
                    "„#ohne“ ist kein Thema, dazu gibt es keine Notizen.",
                    "“#none” isn't a topic, so it can't have notes."
                ));
            }
            if store.all_topics().any(|n| tags::key(n) == tags::key(name)) {
                Ok(())
            } else {
                Err(tr!(
                    "Ein Thema „{}“ kenne ich nicht. Deine Themen: focus themen",
                    "I don't know a topic “{}”. Your topics: focus topics",
                    tags::display(name)
                ))
            }
        }
    }
}

pub fn notes<'a>(store: &'a Store, t: &Target) -> &'a [String] {
    match t {
        Target::Task(n, _) => store
            .find(*n)
            .map(|i| store.tasks[i].notes.as_slice())
            .unwrap_or(&[]),
        Target::Topic(name, _) => store.notes_of_topic(name),
    }
}

/// For changes. For a task this counts as activity: “since” becomes today.
fn notes_mut<'a>(store: &'a mut Store, t: &Target) -> &'a mut Vec<String> {
    match t {
        Target::Task(n, _) => {
            let i = store.find(*n).expect("checked before");
            let today = store.today;
            let task = &mut store.tasks[i];
            task.since = today;
            &mut task.notes
        }
        Target::Topic(name, _) => store.topic_notes.entry(tags::key(name)).or_default(),
    }
}

const DELETE: &[&str] = &[
    "löschen",
    "loeschen",
    "weg",
    "streichen",
    "entfernen",
    "drop",
];

/// `focus notiz 5 text` · `notiz 5.2 text` · `notiz 5.2 löschen` · `notiz 5`
pub fn command(store: &mut Store, args: &[String]) -> Result<String, String> {
    let Some(first) = args.first() else {
        return Err(tr!(
            "Wozu? Zum Beispiel: focus notiz 5 https://… oder focus notiz #arbeit Wiki: …",
            "For what? For example: focus note 5 https://… or focus note #work Wiki: …"
        ));
    };
    let target = Target::parse(first).ok_or_else(|| {
        tr!(
            "„{first}“ ist keine Aufgabe und kein Thema. Zum Beispiel: focus notiz 5 Text",
            "“{first}” isn't a task or a topic. For example: focus note 5 text"
        )
    })?;
    check(store, &target)?;
    let text = args[1..].join(" ");
    let text = text.trim();
    let name = label(store, &target);

    match (target.index(), text) {
        (None, "") => {
            if term::is_interactive() {
                interactive(store, &target)
            } else {
                Ok(listing(store, &target))
            }
        }
        (None, text) => {
            let list = notes_mut(store, &target);
            list.push(text.to_string());
            Ok(tr!(
                " {} Notiz {name}.{}: {text}",
                " {} Note {name}.{}: {text}",
                term::green("✓"),
                list.len()
            ))
        }
        (Some(i), text) => {
            let count = notes(store, &target).len();
            if i > count {
                return Err(match count {
                    0 => no_note_yet(&name),
                    1 => tr!(
                        "Zu {name} gibt es nur eine Notiz: {name}.1",
                        "{name} has only one note: {name}.1"
                    ),
                    n => tr!(
                        "Zu {name} gibt es nur {n} Notizen, bis {name}.{n}.",
                        "{name} has only {n} notes, up to {name}.{n}."
                    ),
                });
            }
            if text.is_empty() {
                return if term::is_interactive() {
                    edit_one(store, &target.whole(), i).map(|m| m.unwrap_or_default())
                } else {
                    Ok(format!("   {name}.{i}  {}", notes(store, &target)[i - 1]))
                };
            }
            if DELETE.contains(&i18n::word(text).as_str()) {
                return Ok(delete(store, &target.whole(), i));
            }
            let list = notes_mut(store, &target);
            let old = std::mem::replace(&mut list[i - 1], text.to_string());
            Ok(tr!(
                " {} Notiz {name}.{i} geändert: {text}\n   {}",
                " {} Note {name}.{i} changed: {text}\n   {}",
                term::green("✓"),
                term::dim(&tr!("vorher: {old}", "before: {old}"))
            ))
        }
    }
}

fn delete(store: &mut Store, target: &Target, i: usize) -> String {
    let name = label(store, target);
    let old = notes_mut(store, target).remove(i - 1);
    if let Target::Topic(n, _) = target
        && store.notes_of_topic(n).is_empty()
    {
        store.topic_notes.remove(&tags::key(n));
    }
    tr!(
        " {} Notiz {name}.{i} gelöscht: {old}\n   {}",
        " {} Note {name}.{i} deleted: {old}\n   {}",
        term::green("✓"),
        term::dim(&tr!(
            "Zurückholen: focus notiz {name} {old}",
            "Bring it back: focus note {name} {old}"
        ))
    )
}

fn no_note_yet(name: &str) -> String {
    tr!(
        "Zu {name} gibt es noch keine Notiz. Neu: focus notiz {name} Text",
        "{name} has no notes yet. New: focus note {name} text"
    )
}

/// The notes with numbers, indented.
pub fn lines(store: &Store, target: &Target) -> String {
    let name = label(store, target);
    let mut out = String::new();
    for (k, n) in notes(store, target).iter().enumerate() {
        out.push_str(&format!(
            "   {}  {n}\n",
            term::dim(&format!("{name}.{}", k + 1))
        ));
    }
    out
}

fn listing(store: &Store, target: &Target) -> String {
    match target {
        Target::Task(n, _) => view::detail(store, *n),
        Target::Topic(..) => {
            let body = lines(store, target);
            let name = label(store, target);
            if body.is_empty() {
                format!(" {}", no_note_yet(&name))
            } else {
                format!("\n {}\n{body}", term::bold(&topic_heading(store, target)))
            }
        }
    }
}

fn topic_heading(store: &Store, target: &Target) -> String {
    match target {
        Target::Topic(name, _) => tags::topic_label(&topic_name(store, name)),
        Target::Task(..) => String::new(),
    }
}

/// `focus notiz 5` in the terminal: a digit picks, [n] new, Enter done.
fn interactive(store: &mut Store, target: &Target) -> Result<String, String> {
    let name = label(store, target);
    loop {
        print!("{}", listing(store, target));
        let count = notes(store, target).len();
        let prompt = if count == 0 {
            tr!(
                " [n] neue Notiz · Enter fertig ",
                " [n] new note · Enter done "
            )
        } else {
            tr!(
                " Ziffer wählt eine Notiz{} · [n] neue · Enter fertig ",
                " A digit picks a note{} · [n] new · Enter done ",
                if count > 9 { " (1–9)" } else { "" }
            )
        };
        print!("\n{}", term::dim(&prompt));
        let key = term::read_key().map_err(term::io_err)?;
        println!();
        match key {
            '\n' | '\x1b' | 'q' => return Ok(String::new()),
            'n' | '+' => {
                let text = term::read_line(trs!(" Neue Notiz: ", " New note: "))
                    .map_err(term::io_err)?
                    .unwrap_or_default();
                if !text.is_empty() {
                    let list = notes_mut(store, target);
                    list.push(text.clone());
                    println!(
                        "{}",
                        tr!(
                            " {} Notiz {name}.{}: {text}",
                            " {} Note {name}.{}: {text}",
                            term::green("✓"),
                            list.len()
                        )
                    );
                }
            }
            c if c.is_ascii_digit() => {
                let i = c.to_digit(10).unwrap_or(0) as usize;
                if (1..=count).contains(&i)
                    && let Some(msg) = edit_one(store, target, i)?
                {
                    println!("{msg}");
                }
            }
            _ => {}
        }
    }
}

/// One note: [ä] edit, [l] delete, Enter back.
fn edit_one(store: &mut Store, target: &Target, i: usize) -> Result<Option<String>, String> {
    let name = label(store, target);
    let old = notes(store, target)[i - 1].clone();
    println!("\n   {}  {old}", term::bold(&format!("{name}.{i}")));
    print!(
        "{}",
        term::dim(trs!(
            " [ä] ändern · [l] löschen · Enter zurück ",
            " [e] edit · [d] delete · Enter back "
        ))
    );
    loop {
        match term::read_key().map_err(term::io_err)? {
            'ä' | 'a' | 'e' => {
                println!();
                let text = term::read_line(trs!(
                    " Neuer Text, Enter behält ihn: ",
                    " New text, Enter keeps it: "
                ))
                .map_err(term::io_err)?
                .unwrap_or_default();
                if text.is_empty() || text == old {
                    return Ok(Some(tr!(" Nichts geändert.", " Nothing changed.")));
                }
                notes_mut(store, target)[i - 1] = text.clone();
                return Ok(Some(tr!(
                    " {} Notiz {name}.{i} geändert: {text}",
                    " {} Note {name}.{i} changed: {text}",
                    term::green("✓")
                )));
            }
            'l' | 'x' | 'd' => {
                println!();
                return Ok(Some(delete(store, target, i)));
            }
            '\n' | '\x1b' | 'q' => {
                println!();
                return Ok(None);
            }
            _ => {}
        }
    }
}

/// `focus öffnen 5` · `öffnen 5.2` · `öffnen #arbeit`
pub fn open(store: &Store, args: &[String]) -> Result<String, String> {
    let first = args.first().ok_or_else(|| {
        tr!(
            "Welchen Link? Zum Beispiel: focus öffnen 5",
            "Which link? For example: focus open 5"
        )
    })?;
    let target = Target::parse(first).ok_or_else(|| {
        tr!(
            "„{first}“ ist keine Aufgabe und kein Thema.",
            "“{first}” isn't a task or a topic."
        )
    })?;
    check(store, &target)?;
    let name = label(store, &target);
    let all = notes(store, &target);
    let links: Vec<String> = match target.index() {
        Some(i) => {
            let note = all.get(i - 1).ok_or_else(|| {
                tr!(
                    "Eine Notiz {name}.{i} gibt es nicht.",
                    "There's no note {name}.{i}."
                )
            })?;
            store::links(note)
        }
        None => {
            // A link in the task text counts too, and comes first.
            let mut v = match &target {
                Target::Task(n, _) => store
                    .find(*n)
                    .map(|i| store::links(&store.tasks[i].text))
                    .unwrap_or_default(),
                Target::Topic(..) => Vec::new(),
            };
            for n in all {
                for l in store::links(n) {
                    if !v.contains(&l) {
                        v.push(l);
                    }
                }
            }
            v
        }
    };
    let url = match links.len() {
        0 => {
            return Err(match target.index() {
                Some(i) => tr!(
                    "In Notiz {name}.{i} steht kein Link.",
                    "Note {name}.{i} has no link."
                ),
                None => tr!(
                    "Zu {name} gibt es keinen Link. Neu: focus notiz {name} https://…",
                    "{name} has no link. New: focus note {name} https://…"
                ),
            });
        }
        1 => links[0].clone(),
        _ if term::is_interactive() => {
            for (k, l) in links.iter().enumerate().take(9) {
                println!("   {}  {l}", term::bold(&(k + 1).to_string()));
            }
            print!(
                "{}",
                term::dim(trs!(
                    " Welcher? Ziffer, Enter bricht ab ",
                    " Which one? Digit, Enter cancels "
                ))
            );
            let key = term::read_key().map_err(term::io_err)?;
            println!();
            match key.to_digit(10).map(|d| d as usize) {
                Some(d) if (1..=links.len().min(9)).contains(&d) => links[d - 1].clone(),
                _ => return Ok(tr!(" Nichts geöffnet.", " Nothing opened.")),
            }
        }
        n => {
            let mut msg = tr!("Zu {name} gibt es {n} Links:", "{name} has {n} links:");
            for l in &links {
                msg.push_str(&format!("\n   {l}"));
            }
            msg.push_str(&tr!(
                "\n Einen davon: focus öffnen {name}.1 (Nummer der Notiz)",
                "\n One of them: focus open {name}.1 (number of the note)"
            ));
            return Err(msg);
        }
    };
    launch(&url)?;
    Ok(format!(" ↗ {url}"))
}

/// Open with the default browser; `FOCUS_BROWSER` can name another program.
fn launch(url: &str) -> Result<(), String> {
    let program = std::env::var("FOCUS_BROWSER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| term::opener().into());
    match Command::new(&program).arg(url).status() {
        Ok(s) if s.success() => Ok(()),
        _ => Err(tr!(
            "Ich konnte den Link nicht öffnen: {url}",
            "I couldn't open the link: {url}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_topics_are_understood() {
        assert_eq!(Target::parse("5"), Some(Target::Task(5, None)));
        assert_eq!(Target::parse("5.2"), Some(Target::Task(5, Some(2))));
        assert_eq!(Target::parse("5."), Some(Target::Task(5, None)));
        assert_eq!(
            Target::parse("#arbeit.1"),
            Some(Target::Topic("arbeit".into(), Some(1)))
        );
        assert_eq!(
            Target::parse("#eigenes-projekt"),
            Some(Target::Topic("eigenes-projekt".into(), None))
        );
        assert_eq!(Target::parse("5.0"), None);
        assert_eq!(Target::parse("0"), None);
        assert_eq!(Target::parse("abc"), None);
        assert_eq!(Target::parse("5.x"), None);
    }

    #[test]
    fn links_are_found() {
        assert_eq!(
            store::links("Figma: https://figma.com/file/abc, und mehr"),
            vec!["https://figma.com/file/abc"]
        );
        assert_eq!(
            store::links("(siehe http://example.org)."),
            vec!["http://example.org"]
        );
        assert!(store::links("kein Link, nur https:// allein").is_empty());
    }
}
