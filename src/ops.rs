//! What the commands change in the tasks. Every function returns its feedback as text.

use crate::store::{self, Status, Store, Task};
use chrono::{Datelike, Days};

use crate::{date, i18n, input, tags, term, tr, trs, view};

pub fn not_found(nr: u32) -> String {
    tr!(
        "Eine offene Aufgabe {nr} gibt es nicht. Alle Nummern siehst du mit: focus alles",
        "There's no open task {nr}. You can see all numbers with: focus all"
    )
}

fn index(store: &Store, nr: u32) -> Result<usize, String> {
    store.find(nr).ok_or_else(|| not_found(nr))
}

/// `focus + …`
pub fn add(store: &mut Store, raw: &str) -> Result<String, String> {
    let parsed = input::parse_new(raw, store.today);
    if tags::without_no_topic(&parsed.text).is_empty() {
        return Err(tr!(
            "Da fehlt noch, was zu tun ist.",
            "That's missing what needs doing."
        ));
    }
    let mut task = Task::new(parsed.text, parsed.due, store.today);
    task.every = parsed.every;
    let mut notes = Vec::new();
    if let Some(tag) = task.topic_tag()
        && let Some(above) = store.ensure_topic(&tag)
    {
        notes.push(new_topic_note(&tag, above));
    }
    let i = store.add_task(task);
    let nr = store.tasks[i].nr;
    let due_today = due_today_note(store, nr);
    let i = store.find(nr).expect("eben angelegt");
    let t = &store.tasks[i];
    let mut msg = tr!(
        " {} Aufgabe {}: {}",
        " {} Task {}: {}",
        term::green("✓"),
        t.nr,
        view::summary(store, t)
    );
    if let Some(n) = due_today {
        notes.insert(0, n);
    }
    for n in notes {
        msg.push_str(&format!("\n   {}", term::dim(&n)));
    }
    Ok(msg)
}

/// `focus heute 4 [statt 2]` – at most `today_limit()` open tasks on today.
pub fn put_today(store: &mut Store, nr: u32, instead: Option<u32>) -> Result<String, String> {
    let i = index(store, nr)?;
    if store.tasks[i].status == Status::Today {
        return Ok(tr!(
            " Aufgabe {nr} steht schon auf heute.",
            " Task {nr} is already on today."
        ));
    }
    let mut out = String::new();
    let limit = store::today_limit();
    if store.today_open().len() >= limit {
        let leave = match instead {
            Some(m) => m,
            None if term::is_interactive() => {
                println!(
                    "{}",
                    tr!(
                        " Auf heute stehen schon {limit} Aufgaben:\n\n{}",
                        " Today already has {limit} tasks:\n\n{}",
                        view::today_short(store)
                    )
                );
                let answer = term::read_line(trs!(
                    " Welche soll dafür weichen? Nummer, Enter bricht ab: ",
                    " Which one should make room? Number, Enter cancels: "
                ))
                .map_err(term::io_err)?
                .unwrap_or_default();
                if answer.is_empty() {
                    return Ok(tr!(" Nichts geändert.", " Nothing changed."));
                }
                parse_nr(&answer)?
            }
            None => {
                return Err(tr!(
                    "Auf heute stehen schon {limit} Aufgaben. Sag, welche weichen soll: focus heute {nr} statt <Nr>",
                    "Today already has {limit} tasks. Say which one should make room: focus today {nr} instead <no>"
                ));
            }
        };
        let j = index(store, leave)?;
        if store.tasks[j].status != Status::Today {
            return Err(tr!(
                "Aufgabe {leave} steht nicht auf heute.",
                "Task {leave} isn't on today."
            ));
        }
        store.tasks[j].status = Status::Open;
        out.push_str(&tr!(
            " Aufgabe {leave} ist wieder von heute herunter.\n",
            " Task {leave} is off today again.\n"
        ));
    }
    let i = index(store, nr)?;
    let i = store.move_to_end(i);
    let today = store.today;
    let t = &mut store.tasks[i];
    t.status = Status::Today;
    t.waiting_for = None;
    t.since = today;
    store.suggested = false;
    out.push_str(&tr!(
        " Aufgabe {nr} steht jetzt auf heute: {}",
        " Task {nr} is now on today: {}",
        store.tasks[i].display()
    ));
    Ok(out)
}

/// How important a task is for today: 0 important and urgent, 1 important,
/// 2 urgent, 3 neither.
pub fn rank(store: &Store, t: &Task) -> u8 {
    match (store.is_important(t), store.is_urgent(t)) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

fn rank_label(r: u8) -> String {
    match r {
        0 => tr!("wichtig und dringend", "important and urgent"),
        1 => tr!("wichtig", "important"),
        2 => tr!("dringend", "urgent"),
        _ => tr!(
            "weder wichtig noch dringend",
            "neither important nor urgent"
        ),
    }
}

/// What the question before `focus heute` resulted in.
pub enum Check {
    /// Nothing more important open: just do it.
    Go,
    /// No terminal to ask in: do it, but point it out.
    GoWithHint(String),
    /// You said no.
    Stop(String),
}

/// Before putting a task on today: is there anything more important? The order is
/// important and urgent, important, urgent, neither. If there are open tasks
/// higher up, Focus names their count and up to three of them and asks whether
/// it really should be this one. `also`: tasks from the same command don't count.
pub fn focus_check(store: &Store, nr: u32, also: &[u32]) -> Result<Check, String> {
    let i = index(store, nr)?;
    let t = &store.tasks[i];
    if t.status == Status::Today {
        return Ok(Check::Go);
    }
    let mine = rank(store, t);
    let mut higher: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|o| o.status == Status::Open && o.nr != nr && !also.contains(&o.nr))
        .filter(|o| rank(store, o) < mine)
        .collect();
    if higher.is_empty() {
        return Ok(Check::Go);
    }
    higher.sort_by_key(|o| (rank(store, o), o.due.is_none(), o.due, o.since));
    let examples: Vec<&Task> = higher.iter().take(3).copied().collect();

    if !term::is_interactive() {
        let nrs: Vec<String> = examples.iter().map(|o| o.nr.to_string()).collect();
        return Ok(Check::GoWithHint(tr!(
            "Hinweis: {} wichtigere Aufgaben sind offen, etwa {}.",
            "Note: {} more important tasks are open, for example {}.",
            higher.len(),
            nrs.join(", ")
        )));
    }

    let counts: Vec<String> = (0..mine)
        .filter_map(|r| {
            let n = higher.iter().filter(|o| rank(store, o) == r).count();
            (n > 0).then(|| format!("{n} {}", rank_label(r)))
        })
        .collect();
    let width = term::width().saturating_sub(10);
    println!(
        "\n {}\n {}",
        tr!("Aufgabe {nr} ist {}.", "Task {nr} is {}.", rank_label(mine)),
        match (i18n::en(), higher.len()) {
            (false, 1) => format!("Es gibt 1 wichtigere Aufgabe ({}):", counts.join(", ")),
            (false, n) => format!("Es gibt {n} wichtigere Aufgaben ({}):", counts.join(", ")),
            (true, 1) => format!("There is 1 more important task ({}):", counts.join(", ")),
            (true, n) => format!(
                "There are {n} more important tasks ({}):",
                counts.join(", ")
            ),
        }
    );
    for o in &examples {
        println!(
            "   {}  {}",
            term::dim(&format!("{:>3}", o.nr)),
            term::truncate(&view::summary(store, o), width)
        );
    }
    if higher.len() > examples.len() {
        println!(
            "   {}",
            term::dim(&tr!(
                "… und {} weitere",
                "… and {} more",
                higher.len() - examples.len()
            ))
        );
    }
    let yes = term::ask_no(&tr!(
        " Entspricht Aufgabe {nr} trotzdem deinem Fokus für heute? [j/N] ",
        " Does task {nr} still match your focus for today? [y/N] "
    ))
    .map_err(term::io_err)?;
    if yes {
        Ok(Check::Go)
    } else {
        Ok(Check::Stop(tr!(
            " Aufgabe {nr} bleibt, wo sie ist. Stattdessen: focus heute {}",
            " Task {nr} stays where it is. Instead: focus today {}",
            examples[0].nr
        )))
    }
}

/// `focus fertig 4`
pub fn done(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    let today = store.today;
    let t = &mut store.tasks[i];
    let was_today = t.status == Status::Today;
    t.on_today = was_today;
    t.status = Status::Done;
    t.done_on = Some(today);
    let mut msg = tr!(
        " {} Erledigt: {}",
        " {} Done: {}",
        term::green("✓"),
        t.display()
    );
    // Checking off a repeating task creates the next one.
    if let (Some(n), Some(due)) = (t.every, t.due) {
        let step = Days::new(7 * n as u64);
        let mut next = due + step;
        while next <= today {
            next = next + step;
        }
        let mut again = Task::new(t.text.clone(), Some(next), today);
        again.every = Some(n);
        again.notes = t.notes.clone();
        let j = store.add_task(again);
        msg.push_str(&tr!(
            "\n   ↻ Nächstes Mal: Aufgabe {}, fällig {}",
            "\n   ↻ Next time: task {}, due {}",
            store.tasks[j].nr,
            date::exact(next)
        ));
    }
    if was_today && store.today_open().is_empty() {
        msg.push_str(&format!(
            "\n   {}",
            term::green(trs!("Alles für heute geschafft.", "All done for today."))
        ));
    }
    Ok(msg)
}

/// `focus später 4`
pub fn later(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    if store.tasks[i].status != Status::Today {
        return Err(tr!(
            "Aufgabe {nr} steht nicht auf heute.",
            "Task {nr} isn't on today."
        ));
    }
    store.tasks[i].status = Status::Open;
    store.suggested = false;
    Ok(tr!(
        " Aufgabe {nr} ist wieder von heute herunter.",
        " Task {nr} is off today again."
    ))
}

/// `focus streichen 4`
pub fn strike(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    let today = store.today;
    let t = &mut store.tasks[i];
    t.status = Status::Archived;
    t.archived_on = Some(today);
    let series = if t.every.is_some() {
        trs!(" Die Wiederholung endet damit.", " That ends the repeat.")
    } else {
        ""
    };
    Ok(tr!(
        " Gestrichen: {}.{series}",
        " Dropped: {}.{series}",
        t.display()
    ))
}

/// `focus zurück 4` – brings back a done or dropped task from the archive.
/// `focus archiv löschen 4`: from the archive, irreversibly. The notes go too.
pub fn purge(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = store
        .find_restorable(nr)
        .ok_or_else(|| not_in_archive(nr))?;
    let t = store.tasks.remove(i);
    Ok(tr!(
        " {} Endgültig gelöscht: {}",
        " {} Deleted for good: {}",
        term::green("✓"),
        t.display()
    ))
}

/// `focus archiv leeren`: everything done and dropped, irreversibly.
pub fn purge_all(store: &mut Store) -> usize {
    let today = store.today;
    let before = store.tasks.len();
    store.tasks.retain(|t| !t.is_restorable(today));
    before - store.tasks.len()
}

/// How many tasks are in the archive right now.
pub fn archived_count(store: &Store) -> usize {
    store
        .tasks
        .iter()
        .filter(|t| t.is_restorable(store.today))
        .count()
}

fn not_in_archive(nr: u32) -> String {
    tr!(
        "Im Archiv gibt es keine Aufgabe {nr}. Was drin steht, zeigt: focus archiv",
        "There's no task {nr} in the archive. To see what's there: focus archive"
    )
}

/// “8 tasks deleted for good.”
pub fn purged_message(n: usize) -> String {
    match (i18n::en(), n) {
        (false, 1) => "1 Aufgabe endgültig gelöscht.".to_string(),
        (false, n) => format!("{n} Aufgaben endgültig gelöscht."),
        (true, 1) => "1 task deleted for good.".to_string(),
        (true, n) => format!("{n} tasks deleted for good."),
    }
}

pub fn restore(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = store
        .find_restorable(nr)
        .ok_or_else(|| not_in_archive(nr))?;
    let today = store.today;
    let old = store.tasks[i].clone();
    // Checking off a repeat created the next one – that one is removed again.
    let mut note = String::new();
    if old.status == Status::Done && old.every.is_some() {
        let next = store.tasks.iter().position(|t| {
            t.is_active()
                && t.text == old.text
                && t.every == old.every
                && t.since == today
                && t.due > old.due
        });
        if let Some(j) = next {
            let removed = store.tasks.remove(j);
            note = tr!(
                " Die schon angelegte nächste (Aufgabe {}) ist wieder weg.",
                " The next one that was already created (task {}) is gone again.",
                removed.nr
            );
        }
    }
    let i = store.find_restorable(nr).expect("eben gefunden");
    let back_today = old.status == Status::Done
        && old.on_today
        && store.today_open().len() < store::today_limit();
    let t = &mut store.tasks[i];
    t.status = if back_today {
        Status::Today
    } else {
        Status::Open
    };
    t.done_on = None;
    t.archived_on = None;
    t.on_today = false;
    t.since = today;
    let place = if back_today {
        trs!("wieder auf heute", "back on today")
    } else {
        trs!("wieder offen", "open again")
    };
    Ok(tr!(
        " Aufgabe {nr} ist {place}: {}.{note}",
        " Task {nr} is {place}: {}.{note}",
        t.display()
    ))
}

/// `focus abgeben 4 @tom`
pub fn delegate(store: &mut Store, nr: u32, person: &str) -> Result<String, String> {
    let name = tags::clean(person);
    if tags::key(name).is_empty() {
        return Err(tr!(
            "An wen? Zum Beispiel: focus abgeben {nr} @tom",
            "To whom? For example: focus delegate {nr} @tom"
        ));
    }
    let i = index(store, nr)?;
    let today = store.today;
    let t = &mut store.tasks[i];
    if t.status == Status::Today {
        store.suggested = false;
    }
    let t = &mut store.tasks[i];
    t.status = Status::Waiting;
    t.waiting_for = Some(name.to_string());
    t.since = today;
    let shown = tags::person_label(name);
    Ok(tr!(
        " Aufgabe {nr} liegt jetzt bei {shown}: {}",
        " Task {nr} is now with {shown}: {}",
        t.display()
    ))
}

/// What's due today belongs on today's list – as long as there's room.
/// The limit stays; once it's reached, Focus says how to swap.
fn due_today_note(store: &mut Store, nr: u32) -> Option<String> {
    let i = store.find(nr)?;
    let t = &store.tasks[i];
    if t.status != Status::Open || t.due.is_none_or(|d| d > store.today) {
        return None;
    }
    let why = if t.due < Some(store.today) {
        trs!("Schon überfällig", "Already overdue")
    } else {
        trs!("Fällig heute", "Due today")
    };
    if store.today_open().len() >= store::today_limit() {
        return Some(tr!(
            "{why}, aber heute ist voll. Tauschen: focus heute {nr} statt <Nr>",
            "{why}, but today is full. Swap: focus today {nr} instead <no>"
        ));
    }
    let i = store.move_to_end(i);
    store.tasks[i].status = Status::Today;
    store.suggested = false;
    Some(tr!("{why}, steht jetzt auf heute.", "{why}, now on today."))
}

fn new_topic_note(tag: &str, above: bool) -> String {
    let name = tags::topic_label(tag);
    if above {
        tr!(
            "Neues Thema {name}, über der Linie.",
            "New topic {name}, above the line."
        )
    } else {
        tr!(
            "Neues Thema {name}, unter der Linie. Ändern: focus themen ordnen",
            "New topic {name}, below the line. Change: focus topics order"
        )
    }
}

/// `focus ändern 4 …` – changes only what is given, in the same notation as when
/// writing it down. Plus `ohne termin`, `ohne thema` (or `#ohne`), `ohne @anna`.
pub fn change(store: &mut Store, nr: u32, raw: &str) -> Result<String, String> {
    let i = index(store, nr)?;
    let today = store.today;

    let tokens: Vec<&str> = raw.split_whitespace().collect();
    let mut clear_due = false;
    let mut clear_topic = false;
    let mut drop_persons: Vec<String> = Vec::new();
    let mut clear_every = false;
    let mut rest: Vec<&str> = Vec::new();
    let mut k = 0;
    while k < tokens.len() {
        if tags::is_no_topic(tokens[k]) {
            clear_topic = true;
            k += 1;
            continue;
        }
        if i18n::word(tokens[k]) == "ohne" && k + 1 < tokens.len() {
            let next = tokens[k + 1];
            let handled = match i18n::word(next).as_str() {
                "termin" | "datum" => {
                    clear_due = true;
                    clear_every = true;
                    true
                }
                "wiederholung" => {
                    clear_every = true;
                    true
                }
                "thema" => {
                    clear_topic = true;
                    true
                }
                _ if tags::is_tag(next, '@') => {
                    drop_persons.push(tags::key(tags::clean(next)));
                    true
                }
                _ => false,
            };
            if handled {
                k += 2;
                continue;
            }
        }
        rest.push(tokens[k]);
        k += 1;
    }

    let parsed = input::parse_change(&rest.join(" "), today);
    let given: Vec<&str> = parsed.text.split_whitespace().collect();
    let new_topic = given
        .iter()
        .find(|w| tags::is_tag(w, '#'))
        .map(|w| tags::clean(w).to_string());
    let new_persons: Vec<&str> = given
        .iter()
        .copied()
        .filter(|w| tags::is_tag(w, '@'))
        .collect();
    let new_words: Vec<&str> = given
        .iter()
        .copied()
        .filter(|w| !tags::is_tag(w, '#') && !tags::is_tag(w, '@'))
        .collect();
    if parsed.due.is_none()
        && !clear_every
        && !clear_due
        && !clear_topic
        && drop_persons.is_empty()
        && new_topic.is_none()
        && new_persons.is_empty()
        && new_words.is_empty()
    {
        return Err(tr!(
            "Was soll sich ändern? Zum Beispiel: focus ändern {nr} morgen",
            "What should change? For example: focus edit {nr} tomorrow"
        ));
    }

    let is_person = |w: &str, key: &str| tags::is_tag(w, '@') && tags::key(tags::clean(w)) == key;
    let mut words: Vec<String> = store.tasks[i]
        .text
        .split_whitespace()
        .map(String::from)
        .collect();
    if !new_words.is_empty() {
        // New text; people and topic of the task stay unless something else is given.
        let kept: Vec<String> = words
            .iter()
            .filter(|w| tags::is_tag(w, '@') || tags::is_tag(w, '#'))
            .cloned()
            .collect();
        words = new_words
            .iter()
            .map(|w| w.to_string())
            .chain(kept)
            .collect();
    }
    words.retain(|w| !drop_persons.iter().any(|k| is_person(w, k)));
    for p in &new_persons {
        let k = tags::key(tags::clean(p));
        if !words.iter().any(|w| is_person(w, &k)) {
            words.push(p.to_string());
        }
    }
    if clear_topic || new_topic.is_some() {
        words.retain(|w| !tags::is_tag(w, '#'));
    }
    if let Some(tp) = &new_topic {
        words.push(format!("#{tp}"));
    }
    if !words
        .iter()
        .any(|w| !tags::is_tag(w, '#') && !tags::is_tag(w, '@'))
    {
        return Err(tr!(
            "Dann bliebe von der Aufgabe kein Text übrig.",
            "That would leave the task without any text."
        ));
    }

    let mut notes = Vec::new();
    if let Some(tp) = &new_topic
        && let Some(above) = store.ensure_topic(tp)
    {
        notes.push(new_topic_note(tp, above));
    }
    let t = &mut store.tasks[i];
    t.text = words.join(" ");
    if let Some(d) = parsed.due {
        t.due = Some(d);
    } else if clear_due {
        t.due = None;
    }
    if parsed.every.is_some() {
        t.every = parsed.every;
    } else if clear_every {
        t.every = None;
    }
    t.since = today;
    if parsed.due.is_some()
        && let Some(n) = due_today_note(store, nr)
    {
        notes.insert(0, n);
    }
    let i = index(store, nr)?;
    let t = &store.tasks[i];
    let mut msg = tr!(
        " {} Aufgabe {nr} geändert: {}",
        " {} Task {nr} changed: {}",
        term::green("✓"),
        view::summary(store, t)
    );
    for n in notes {
        msg.push_str(&format!("\n   {}", term::dim(&n)));
    }
    Ok(msg)
}

/// `focus themen umbenennen haus garten` – in the list and in all tasks,
/// done ones included. If the new topic exists already, the two become one.
pub fn rename_topic(store: &mut Store, old: &str, new: &str) -> Result<String, String> {
    let all: Vec<String> = store.all_topics().cloned().collect();
    let from = match old.trim().parse::<usize>() {
        Ok(n) if (1..=all.len()).contains(&n) => all[n - 1].clone(),
        _ => all
            .iter()
            .find(|a| tags::key(a) == tags::key(old))
            .cloned()
            .ok_or_else(|| {
                tr!(
                    "Ein Thema „{}“ kenne ich nicht. Deine Themen: focus themen",
                    "I don't know a topic “{}”. Your topics: focus topics",
                    old.trim_start_matches('#')
                )
            })?,
    };
    let new_name = tags::display(new.trim().trim_start_matches('#'));
    if tags::key(&new_name).is_empty() {
        return Err(tr!(
            "Wie soll das Thema heißen? Zum Beispiel: focus themen umbenennen haus garten",
            "What should the topic be called? For example: focus topics rename house garden"
        ));
    }
    if tags::is_no_topic_key(&tags::key(&new_name)) {
        return Err(tr!(
            "„Ohne“ ist vergeben: #ohne heißt bei Focus „kein Thema“. Such dir einen anderen Namen aus.",
            "That name is taken: #none (and #ohne) means “no topic” in Focus. Pick another name."
        ));
    }
    let from_key = tags::key(&from);
    let merge_into = all
        .iter()
        .find(|n| tags::key(n) == tags::key(&new_name) && tags::key(n) != from_key)
        .cloned();
    let target = merge_into.clone().unwrap_or_else(|| new_name.clone());
    let new_tag = format!("#{}", tags::to_tag(&target));

    let mut changed = 0;
    for t in &mut store.tasks {
        if t.topic_tag().map(|g| tags::key(&g)) != Some(from_key.clone()) {
            continue;
        }
        let words: Vec<String> = t
            .text
            .split_whitespace()
            .map(|w| {
                if tags::is_tag(w, '#') && tags::key(tags::clean(w)) == from_key {
                    new_tag.clone()
                } else {
                    w.to_string()
                }
            })
            .collect();
        t.text = words.join(" ");
        if t.is_active() {
            changed += 1;
        }
    }

    let count = match changed {
        0 => tr!("keine offene Aufgabe", "no open tasks"),
        1 => tr!("1 offene Aufgabe", "1 open task"),
        n => tr!("{n} offene Aufgaben", "{n} open tasks"),
    };
    // The notes move along; when merging, they're appended.
    if let Some(moved) = store.topic_notes.remove(&from_key) {
        store
            .topic_notes
            .entry(tags::key(&target))
            .or_default()
            .extend(moved);
    }
    if let Some(target) = merge_into {
        store.important.retain(|n| tags::key(n) != from_key);
        store.other.retain(|n| tags::key(n) != from_key);
        Ok(tr!(
            " {} „{from}“ und „{target}“ sind jetzt ein Thema: „{target}“ ({count} umgezogen).",
            " {} “{from}” and “{target}” are one topic now: “{target}” ({count} moved).",
            term::green("✓")
        ))
    } else {
        for n in store.important.iter_mut().chain(store.other.iter_mut()) {
            if tags::key(n) == from_key {
                *n = new_name.clone();
            }
        }
        Ok(tr!(
            " {} „{from}“ heißt jetzt „{new_name}“ ({count} geändert).",
            " {} “{from}” is now called “{new_name}” ({count} changed).",
            term::green("✓")
        ))
    }
}

/// Gives a task a topic (number from the topic list or a name).
pub fn set_topic(store: &mut Store, nr: u32, choice: &str) -> Result<String, String> {
    let i = index(store, nr)?;
    let all: Vec<String> = store.all_topics().cloned().collect();
    let name = match choice.trim().parse::<usize>() {
        Ok(n) if (1..=all.len()).contains(&n) => all[n - 1].clone(),
        Ok(_) => {
            return Err(tr!(
                "Ein Thema {choice} gibt es nicht.",
                "There's no topic {choice}."
            ));
        }
        Err(_) => choice.trim().trim_start_matches('#').to_string(),
    };
    if tags::key(&name).is_empty() {
        return Err(tr!(
            "Da fehlt der Name des Themas.",
            "The topic name is missing."
        ));
    }
    if tags::is_no_topic_key(&tags::key(&name)) {
        let today = store.today;
        let t = &mut store.tasks[i];
        t.text = t
            .text
            .split_whitespace()
            .filter(|w| !tags::is_tag(w, '#'))
            .collect::<Vec<_>>()
            .join(" ");
        t.since = today;
        return Ok(tr!(" ohne Thema", " no topic"));
    }
    let tag = tags::to_tag(&name);
    let existing = all
        .iter()
        .find(|n| tags::key(n) == tags::key(&name))
        .cloned();
    let today = store.today;
    let t = &mut store.tasks[i];
    let mut words: Vec<&str> = t
        .text
        .split_whitespace()
        .filter(|w| !tags::is_tag(w, '#'))
        .collect();
    let tagged = format!("#{tag}");
    words.push(&tagged);
    t.text = words.join(" ");
    t.since = today;
    let mut msg = tr!(
        " Thema „{}“",
        " Topic “{}”",
        existing.clone().unwrap_or_else(|| tags::display(&tag))
    );
    if existing.is_none() {
        match store.ensure_topic(&tag) {
            Some(true) => msg.push_str(trs!(
                " ist neu und steht über der Linie.",
                " is new and above the line."
            )),
            Some(false) => msg.push_str(trs!(
                " ist neu und steht unter der Linie.",
                " is new and below the line."
            )),
            None => {}
        }
    }
    Ok(msg)
}

/// A topic from its number in `focus themen ordnen`.
fn topic_by_nr(all: &[String], w: &str) -> Result<String, String> {
    match w.parse::<usize>() {
        Ok(n) if (1..=all.len()).contains(&n) => Ok(all[n - 1].clone()),
        Ok(n) => Err(tr!(
            "Ein Thema {n} gibt es nicht. Die Nummern zeigt: focus themen ordnen",
            "There's no topic {n}. The numbers are in: focus topics order"
        )),
        Err(_) => Err(tr!(
            "Themen ordnest du mit ihren Nummern, „{w}“ ist keine. Die Nummern zeigt: focus themen ordnen",
            "Topics are ordered by their numbers, “{w}” isn't one. The numbers are in: focus topics order"
        )),
    }
}

/// `focus themen ordnen 1 3 4` picks the important topics,
/// `focus themen ordnen 2 statt 3` swaps one.
pub fn reorder(store: &mut Store, picks: &[String]) -> Result<String, String> {
    let all = store.numbered_topics();
    if let Some(p) = picks.iter().position(|w| i18n::word(w) == "statt") {
        let ([new], [old]) = (&picks[..p], &picks[p + 1..]) else {
            return Err(tr!(
                "So geht es: focus themen ordnen 2 statt 3",
                "Like this: focus topics order 2 instead 3"
            ));
        };
        let new = topic_by_nr(&all, new)?;
        let old = topic_by_nr(&all, old)?;
        if store.important.contains(&new) {
            return Err(tr!(
                "{new} ist schon wichtig.",
                "{new} is already important."
            ));
        }
        let Some(slot) = store.important.iter().position(|n| *n == old) else {
            return Err(tr!(
                "{old} ist gerade nicht wichtig, da gibt es nichts zu tauschen.",
                "{old} isn't important right now, so there's nothing to swap."
            ));
        };
        store.important[slot] = new.clone();
        store.important.sort_by_key(|n| tags::key(n));
        store.other = all
            .into_iter()
            .filter(|n| !store.important.contains(n))
            .collect();
        return Ok(tr!(
            " {new} ist jetzt wichtig, {old} nicht mehr.",
            " {new} is important now, {old} no longer."
        ));
    }

    let limit = store::important_limit();
    if picks.len() > limit {
        return Err(tr!(
            "Höchstens {limit} Themen dürfen über der Linie stehen. Genau darum geht es bei Focus: Wenn alles wichtig ist, ist nichts wichtig.",
            "At most {limit} topics can be above the line. That's the whole point of Focus: if everything is important, nothing is."
        ));
    }
    let mut chosen: Vec<String> = Vec::new();
    for p in picks {
        let name = topic_by_nr(&all, p)?;
        if chosen.contains(&name) {
            return Err(tr!(
                "„{name}“ steht doppelt da.",
                "“{name}” is in there twice."
            ));
        }
        chosen.push(name);
    }
    chosen.sort_by_key(|n| tags::key(n));
    store.other = all.into_iter().filter(|n| !chosen.contains(n)).collect();
    store.important = chosen;
    let msg = if store.important.is_empty() {
        tr!(
            " Über der Linie steht jetzt kein Thema. Dann ist nichts wichtig – sicher?",
            " No topic is above the line now. Then nothing is important – sure?"
        )
    } else {
        tr!(
            " Wichtig sind jetzt: {}",
            " Important now: {}",
            store.important.join(", ")
        )
    };
    Ok(msg)
}

/// `focus themen ordnen` without numbers: show all topics with their number and
/// ask in the terminal. `None` if nothing changed.
pub fn reorder_interactive(store: &mut Store) -> Result<Option<String>, String> {
    if store.all_topics().next().is_none() {
        println!(
            "{}",
            tr!(
                " Noch keine Themen. Schreib #thema in eine Aufgabe.",
                " No topics yet. Write #topic into a task."
            )
        );
        return Ok(None);
    }
    if !term::is_interactive() {
        print!("{}", view::topic_order(store, true));
        return Ok(None);
    }
    print!("{}", view::topic_order(store, false));
    let limit = store::important_limit();
    let answer = term::read_line(&tr!(
        " Nummern der {limit} wichtigen Themen (z. B. 1 3 4) oder ein Tausch (2 statt 3).\n Enter lässt alles, wie es ist: ",
        " Numbers of the {limit} important topics (e.g. 1 3 4) or a swap (2 instead 3).\n Enter leaves everything as it is: "
    ))
    .map_err(term::io_err)?
    .unwrap_or_default();
    if answer.trim().is_empty() {
        println!("{}", tr!(" Nichts geändert.", " Nothing changed."));
        return Ok(None);
    }
    let picks: Vec<String> = answer
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    reorder(store, &picks).map(Some)
}

/// For the review: “follow up with Anna” as a new task on today.
pub fn follow_up(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    let today = store.today;
    let t = &store.tasks[i];
    let who = t.waiting_for.clone().unwrap_or_default();
    let mut text = tr!(
        "Bei {} nachhaken: {}",
        "Follow up with {}: {}",
        tags::display(&who),
        t.display()
    );
    if let Some(tag) = t.topic_tag() {
        text.push_str(&format!(" #{tag}"));
    }
    store.tasks[i].since = today;
    let new = store.add_task(Task::new(text, None, today));
    let new_nr = store.tasks[new].nr;
    put_today(store, new_nr, None)
}

/// “This week”: due on Sunday, unless it's already due earlier. If the
/// weekend doesn't count, it's Friday (on the weekend itself it stays
/// Sunday).
pub fn this_week(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    let today = store.today;
    let mut sunday = date::end_of_week(today);
    if !store.weekend && today.weekday().num_days_from_monday() < 5 {
        sunday = sunday - Days::new(2);
    }
    let t = &mut store.tasks[i];
    // An earlier due date stays, a past one doesn't.
    t.due = Some(match t.due {
        Some(d) if d >= today && d < sunday => d,
        _ => sunday,
    });
    t.since = today;
    Ok(tr!(" fällig {}", " due {}", date::exact(t.due.unwrap())))
}

pub fn keep(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    store.tasks[i].since = store.today;
    Ok(tr!(" bleibt, wie sie ist.", " stays as it is."))
}

pub fn back_to_me(store: &mut Store, nr: u32) -> Result<String, String> {
    let i = index(store, nr)?;
    let today = store.today;
    let t = &mut store.tasks[i];
    t.status = Status::Open;
    t.waiting_for = None;
    t.since = today;
    Ok(tr!(" liegt wieder bei dir.", " is back with you."))
}

pub fn parse_nr(s: &str) -> Result<u32, String> {
    let s = s.trim().trim_end_matches([',', '.']);
    match s.parse::<u32>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(tr!(
            "„{s}“ ist keine Aufgabennummer. Die Nummern siehst du mit: focus alles",
            "“{s}” isn't a task number. You can see the numbers with: focus all"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use std::path::PathBuf;

    fn empty_store() -> Store {
        Store::parse(
            "",
            PathBuf::from("t.md"),
            NaiveDate::from_ymd_opt(2026, 11, 26).unwrap(),
        )
    }

    #[test]
    fn the_first_three_topics_are_important_the_fourth_is_not() {
        let mut s = empty_store();
        for t in ["A #eins", "B #zwei", "C #drei", "D #vier"] {
            add(&mut s, t).unwrap();
        }
        assert_eq!(s.important, vec!["Eins", "Zwei", "Drei"]);
        assert_eq!(s.other, vec!["Vier"]);
    }

    #[test]
    fn today_takes_at_most_three() {
        let mut s = empty_store();
        for t in ["A", "B", "C", "D"] {
            add(&mut s, t).unwrap();
        }
        for nr in 1..=3 {
            put_today(&mut s, nr, None).unwrap();
        }
        assert!(put_today(&mut s, 4, None).is_err());
        put_today(&mut s, 4, Some(2)).unwrap();
        let heute: Vec<u32> = s.today_open().iter().map(|&i| s.tasks[i].nr).collect();
        assert_eq!(heute, vec![1, 3, 4]);
    }

    #[test]
    fn ordering_rejects_more_than_three_important_topics() {
        let mut s = empty_store();
        for t in ["A #eins", "B #zwei", "C #drei", "D #vier"] {
            add(&mut s, t).unwrap();
        }
        let four: Vec<String> = ["1", "2", "3", "4"].iter().map(|s| s.to_string()).collect();
        assert!(reorder(&mut s, &four).is_err());
        // Numbers by alphabet: 1 Drei, 2 Eins, 3 Vier, 4 Zwei.
        let picks: Vec<String> = ["3", "2"].iter().map(|s| s.to_string()).collect();
        reorder(&mut s, &picks).unwrap();
        assert_eq!(s.important, vec!["Eins", "Vier"]);
        assert_eq!(s.other, vec!["Drei", "Zwei"]);
        let name: Vec<String> = ["eins"].iter().map(|s| s.to_string()).collect();
        assert!(reorder(&mut s, &name).is_err());
    }

    #[test]
    fn topics_swap_with_instead() {
        let mut s = empty_store();
        for t in ["A #eins", "B #zwei", "C #drei"] {
            add(&mut s, t).unwrap();
        }
        let w = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        // 1 Drei, 2 Eins, 3 Zwei
        reorder(&mut s, &w(&["2", "3"])).unwrap();
        reorder(&mut s, &w(&["1", "statt", "3"])).unwrap();
        assert_eq!(s.important, vec!["Drei", "Eins"]);
        assert_eq!(s.other, vec!["Zwei"]);
        assert!(reorder(&mut s, &w(&["1", "statt", "2"])).is_err());
        assert!(reorder(&mut s, &w(&["3", "statt", "3"])).is_err());
        assert!(reorder(&mut s, &w(&["3", "statt"])).is_err());
    }

    #[test]
    fn delegate_and_take_back() {
        let mut s = empty_store();
        add(&mut s, "Fotos schicken").unwrap();
        delegate(&mut s, 1, "@anna").unwrap();
        assert_eq!(s.tasks[0].status, Status::Waiting);
        assert_eq!(s.tasks[0].waiting_for.as_deref(), Some("anna"));
        back_to_me(&mut s, 1).unwrap();
        assert_eq!(s.tasks[0].status, Status::Open);
    }

    #[test]
    fn giving_a_topic_replaces_the_old_one() {
        let mut s = empty_store();
        add(&mut s, "Keller ausmisten #haus").unwrap();
        set_topic(&mut s, 1, "Eigenes Projekt").unwrap();
        assert_eq!(s.tasks[0].text, "Keller ausmisten #eigenes-projekt");
    }

    #[test]
    fn edit_changes_only_what_is_given() {
        let mut s = empty_store();
        add(&mut s, "Mit @anna Urlaub abstimmen").unwrap();
        change(&mut s, 1, "#familie").unwrap();
        assert_eq!(s.tasks[0].text, "Mit @anna Urlaub abstimmen #familie");
        change(&mut s, 1, "@tom morgen").unwrap();
        assert_eq!(s.tasks[0].text, "Mit @anna Urlaub abstimmen #familie @tom");
        assert!(s.tasks[0].due.is_some());
        change(&mut s, 1, "ohne termin ohne @anna").unwrap();
        assert_eq!(s.tasks[0].text, "Mit Urlaub abstimmen #familie @tom");
        assert!(s.tasks[0].due.is_none());
        change(&mut s, 1, "Urlaub buchen").unwrap();
        assert_eq!(s.tasks[0].text, "Urlaub buchen #familie @tom");
        change(&mut s, 1, "ohne thema").unwrap();
        assert_eq!(s.tasks[0].text, "Urlaub buchen @tom");
        assert!(change(&mut s, 1, "").is_err());
    }

    #[test]
    fn due_today_goes_on_the_list_while_there_is_room() {
        let mut s = empty_store();
        let msg = add(&mut s, "Rechnung zahlen heute").unwrap();
        assert!(msg.contains("steht jetzt auf heute"));
        add(&mut s, "Keller").unwrap();
        add(&mut s, "Bericht morgen").unwrap();
        // A due date tomorrow doesn't change the list.
        assert_eq!(s.today_open().len(), 1);
        change(&mut s, 2, "heute").unwrap();
        assert_eq!(s.today_open().len(), 2);
        // Other changes put nothing on today, even if due today.
        later(&mut s, 2).unwrap();
        change(&mut s, 2, "#haus").unwrap();
        assert_eq!(s.today_open().len(), 1);
    }

    #[test]
    fn due_today_with_a_full_list_names_the_swap() {
        let mut s = empty_store();
        for t in ["A", "B", "C", "D"] {
            add(&mut s, t).unwrap();
        }
        for nr in 1..=3 {
            put_today(&mut s, nr, None).unwrap();
        }
        let msg = change(&mut s, 4, "heute").unwrap();
        assert!(msg.contains("focus heute 4 statt <Nr>"), "{msg}");
        assert_eq!(s.today_open().len(), 3);
    }

    #[test]
    fn a_repeat_creates_the_next_one_when_checked_off() {
        let mut s = empty_store();
        let msg = add(&mut s, "Wochenplan #arbeit jeden montag").unwrap();
        assert!(msg.contains("jeden Montag"), "{msg}");
        let msg = done(&mut s, 1).unwrap();
        assert!(
            msg.contains("Nächstes Mal: Aufgabe 2, fällig Montag 7.12."),
            "{msg}"
        );
        // Mistake: restoring brings back the old one and removes the next one again.
        restore(&mut s, 1).unwrap();
        let open_nrs: Vec<u32> = s
            .tasks
            .iter()
            .filter(|t| t.is_active())
            .map(|t| t.nr)
            .collect();
        assert_eq!(open_nrs, vec![1]);
        assert_eq!(s.tasks[0].due.map(date::to_file), Some("30.11.2026".into()));
    }

    #[test]
    fn restore_brings_done_to_today_and_dropped_back() {
        let mut s = empty_store();
        add(&mut s, "A").unwrap();
        add(&mut s, "B").unwrap();
        put_today(&mut s, 1, None).unwrap();
        done(&mut s, 1).unwrap();
        strike(&mut s, 2).unwrap();
        assert!(restore(&mut s, 1).unwrap().contains("wieder auf heute"));
        assert!(restore(&mut s, 2).unwrap().contains("wieder offen"));
        assert!(restore(&mut s, 2).is_err());
    }

    #[test]
    fn edit_sets_and_removes_the_repeat() {
        let mut s = empty_store();
        add(&mut s, "Gießen").unwrap();
        change(&mut s, 1, "alle 2 wochen freitag").unwrap();
        assert_eq!(s.tasks[0].every, Some(2));
        change(&mut s, 1, "ohne wiederholung").unwrap();
        assert_eq!(s.tasks[0].every, None);
        assert!(s.tasks[0].due.is_some());
    }

    #[test]
    fn edit_creates_a_new_topic() {
        let mut s = empty_store();
        add(&mut s, "Keller ausmisten").unwrap();
        let msg = change(&mut s, 1, "#haus").unwrap();
        assert!(msg.contains("Neues Thema #haus"));
        assert_eq!(s.important, vec!["Haus"]);
    }

    #[test]
    fn rename_changes_list_and_tasks() {
        let mut s = empty_store();
        add(&mut s, "Bericht #arbiet").unwrap();
        add(&mut s, "Angebot #arbiet").unwrap();
        done(&mut s, 2).unwrap();
        rename_topic(&mut s, "arbiet", "Arbeit").unwrap();
        assert_eq!(s.important, vec!["Arbeit"]);
        assert_eq!(s.tasks[0].text, "Bericht #arbeit");
        // Done tasks move along too, so the dots for the week stay right.
        assert_eq!(s.tasks[1].text, "Angebot #arbeit");
    }

    #[test]
    fn renaming_to_an_existing_topic_merges() {
        let mut s = empty_store();
        add(&mut s, "A #arbeit").unwrap();
        add(&mut s, "B #job").unwrap();
        let msg = rename_topic(&mut s, "job", "arbeit").unwrap();
        assert!(msg.contains("ein Thema"));
        assert_eq!(s.important, vec!["Arbeit"]);
        assert_eq!(s.tasks[1].text, "B #arbeit");
        assert!(rename_topic(&mut s, "gibtsnicht", "x").is_err());
    }

    #[test]
    fn follow_up_lands_on_today() {
        let mut s = empty_store();
        add(&mut s, "Fotos schicken #familie").unwrap();
        delegate(&mut s, 1, "@anna").unwrap();
        follow_up(&mut s, 1).unwrap();
        let heute: Vec<&str> = s
            .today_open()
            .iter()
            .map(|&i| s.tasks[i].text.as_str())
            .collect();
        assert_eq!(heute, vec!["Bei Anna nachhaken: Fotos schicken #familie"]);
    }
}
