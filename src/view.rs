//! The views. Each returns finished text; printing happens in `main`.

use std::collections::HashMap;
use std::path::Path;

use jiff::civil::Date;

use crate::store::{self, KEEP_DAYS, Status, Store, Task};
use crate::{date, i18n, list, notes, tags, term, tr, trs};

#[derive(Clone, Copy)]
enum Tone {
    Plain,
    Dim,
    Warn,
    Alarm,
}

fn tone(s: &str, t: Tone) -> String {
    match t {
        Tone::Plain => s.to_string(),
        Tone::Dim => term::dim(s),
        Tone::Warn => term::yellow(s),
        Tone::Alarm => term::red(s),
    }
}

struct Row {
    nr: u32,
    mark: &'static str,
    text: String,
    /// ↗ or ✎ after the text if there are notes. Stays when truncating.
    marker: &'static str,
    mid: (String, Tone),
    right: (String, Tone),
    faded: bool,
}

struct Block {
    title: String,
    hint: String,
    rows: Vec<Row>,
    note: Option<String>,
}

fn due_cell(store: &Store, task: &Task) -> (String, Tone) {
    match task.due {
        None => (String::new(), Tone::Plain),
        Some(d) => {
            let n = crate::date::diff(d, store.today);
            let t = if n < 0 {
                Tone::Alarm
            } else if n <= 2 {
                Tone::Warn
            } else {
                Tone::Dim
            };
            let label = date::due_label(d, store.today);
            let label = if task.every.is_some() {
                format!("↻ {label}")
            } else {
                label
            };
            (label, t)
        }
    }
}

fn topic_cell(store: &Store, t: &Task) -> (String, Tone) {
    (store.topic_label(t).unwrap_or_default(), Tone::Dim)
}

fn row(store: &Store, t: &Task, mark: &'static str) -> Row {
    Row {
        nr: t.nr,
        mark,
        text: t.display(),
        marker: t.marker(),
        mid: due_cell(store, t),
        right: topic_cell(store, t),
        faded: false,
    }
}

/// Exactly `w` columns; a marker for notes stays at the end even if the
/// text has to be truncated.
fn fit_marked(text: &str, marker: &str, w: usize) -> String {
    if marker.is_empty() || w < 4 {
        return term::pad_right(&term::truncate_words(text, w), w);
    }
    let body = term::truncate_words(text, w - 2);
    term::pad_right(&format!("{body} {marker}"), w)
}

/// All blocks of a view with shared columns.
fn layout(blocks: &[Block], width: usize) -> String {
    let rows = blocks.iter().flat_map(|b| b.rows.iter());
    let mid_w = rows
        .clone()
        .map(|r| term::text_width(&r.mid.0))
        .max()
        .unwrap_or(0);
    let right_w = rows
        .map(|r| term::text_width(&r.right.0))
        .max()
        .unwrap_or(0)
        .min(18);
    let fixed =
        7 + if mid_w > 0 { mid_w + 2 } else { 0 } + if right_w > 0 { right_w + 2 } else { 0 };
    let text_w = width.saturating_sub(fixed).max(12);

    let mut out = String::new();
    for b in blocks {
        if b.rows.is_empty() && b.note.is_none() {
            continue;
        }
        out.push(' ');
        out.push_str(&term::bold(&b.title));
        if !b.hint.is_empty() {
            out.push_str("   ");
            out.push_str(&term::dim(&b.hint));
        }
        out.push('\n');
        for r in &b.rows {
            let nr = if r.nr > 0 {
                format!("{:>3}", r.nr)
            } else {
                "   ".into()
            };
            let mut plain_line = String::new();
            let mut line = String::new();
            let text = fit_marked(&r.text, r.marker, text_w);
            plain_line.push_str(&format!(" {nr} {} {text}", r.mark));
            line.push_str(&format!(
                " {} {} {text}",
                term::dim(&nr),
                mark_style(r.mark)
            ));
            if mid_w > 0 {
                let m = term::pad_left(&r.mid.0, mid_w);
                plain_line.push_str(&format!("  {m}"));
                line.push_str(&format!("  {}", tone(&m, r.mid.1)));
            }
            if right_w > 0 {
                let m = term::fit(&r.right.0, right_w);
                plain_line.push_str(&format!("  {m}"));
                line.push_str(&format!("  {}", tone(&m, r.right.1)));
            }
            if r.faded {
                out.push_str(&term::dim(plain_line.trim_end()));
            } else if term::color() {
                out.push_str(&line);
            } else {
                out.push_str(plain_line.trim_end());
            }
            out.push('\n');
        }
        if let Some(n) = &b.note {
            out.push_str(&format!("       {}\n", term::dim(n)));
        }
        out.push('\n');
    }
    out
}

fn mark_style(mark: &str) -> String {
    match mark {
        "▶" => term::cyan(mark),
        "✓" => term::green(mark),
        _ => term::dim(mark),
    }
}

/// Header line with a rule below, also for other modules.
pub fn header_line(left: &str, right: &str, width: usize) -> String {
    header(left, right, width)
}

fn header(left: &str, right: &str, width: usize) -> String {
    let gap = width
        .saturating_sub(2 + term::text_width(left) + term::text_width(right))
        .max(2);
    let mut s = format!(" {}", term::bold(left));
    if !right.is_empty() {
        s.push_str(&" ".repeat(gap));
        s.push_str(&term::dim(right));
    }
    s.push('\n');
    s.push(' ');
    s.push_str(&term::dim(&"─".repeat(width.saturating_sub(2))));
    s.push('\n');
    s
}

/// `focus` – what's on for today.
pub fn today(store: &Store) -> String {
    let width = term::list_width();
    let done = store.done_today();
    let open = store.today_open();
    let total = done.len() + open.len();
    let right = if total > 0 {
        tr!("{} von {} erledigt", "{} of {} done", done.len(), total)
    } else {
        String::new()
    };
    let mut out = header(&date::long(store.today), &right, width);

    if !store.tasks.iter().any(Task::is_active) && done.is_empty() {
        out.push_str(&welcome());
        return out;
    }
    out.push('\n');

    let mut rows: Vec<Row> = Vec::new();
    for &i in &done {
        let mut r = row(store, &store.tasks[i], "✓");
        r.nr = 0;
        r.mid = (String::new(), Tone::Plain);
        r.faded = true;
        rows.push(r);
    }
    for (n, &i) in open.iter().enumerate() {
        rows.push(row(store, &store.tasks[i], if n == 0 { "▶" } else { "·" }));
    }
    let any_open = store.tasks.iter().any(|t| t.status == Status::Open);
    let suggestion: Vec<String> = store
        .suggestion(&[])
        .iter()
        .map(|&i| store.tasks[i].nr.to_string())
        .collect();
    let note = if open.is_empty() && !done.is_empty() {
        Some(tr!("Alles für heute geschafft.", "All done for today."))
    } else if open.is_empty() && !suggestion.is_empty() {
        Some(tr!(
            "Noch nichts für heute. Mein Vorschlag: focus heute {}",
            "Nothing for today yet. My suggestion: focus today {}",
            suggestion.join(" ")
        ))
    } else if open.is_empty() && any_open {
        let limit = store::today_limit();
        Some(tr!(
            "Noch nichts für heute. Wähle bis zu {limit}: focus heute <Nr>  (Nummern: focus alles)",
            "Nothing for today yet. Pick up to {limit}: focus today <no>  (numbers: focus all)"
        ))
    } else if open.is_empty() {
        Some(tr!("Noch nichts für heute.", "Nothing for today yet."))
    } else {
        None
    };
    let hint = if store.suggested && !open.is_empty() {
        tr!(
            "Vorschlag von Focus · tauschen: focus heute <Nr>",
            "Suggested by Focus · swap: focus today <no>"
        )
    } else {
        String::new()
    };

    let urgent = |important: bool| -> Vec<&Task> {
        let mut v: Vec<&Task> = store
            .tasks
            .iter()
            .filter(|t| {
                t.status == Status::Open && store.is_urgent(t) && store.is_important(t) == important
            })
            .collect();
        v.sort_by_key(|t| t.due);
        v
    };
    let must = urgent(true);
    let quick = urgent(false);

    let blocks = vec![
        Block {
            title: tr!("HEUTE", "TODAY"),
            hint,
            rows,
            note,
        },
        Block {
            title: tr!("DRINGEND UND WICHTIG", "URGENT AND IMPORTANT"),
            hint: tr!("→ gehört eigentlich auf heute", "→ really belongs on today"),
            rows: must.iter().map(|t| row(store, t, "·")).collect(),
            note: None,
        },
        Block {
            title: tr!("DRINGEND, ABER NICHT WICHTIG", "URGENT, BUT NOT IMPORTANT"),
            hint: tr!(
                "→ schnell erledigen oder abgeben",
                "→ do it quickly or delegate"
            ),
            rows: quick.iter().map(|t| row(store, t, "·")).collect(),
            note: None,
        },
    ];
    out.push_str(&layout(&blocks, width));

    let rest = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open)
        .count()
        - must.len()
        - quick.len();
    let waiting = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Waiting)
        .count();
    let overdue = store.tasks.iter().filter(|t| store.is_overdue(t)).count();
    let stale = store
        .tasks
        .iter()
        .filter(|t| !store.is_overdue(t) && store.is_stale(t))
        .count();
    let mut parts = Vec::new();
    if rest > 0 {
        parts.push(tr!("{rest} weitere offen", "{rest} more open"));
    }
    if waiting > 0 {
        parts.push(tr!(
            "{waiting} {} auf andere",
            "{waiting} waiting on others{}",
            if i18n::en() {
                ""
            } else if waiting == 1 {
                "wartet"
            } else {
                "warten"
            }
        ));
    }
    if overdue > 0 {
        parts.push(tr!("{overdue} überfällig", "{overdue} overdue"));
    }
    if stale > 0 {
        parts.push(tr!(
            "{stale} {} schon lange",
            "{stale} {} been sitting for a while",
            match (i18n::en(), stale == 1) {
                (false, true) => "liegt",
                (false, false) => "liegen",
                (true, true) => "has",
                (true, false) => "have",
            }
        ));
    }
    if !parts.is_empty() {
        let next = if stale + overdue > 0 {
            tr!("focus aufräumen", "focus review")
        } else {
            tr!("focus alles", "focus all")
        };
        if let Some(last) = parts.last_mut() {
            last.push_str(&format!(" → {next}"));
        }
        out.push_str(&hint_lines(&parts, width));
    }
    out
}

fn welcome() -> String {
    tr!(
        "\n Noch keine Aufgaben. Schreib die erste auf:\n\n   {}\n\n {}\n {}\n",
        "\n No tasks yet. Write down the first one:\n\n   {}\n\n {}\n {}\n",
        term::bold(trs!(
            "focus + Präsentation vorbereiten #arbeit morgen",
            "focus + prepare presentation #work tomorrow"
        )),
        term::dim(trs!(
            "#arbeit ist das Thema, morgen der Termin. Beides darfst du weglassen.",
            "#work is the topic, tomorrow the due date. You can leave out both."
        )),
        term::dim(trs!(
            "Alle Befehle: focus hilfe",
            "All commands: focus help"
        )),
    )
}

/// “2 liegen bei anderen: focus personen”
fn waiting_note(waiting: usize) -> String {
    if i18n::en() {
        format!("{waiting} with others: focus people")
    } else if waiting == 1 {
        format!("{waiting} liegt bei anderen: focus personen")
    } else {
        format!("{waiting} liegen bei anderen: focus personen")
    }
}

/// `focus alles` – the four quadrants.
pub fn matrix(store: &Store) -> String {
    let width = term::width();
    let mut q: [Vec<&Task>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for t in store
        .tasks
        .iter()
        .filter(|t| matches!(t.status, Status::Today | Status::Open))
    {
        let i = match (store.is_important(t), store.is_urgent(t)) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        };
        q[i].push(t);
    }
    q[0].sort_by_key(|t| t.due);
    q[1].sort_by_key(|t| (store.topic_rank(t), t.due.is_none(), t.due, t.since));
    q[2].sort_by_key(|t| t.due);
    q[3].sort_by_key(|t| (t.due.is_none(), t.due, t.since));

    let waiting = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Waiting)
        .count();
    if q.iter().all(Vec::is_empty) {
        let mut s = tr!("\n Keine offenen Aufgaben.\n", "\n No open tasks.\n");
        if waiting > 0 {
            s.push_str(&format!(" {}\n", term::dim(&waiting_note(waiting))));
        }
        return s;
    }

    let right = |t: &Task, quadrant: usize| -> String {
        let age = crate::date::diff(store.today, t.since);
        match (quadrant, t.due) {
            (3, _) if age >= 14 => tr!("{age} Tage", "{age} days"),
            (_, Some(d)) => date::due_short(d, store.today),
            _ => String::new(),
        }
    };

    let mut out = String::from("\n");
    if width >= 72 {
        out.push_str(&matrix_wide(store, &q, width, &right));
    } else {
        let titles = if i18n::en() {
            [
                ("IMPORTANT AND URGENT", "do"),
                ("IMPORTANT, NOT URGENT", "plan"),
                ("URGENT, NOT IMPORTANT", "quick or delegate"),
                ("NEITHER", "drop?"),
            ]
        } else {
            [
                ("WICHTIG UND DRINGEND", "tun"),
                ("WICHTIG, NICHT DRINGEND", "planen"),
                ("DRINGEND, NICHT WICHTIG", "schnell oder abgeben"),
                ("WEDER NOCH", "streichen?"),
            ]
        };
        let blocks: Vec<Block> = (0..4)
            .map(|i| Block {
                title: format!("{} · {}", titles[i].0, q[i].len()),
                hint: format!("→ {}", titles[i].1),
                rows: q[i]
                    .iter()
                    .map(|t| Row {
                        nr: t.nr,
                        mark: if t.status == Status::Today {
                            "▶"
                        } else {
                            " "
                        },
                        text: t.display(),
                        marker: t.marker(),
                        mid: (right(t, i), Tone::Dim),
                        right: topic_cell(store, t),
                        faded: false,
                    })
                    .collect(),
                note: None,
            })
            .collect();
        out.push_str(&layout(&blocks, width));
    }

    let total: usize = q.iter().map(Vec::len).sum();
    let on_today = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Today)
        .count();
    let mut legend = vec![match (i18n::en(), on_today) {
        (false, 0) => format!("{total} offen"),
        (false, 1) => format!("{total} offen, ▶ 1 davon steht auf heute"),
        (false, n) => format!("{total} offen, ▶ {n} davon stehen auf heute"),
        (true, 0) => format!("{total} open"),
        (true, n) => format!("{total} open, ▶ {n} of them on today"),
    }];
    if store
        .tasks
        .iter()
        .any(|t| t.is_active() && t.topic_tag().is_none())
    {
        legend.push(tr!(
            "ohne Thema zählt als nicht wichtig",
            "no topic counts as not important"
        ));
    }
    if waiting > 0 {
        legend.push(waiting_note(waiting));
    }
    out.push_str(&hint_lines(&legend, width));
    out
}

/// `focus termine` – everything with a due date by day: overdue, the next
/// seven days one by one, then the rest. What is with others is included.
pub fn agenda(store: &Store) -> String {
    let width = term::list_width();
    let today = store.today;
    let mut list: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.is_active() && t.due.is_some())
        .collect();
    let without = store
        .tasks
        .iter()
        .filter(|t| matches!(t.status, Status::Today | Status::Open) && t.due.is_none())
        .count();
    if list.is_empty() {
        return tr!(
            "\n Keine Aufgabe hat einen Termin.\n {}\n",
            "\n No task has a due date.\n {}\n",
            term::dim(trs!(
                "Einen geben: focus ändern 4 freitag",
                "To give one: focus edit 4 friday"
            ))
        );
    }
    list.sort_by_key(|t| {
        (
            t.due,
            t.status != Status::Today,
            crate::ops::rank(store, t),
            t.nr,
        )
    });

    // 0 overdue, 1 to 7 today up to in six days, 8 later.
    let group = |t: &Task| -> i64 {
        let n = crate::date::diff(t.due.unwrap_or(today), today);
        if n < 0 {
            0
        } else if n <= 6 {
            n + 1
        } else {
            8
        }
    };
    let agenda_row = |t: &Task, g: i64| -> Row {
        let d = t.due.unwrap_or(today);
        let mut mid: Vec<String> = Vec::new();
        if t.status == Status::Waiting {
            let who = t
                .waiting_for
                .as_deref()
                .map(tags::person_label)
                .unwrap_or_default();
            mid.push(tr!("bei {who}", "with {who}"));
        }
        match g {
            0 => mid.push(date::due_label(d, today)),
            8 => mid.push(date::due_short(d, today)),
            _ => {}
        }
        if t.every.is_some() {
            mid.insert(0, "↻".into());
        }
        Row {
            nr: t.nr,
            mark: if t.status == Status::Today {
                "▶"
            } else {
                "·"
            },
            text: t.display(),
            marker: t.marker(),
            mid: (mid.join(" "), if g == 0 { Tone::Alarm } else { Tone::Dim }),
            right: topic_cell(store, t),
            faded: false,
        }
    };

    let mut blocks: Vec<Block> = Vec::new();
    for g in 0..=8 {
        let rows: Vec<Row> = list
            .iter()
            .filter(|t| group(t) == g)
            .map(|t| agenda_row(t, g))
            .collect();
        if rows.is_empty() {
            continue;
        }
        let day = today + crate::date::days(g.max(1) as u64 - 1);
        let (title, hint) = match g {
            0 => (tr!("ÜBERFÄLLIG", "OVERDUE"), String::new()),
            1 => (tr!("HEUTE", "TODAY"), date::exact(day)),
            2 => (tr!("MORGEN", "TOMORROW"), date::exact(day)),
            8 => (tr!("SPÄTER", "LATER"), String::new()),
            _ => (date::weekday(day).to_uppercase(), date::short(day)),
        };
        blocks.push(Block {
            title,
            hint,
            rows,
            note: None,
        });
    }

    let mut out = header(
        &tr!("Termine", "Due dates"),
        &tr!("{} mit Termin", "{} with a due date", list.len()),
        width,
    );
    out.push('\n');
    out.push_str(&layout(&blocks, width));
    let mut parts = Vec::new();
    if list.iter().any(|t| t.status == Status::Today) {
        parts.push(tr!("▶ steht auf heute", "▶ is on today"));
    }
    if without > 0 {
        parts.push(tr!(
            "{without} ohne Termin: focus alles",
            "{without} without a due date: focus all"
        ));
    }
    parts.push(tr!(
        "für heute auswählen: focus planen",
        "pick for today: focus plan"
    ));
    out.push_str(&hint_lines(&parts, width));
    out
}

/// `focus themen ordnen`: all topics with their number, their open tasks
/// and which ones are important right now. With `hints` also how to order them.
pub fn topic_order(store: &Store, hints: bool) -> String {
    let width = term::list_width();
    let all = store.numbered_topics();
    let limit = store::important_limit();
    let name_w = all
        .iter()
        .map(|n| term::text_width(&tags::topic_label(n)))
        .max()
        .unwrap_or(10)
        .clamp(10, 24);
    let mut out = String::from("\n");
    out.push_str(&header(
        &tr!("Themen ordnen", "Order topics"),
        &tr!(
            "{} von {} wichtig",
            "{} of {} important",
            store.important.len(),
            limit
        ),
        width,
    ));
    out.push('\n');
    for (i, name) in all.iter().enumerate() {
        let important = store.important.contains(name);
        let label = term::fit(&tags::topic_label(name), name_w);
        out.push_str(&format!(
            "   {:>2}  {}  {:>3} {}   {}\n",
            i + 1,
            if important { term::bold(&label) } else { label },
            store.open_in_topic(name),
            term::dim(trs!("offen", "open")),
            if important {
                term::green(trs!("wichtig", "important"))
            } else {
                String::new()
            }
        ));
    }
    if hints {
        let nr = |n: &String| all.iter().position(|a| a == n).map(|i| i + 1);
        let mut pick: Vec<usize> = store.important.iter().filter_map(nr).collect();
        if pick.is_empty() {
            pick = (1..=limit.min(all.len())).collect();
        }
        pick.sort_unstable();
        let pick = pick
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&format!(
            "\n {}\n",
            term::dim(&tr!(
                "Wichtige wählen: focus themen ordnen {pick}",
                "Pick the important ones: focus topics order {pick}"
            ))
        ));
        let below = all.iter().position(|n| !store.important.contains(n));
        let above = all.iter().position(|n| store.important.contains(n));
        if let (Some(b), Some(a)) = (below, above) {
            out.push_str(&format!(
                " {}\n",
                term::dim(&tr!(
                    "Eins tauschen:   focus themen ordnen {} statt {}",
                    "Swap one:        focus topics order {} instead {}",
                    b + 1,
                    a + 1
                ))
            ));
        }
    } else {
        out.push('\n');
    }
    if term::color() {
        out
    } else {
        out.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

/// Hints with “ · ” between them, wrapped so no line gets too wide.
fn hint_lines(parts: &[String], width: usize) -> String {
    let mut lines: Vec<String> = Vec::new();
    for p in parts {
        match lines.last_mut() {
            Some(l) if term::text_width(l) + 3 + term::text_width(p) < width.saturating_sub(1) => {
                l.push_str(" · ");
                l.push_str(p);
            }
            _ => lines.push(p.clone()),
        }
    }
    lines
        .iter()
        .map(|l| format!(" {}\n", term::dim(l)))
        .collect()
}

fn matrix_wide(
    store: &Store,
    q: &[Vec<&Task>; 4],
    width: usize,
    right: &dyn Fn(&Task, usize) -> String,
) -> String {
    let label_w = 11;
    let cw = ((width.saturating_sub(label_w + 4)) / 2).min(40);
    let line = |l: &str, m: &str, r: &str| -> String {
        format!(
            "{}{}{}{}{}{}\n",
            " ".repeat(label_w),
            term::dim(l),
            term::dim(&"─".repeat(cw)),
            term::dim(m),
            term::dim(&"─".repeat(cw)),
            term::dim(r),
        )
    };

    // One cell as lines of exactly `cw` columns.
    let cell = |quadrant: usize| -> Vec<String> {
        let tasks = &q[quadrant];
        let rights: Vec<String> = tasks.iter().map(|t| right(t, quadrant)).collect();
        let rw = rights
            .iter()
            .map(|r| term::text_width(r))
            .max()
            .unwrap_or(0)
            .min(11);
        let mut lines = Vec::new();
        for (t, r) in tasks.iter().zip(&rights) {
            let nr = format!("{:>2}", t.nr);
            let mark = if t.status == Status::Today {
                "▶"
            } else {
                " "
            };
            // " NN ▶ " in front (6), one space at the end, text and due date in between.
            let left_w = cw.saturating_sub(7 + if rw > 0 { rw + 1 } else { 0 });
            let text = fit_marked(&t.display(), t.marker(), left_w);
            let r = term::pad_left(r, rw);
            let tone_r = match t.due {
                Some(d) if crate::date::diff(d, store.today) < 0 => Tone::Alarm,
                Some(d) if crate::date::diff(d, store.today) <= 2 => Tone::Warn,
                _ => Tone::Dim,
            };
            let mut s = format!(" {} {} {text}", term::dim(&nr), mark_style(mark));
            if rw > 0 {
                s.push(' ');
                s.push_str(&tone(&r, tone_r));
            }
            s.push(' ');
            lines.push(s);
        }
        if lines.is_empty() {
            lines.push(format!(" {} ", term::dim(&term::fit("–", cw - 2))));
        }
        lines
    };

    let labels = if i18n::en() {
        ["DO", "PLAN", "QUICK OR DELEGATE", "DROP?"]
    } else {
        ["TUN", "PLANEN", "SCHNELL ODER ABGEBEN", "STREICHEN?"]
    };
    let mut out = String::new();
    out.push_str(&format!(
        "{} {} {}\n",
        " ".repeat(label_w),
        term::bold(&term::center(trs!("DRINGEND", "URGENT"), cw)),
        term::bold(&term::center(trs!("NICHT DRINGEND", "NOT URGENT"), cw)),
    ));
    out.push_str(&line("┌", "┬", "┐"));
    let rows_of = [
        ((0, 1), trs!("WICHTIG", "IMPORTANT")),
        ((2, 3), trs!("UNWICHTIG", "MINOR")),
    ];
    for (pair, label) in rows_of {
        let a = cell(pair.0);
        let b = cell(pair.1);
        let n = a.len().max(b.len());
        let blank = " ".repeat(cw);
        for i in 0..n {
            let l = if i == 0 {
                term::bold(&format!("{label:>10} "))
            } else {
                " ".repeat(label_w)
            };
            out.push_str(&format!(
                "{l}{}{}{}{}{}\n",
                term::dim("│"),
                a.get(i).unwrap_or(&blank),
                term::dim("│"),
                b.get(i).unwrap_or(&blank),
                term::dim("│"),
            ));
        }
        out.push_str(&format!(
            "{}{}{}{}{}{}\n",
            " ".repeat(label_w),
            term::dim("│"),
            term::dim(&term::pad_left(
                &format!("{} · {} ", labels[pair.0], q[pair.0].len()),
                cw
            )),
            term::dim("│"),
            term::dim(&term::pad_left(
                &format!("{} · {} ", labels[pair.1], q[pair.1].len()),
                cw
            )),
            term::dim("│"),
        ));
        if pair.0 == 0 {
            out.push_str(&line("├", "┼", "┤"));
        }
    }
    out.push_str(&line("└", "┴", "┘"));
    if term::color() {
        out
    } else {
        out.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

/// `focus themen`
pub fn topics(store: &Store) -> String {
    let inbox = store
        .tasks
        .iter()
        .filter(|t| t.is_active() && t.topic_tag().is_none())
        .count();
    if store.all_topics().next().is_none() {
        let mut s = tr!(
            "\n Noch keine Themen. Ein Thema entsteht, sobald du es in eine Aufgabe schreibst:\n\n   ",
            "\n No topics yet. A topic appears as soon as you write it into a task:\n\n   ",
        );
        s.push_str(&term::bold(trs!(
            "focus + Laufschuhe kaufen #gesundheit",
            "focus + buy running shoes #health"
        )));
        s.push('\n');
        if inbox > 0 {
            s.push_str(&format!(
                "\n {}\n",
                term::dim(&tr!(
                    "{inbox} Aufgaben sind noch ohne Thema.",
                    "{inbox} tasks have no topic yet."
                ))
            ));
        }
        return s;
    }

    let today = store.today;
    let name_w = store
        .all_topics()
        .map(|n| term::text_width(&tags::topic_label(n)))
        .chain([term::text_width(&tags::no_topic_tag())])
        .max()
        .unwrap_or(10)
        .clamp(10, 24);

    struct Stats {
        open: usize,
        days: [bool; 7],
        last_done: Option<Date>,
        oldest: Option<Date>,
    }
    let stats = |name: &str| -> Stats {
        let k = tags::key(name);
        let mut s = Stats {
            open: 0,
            days: [false; 7],
            last_done: None,
            oldest: None,
        };
        for t in &store.tasks {
            if t.topic_tag().map(|g| tags::key(&g)) != Some(k.clone()) {
                continue;
            }
            if t.is_active() {
                s.open += 1;
                s.oldest = Some(s.oldest.map_or(t.since, |o| o.min(t.since)));
            }
            if t.status == Status::Done
                && let Some(d) = t.done_on
            {
                s.last_done = Some(s.last_done.map_or(d, |l| l.max(d)));
                let ago = crate::date::diff(today, d);
                if (0..7).contains(&ago) {
                    s.days[6 - ago as usize] = true;
                }
            }
        }
        s
    };
    let dots = |days: &[bool; 7]| -> String {
        days.iter()
            .map(|&d| {
                if d {
                    term::green("●")
                } else {
                    term::dim("○")
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };

    let mut out = String::from("\n");
    out.push_str(&format!(
        " {}  {}    {}\n",
        term::bold(&term::pad_right(
            trs!("DEINE THEMEN", "YOUR TOPICS"),
            name_w + 3
        )),
        term::dim(trs!("offen", " open")),
        term::dim(trs!("letzte 7 Tage", "last 7 days")),
    ));
    let mut important: Vec<&String> = store.important.iter().collect();
    important.sort_by_key(|n| tags::key(n));
    for name in important {
        let s = stats(name);
        let warn = match s.last_done {
            Some(d) if crate::date::diff(today, d) >= 7 => {
                tr!(
                    "seit {} Tagen nichts erledigt",
                    "nothing done for {} days",
                    crate::date::diff(today, d)
                )
            }
            None if s.open > 0 && s.oldest.is_some_and(|o| crate::date::diff(today, o) >= 7) => {
                tr!("noch nichts erledigt", "nothing done yet")
            }
            _ => String::new(),
        };
        out.push_str(&format!(
            "    {}  {:>5}    {}   {}\n",
            term::bold(&term::fit(&tags::topic_label(name), name_w)),
            s.open,
            dots(&s.days),
            term::yellow(&warn),
        ));
    }
    let free = store::important_limit().saturating_sub(store.important.len());
    if free > 0 {
        out.push_str(&format!(
            "    {}\n",
            term::dim(&match (i18n::en(), free) {
                (false, 1) => "Über der Linie ist noch Platz für ein Thema.".to_string(),
                (false, n) => format!("Über der Linie ist noch Platz für {n} Themen."),
                (true, 1) => "There's room for one more topic above the line.".to_string(),
                (true, n) => format!("There's room for {n} more topics above the line."),
            })
        ));
    }
    let rule_w = (name_w + 33).min(term::width().saturating_sub(2));
    out.push_str(&format!(
        " {}\n",
        term::dim(&format!(
            "─── {} {}",
            trs!("wichtig", "important"),
            "─".repeat(rule_w.saturating_sub(if i18n::en() { 14 } else { 12 }))
        ))
    ));
    for name in &store.other {
        let s = stats(name);
        out.push_str(&format!(
            "    {}  {:>5}    {}\n",
            term::fit(&tags::topic_label(name), name_w),
            s.open,
            dots(&s.days)
        ));
    }
    if inbox > 0 {
        out.push_str(&format!(
            "    {}  {:>5}    {}\n",
            term::dim(&term::fit(&tags::no_topic_tag(), name_w)),
            inbox,
            term::dim(trs!("ohne Thema", "no topic"))
        ));
    }
    out.push_str(&format!(
        "\n {}\n",
        term::dim(&tr!(
            "Welche {} wichtig sind, wählst du mit: focus themen ordnen",
            "Pick which {} are important with: focus topics order",
            store::important_limit()
        ))
    ));
    if term::color() {
        out
    } else {
        out.lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

struct PersonCount {
    name: String,
    with: usize,
    waiting: usize,
}

fn person_counts(store: &Store) -> Vec<PersonCount> {
    let mut map: HashMap<String, PersonCount> = HashMap::new();
    let mut entry = |raw: &str| -> String {
        let k = tags::key(raw);
        map.entry(k.clone()).or_insert_with(|| PersonCount {
            name: tags::person_label(raw),
            with: 0,
            waiting: 0,
        });
        k
    };
    let mut withs = Vec::new();
    let mut waits = Vec::new();
    for t in store.tasks.iter().filter(|t| t.is_active()) {
        if t.status == Status::Waiting {
            if let Some(p) = &t.waiting_for {
                waits.push(entry(p));
            }
        } else {
            for p in t.persons() {
                withs.push(entry(&p));
            }
        }
    }
    for k in withs {
        map.get_mut(&k).unwrap().with += 1;
    }
    for k in waits {
        map.get_mut(&k).unwrap().waiting += 1;
    }
    let mut v: Vec<PersonCount> = map.into_values().collect();
    v.sort_by(|a, b| {
        (b.with + b.waiting)
            .cmp(&(a.with + a.waiting))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    v
}

/// `focus personen`
pub fn persons(store: &Store) -> String {
    let list = person_counts(store);
    if list.is_empty() {
        return tr!(
            "\n Bei niemandem ist gerade etwas offen.\n {}\n",
            "\n Nothing is open with anyone right now.\n {}\n",
            term::dim(trs!(
                "Schreib @name in eine Aufgabe, etwa: focus + Urlaub abstimmen @anna",
                "Write @name into a task, like: focus + plan vacation @anna"
            ))
        );
    }
    let name_w = list
        .iter()
        .map(|p| term::text_width(&p.name))
        .max()
        .unwrap_or(8)
        .clamp(12, 24);
    let num = |n: usize| {
        if n == 0 {
            "–".to_string()
        } else {
            n.to_string()
        }
    };
    let mut out = String::from("\n");
    out.push_str(&format!(
        " {}  {}    {}\n",
        term::bold(&term::pad_right(trs!("PERSONEN", "PEOPLE"), name_w)),
        term::dim(trs!("mit dir", "with you")),
        term::dim(trs!("warte auf", "waiting  ")),
    ));
    for p in &list {
        out.push_str(&format!(
            " {}  {}    {}\n",
            term::fit(&p.name, name_w),
            term::pad_left(&num(p.with), 7),
            term::pad_left(&num(p.waiting), 9),
        ));
    }
    out.push_str(&format!(
        "\n {}\n",
        term::dim(trs!(
            "Alles zu einer Person: focus @name",
            "Everything with one person: focus @name"
        ))
    ));
    out
}

/// `focus @anna`
pub fn person(store: &Store, raw: &str) -> String {
    let k = tags::key(tags::clean(raw));
    let name = store
        .tasks
        .iter()
        .filter(|t| t.is_active())
        .flat_map(|t| t.persons().into_iter().chain(t.waiting_for.clone()))
        .find(|p| tags::key(p) == k)
        .map(|p| tags::person_label(&p))
        .unwrap_or_else(|| tags::person_label(raw));
    let with: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| matches!(t.status, Status::Today | Status::Open) && t.mentions(&k))
        .collect();
    let waiting: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| {
            t.status == Status::Waiting
                && t.waiting_for.as_deref().map(tags::key) == Some(k.clone())
        })
        .collect();
    if with.is_empty() && waiting.is_empty() {
        return tr!(
            "\n Bei {name} ist gerade nichts offen.\n {}\n",
            "\n Nothing is open with {name} right now.\n {}\n",
            term::dim(trs!(
                "Alle Personen: focus personen",
                "All people: focus people"
            ))
        );
    }
    let blocks = vec![
        Block {
            title: name.clone(),
            hint: String::new(),
            rows: with
                .iter()
                .map(|t| {
                    row(
                        store,
                        t,
                        if t.status == Status::Today {
                            "▶"
                        } else {
                            "·"
                        },
                    )
                })
                .collect(),
            note: None,
        },
        Block {
            title: tr!("WARTE AUF {name}", "WAITING FOR {name}"),
            hint: String::new(),
            rows: waiting
                .iter()
                .map(|t| {
                    let mut r = row(store, t, "·");
                    r.right = (date::age_label(t.since, store.today), Tone::Dim);
                    r
                })
                .collect(),
            note: None,
        },
    ];
    let mut out = String::from("\n");
    out.push_str(&layout(&blocks, term::list_width()));
    out
}

/// `focus #arbeit` – everything in a topic.
pub fn topic(store: &Store, raw: &str) -> String {
    let k = tags::key(tags::clean(raw));
    if k.is_empty() {
        return topics(store);
    }
    let none = tags::is_no_topic_key(&k);
    let in_topic = |t: &Task| match t.topic_tag() {
        Some(g) => !none && tags::key(&g) == k,
        None => none,
    };
    let name = if none {
        tr!("ohne Thema", "no topic")
    } else {
        store
            .all_topics()
            .find(|n| tags::key(n) == k)
            .cloned()
            .unwrap_or_else(|| tags::display(raw))
    };
    let important = store.important.iter().any(|n| tags::key(n) == k);

    let mut open: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| matches!(t.status, Status::Today | Status::Open) && in_topic(t))
        .collect();
    open.sort_by_key(|t| (t.status != Status::Today, t.due.is_none(), t.due, t.since));
    let mut waiting: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Waiting && in_topic(t))
        .collect();
    waiting.sort_by_key(|t| t.since);
    let done: Vec<String> = store
        .tasks
        .iter()
        .filter(|t| {
            t.status == Status::Done
                && in_topic(t)
                && t.done_on
                    .is_some_and(|d| crate::date::diff(store.today, d) < 7)
        })
        .map(Task::display)
        .collect();

    if none && open.is_empty() && waiting.is_empty() {
        return tr!(
            "\n Alle offenen Aufgaben haben ein Thema.\n {}\n",
            "\n Every open task has a topic.\n {}\n",
            term::dim(trs!(
                "Deine Themen: focus themen",
                "Your topics: focus topics"
            ))
        );
    }
    let target = notes::Target::Topic(name.clone(), None);
    let topic_notes = if none {
        String::new()
    } else {
        notes::lines(store, &target)
    };
    if open.is_empty() && waiting.is_empty() && done.is_empty() {
        let mut out = tr!(
            "\n Im Thema „{name}“ ist gerade nichts offen.\n",
            "\n Nothing is open in the topic “{name}” right now.\n"
        );
        if !topic_notes.is_empty() {
            out.push_str(&format!("\n{topic_notes}"));
        }
        out.push_str(&format!(
            " {}\n",
            term::dim(trs!(
                "Deine Themen: focus themen",
                "Your topics: focus topics"
            ))
        ));
        return out;
    }
    let width = term::list_width();
    let blocks = vec![
        Block {
            title: if none {
                tags::no_topic_tag()
            } else {
                tags::topic_label(&name)
            },
            hint: if none {
                tr!("zählt als nicht wichtig", "counts as not important")
            } else if important {
                tr!("wichtig", "important")
            } else {
                tr!(
                    "unter der Linie, nicht wichtig",
                    "below the line, not important"
                )
            },
            rows: open
                .iter()
                .map(|t| {
                    let mut r = row(
                        store,
                        t,
                        if t.status == Status::Today {
                            "▶"
                        } else {
                            "·"
                        },
                    );
                    r.right = (String::new(), Tone::Plain);
                    r
                })
                .collect(),
            note: open
                .is_empty()
                .then(|| tr!("Nichts offen bei dir.", "Nothing open on your side.")),
        },
        Block {
            title: tr!("LIEGT BEI ANDEREN", "WITH OTHERS"),
            hint: String::new(),
            rows: waiting.iter().map(|t| waiting_row(store, t)).collect(),
            note: None,
        },
    ];
    let mut out = String::from("\n");
    out.push_str(&layout(&blocks, width));
    if !topic_notes.is_empty() {
        out.push_str(&format!(
            " {}\n{topic_notes}\n",
            term::bold(trs!("NOTIZEN", "NOTES"))
        ));
    }
    if !done.is_empty() {
        let line = tr!(
            "In den letzten 7 Tagen erledigt: {}",
            "Done in the last 7 days: {}",
            done.join(", ")
        );
        out.push_str(&format!(
            " {}\n",
            term::dim(&term::truncate(&line, width - 2))
        ));
    }
    if open.iter().any(|t| t.status == Status::Today) {
        out.push_str(&format!(
            " {}\n",
            term::dim(trs!("▶ steht auf heute", "▶ is on today"))
        ));
    }
    if none && let Some(t) = open.first().or(waiting.first()) {
        out.push_str(&format!(
            " {}\n",
            term::dim(&tr!(
                "Thema geben: focus ändern {} #thema",
                "Give it a topic: focus edit {} #topic",
                t.nr
            ))
        ));
    }
    out
}

/// "with @anna", with the due date in front: "due tomorrow · with @anna".
/// Due soon or overdue takes the color of the due date.
fn waiting_cell(store: &Store, t: &Task, who: &str) -> (String, Tone) {
    let with = tr!("bei {who}", "with {who}");
    match due_cell(store, t) {
        (due, _) if due.is_empty() => (with, Tone::Plain),
        (due, Tone::Dim) => (format!("{due} · {with}"), Tone::Plain),
        (due, tone) => (format!("{due} · {with}"), tone),
    }
}

fn waiting_row(store: &Store, t: &Task) -> Row {
    let who = t
        .waiting_for
        .as_deref()
        .map(tags::person_label)
        .unwrap_or_default();
    let tone_age = if store.is_stale(t) {
        Tone::Warn
    } else {
        Tone::Dim
    };
    Row {
        nr: t.nr,
        mark: "·",
        text: t.display(),
        marker: t.marker(),
        mid: waiting_cell(store, t, &who),
        right: (date::age_label(t.since, store.today), tone_age),
        faded: false,
    }
}

/// `focus warten` – everything that is with others, oldest first.
pub fn waiting(store: &Store) -> String {
    let mut list: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Waiting)
        .collect();
    if list.is_empty() {
        return tr!(
            "\n Du wartest gerade auf niemanden.\n {}\n",
            "\n You're not waiting on anyone right now.\n {}\n",
            term::dim(trs!(
                "Abgeben geht so: focus abgeben 4 @tom",
                "To delegate: focus delegate 4 @tom"
            ))
        );
    }
    list.sort_by_key(|t| t.since);
    let stale = list.iter().any(|t| store.is_stale(t));
    let blocks = vec![Block {
        title: tr!("WARTE AUF", "WAITING FOR"),
        hint: if stale {
            tr!("→ nachhaken: focus aufräumen", "→ follow up: focus review")
        } else {
            String::new()
        },
        rows: list.iter().map(|t| waiting_row(store, t)).collect(),
        note: None,
    }];
    let mut out = String::from("\n");
    out.push_str(&layout(&blocks, term::list_width()));
    out.push_str(&format!(
        " {}\n",
        term::dim(trs!(
            "Zurück zu dir: focus heute <Nr> · kam erledigt zurück: focus fertig <Nr>",
            "Back to you: focus today <no> · came back done: focus done <no>"
        ))
    ));
    out
}

/// For search: lowercase, umlauts spelled out, so “pruefen” also finds “prüfen”.
fn fold(s: &str) -> String {
    s.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

/// `focus suche wort …` – tasks containing all words: in the text, the
/// topic, the person, the notes. Plus notes on topics (the topic name counts
/// as part of the note, so `focus suche arbeit vpn` finds the VPN note of
/// #arbeit) and what matches in the archive.
pub fn search(store: &Store, words: &[String]) -> String {
    let wanted: Vec<String> = words
        .iter()
        .map(|w| fold(w))
        .filter(|w| !w.is_empty())
        .collect();
    let query = words.join(" ");
    let hits = |t: &Task| {
        let mut hay = vec![t.text.clone(), store.topic_name(t).unwrap_or_default()];
        hay.extend(t.waiting_for.clone());
        hay.extend(t.notes.iter().cloned());
        let hay = fold(&hay.join("\n"));
        wanted.iter().all(|w| hay.contains(w.as_str()))
    };
    let today = store.today;
    let mut open: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.is_active() && hits(t))
        .collect();
    open.sort_by_key(|t| (t.status as u8, t.due.is_none(), t.due, t.nr));
    let gone: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.is_restorable(today) && hits(t))
        .collect();
    let notes = topic_note_hits(store, &wanted);
    if open.is_empty() && gone.is_empty() && notes.is_empty() {
        return tr!(
            "\n Zu „{query}“ finde ich nichts.\n {}\n",
            "\n I can't find anything for “{query}”.\n {}\n",
            term::dim(trs!(
                "Gesucht wird in Text, Thema, Personen und Notizen (auch an Themen), auch im Archiv.",
                "Searching text, topic, people and notes (on topics too), including the archive."
            ))
        );
    }
    let blocks = vec![
        Block {
            title: tr!("GEFUNDEN: {}", "FOUND: {}", query.to_uppercase()),
            hint: String::new(),
            rows: open
                .iter()
                .map(|t| match t.status {
                    Status::Today => row(store, t, "▶"),
                    Status::Waiting => {
                        let mut r = waiting_row(store, t);
                        r.right = topic_cell(store, t);
                        r
                    }
                    _ => row(store, t, "·"),
                })
                .collect(),
            note: (open.is_empty() && notes.is_empty())
                .then(|| tr!("Offen ist nichts davon.", "None of it is open.")),
        },
        Block {
            title: tr!("IM ARCHIV", "IN THE ARCHIVE"),
            hint: tr!(
                "zurückholen: focus zurück <Nr>",
                "bring back: focus restore <no>"
            ),
            rows: gone
                .iter()
                .map(|t| {
                    let done = t.status == Status::Done;
                    let mut r = row(store, t, if done { "✓" } else { "×" });
                    r.mid = (
                        if done {
                            tr!("erledigt", "done")
                        } else {
                            tr!("gestrichen", "dropped")
                        },
                        Tone::Dim,
                    );
                    r.faded = true;
                    r
                })
                .collect(),
            note: None,
        },
    ];
    let width = term::list_width();
    let mut out = String::from("\n");
    out.push_str(&topic_note_block(&notes, width));
    let tasks = layout(&blocks, width);
    if !notes.is_empty() && !tasks.trim().is_empty() {
        out.push('\n');
    }
    out.push_str(&tasks);
    out
}

/// Notes on topics that contain all `wanted` words, with their name for
/// `focus notiz` and `focus öffnen` (`#arbeit.2`). Topics in alphabetical order.
fn topic_note_hits(store: &Store, wanted: &[String]) -> Vec<(String, String)> {
    let mut hits = Vec::new();
    for name in store.numbered_topics() {
        for (k, note) in store.notes_of_topic(&name).iter().enumerate() {
            let hay = fold(&format!("{name}\n{note}"));
            if wanted.iter().all(|w| hay.contains(w.as_str())) {
                hits.push((
                    format!("{}.{}", tags::topic_label(&name), k + 1),
                    note.clone(),
                ));
            }
        }
    }
    hits
}

fn topic_note_block(notes: &[(String, String)], width: usize) -> String {
    if notes.is_empty() {
        return String::new();
    }
    let id_w = notes
        .iter()
        .map(|(id, _)| term::text_width(id))
        .max()
        .unwrap_or(0);
    let mut out = format!(" {}", term::bold(trs!("NOTIZEN AN THEMEN", "TOPIC NOTES")));
    if let Some((id, _)) = notes
        .iter()
        .find(|(_, n)| !crate::store::links(n).is_empty())
    {
        out.push_str(&format!(
            "   {}",
            term::dim(&tr!("öffnen: focus öffnen {id}", "open: focus open {id}"))
        ));
    }
    out.push('\n');
    let text_w = width.saturating_sub(id_w + 6).max(10);
    for (id, note) in notes {
        out.push_str(&format!(
            "   {}  {}\n",
            term::dim(&term::fit(id, id_w)),
            term::truncate(note, text_w)
        ));
    }
    out
}

/// `focus liste`: every list with its date and how many of its tasks are done.
pub fn lists(store: &Store) -> String {
    if store.lists.is_empty() {
        return format!(
            "\n {}\n {}\n",
            trs!("Noch keine Listen.", "No lists yet."),
            term::dim(trs!(
                "Anlegen: focus liste jourfixe bis freitag",
                "To make one: focus list standup until friday"
            ))
        );
    }
    let name_w = store
        .lists
        .iter()
        .map(|l| term::text_width(&l.name))
        .max()
        .unwrap_or(0);
    let mut out = format!("\n {}\n", term::bold(trs!("LISTEN", "LISTS")));
    for l in &store.lists {
        let tasks = list_tasks(store, &l.nrs);
        let done = tasks.iter().filter(|t| t.status == Status::Done).count();
        out.push_str(&format!(
            "   {}  {}  {}\n",
            term::pad_right(&l.name, name_w),
            tr!("bis {}", "until {}", list::until_label(l.until)),
            term::dim(&tr!(
                "{} Aufgaben · {done} erledigt",
                "{} tasks · {done} done",
                tasks.len()
            ))
        ));
    }
    out.push_str(&format!(
        "\n {}\n",
        term::dim(trs!(
            "Ansehen: focus liste <Name> · neu: focus liste <Name> bis <Termin>",
            "To see one: focus list <name> · new: focus list <name> until <date>"
        ))
    ));
    out
}

/// The tasks behind a list's numbers, in list order. Done and dropped ones
/// count as long as they are in the archive.
fn list_tasks<'a>(store: &'a Store, nrs: &[u32]) -> Vec<&'a Task> {
    nrs.iter()
        .filter_map(|&nr| {
            store
                .tasks
                .iter()
                .find(|t| t.nr == nr && (t.is_active() || t.is_restorable(store.today)))
        })
        .collect()
}

/// `focus liste jourfixe`: the list's tasks by state, in the order they were added.
pub fn list(store: &Store, i: usize) -> String {
    let l = &store.lists[i];
    let width = term::list_width();
    let tasks = list_tasks(store, &l.nrs);
    let with = |states: &[Status]| -> Vec<&Task> {
        tasks
            .iter()
            .filter(|t| states.contains(&t.status))
            .copied()
            .collect()
    };
    // A due date no longer matters once a task is done or dropped.
    let faded = |t: &Task, mark: &'static str| {
        let mut r = row(store, t, mark);
        r.mid = (String::new(), Tone::Plain);
        r.faded = true;
        r
    };
    let blocks = vec![
        Block {
            title: tr!("OFFEN", "OPEN"),
            hint: String::new(),
            rows: with(&[Status::Today, Status::Open])
                .into_iter()
                .map(|t| {
                    row(
                        store,
                        t,
                        if t.status == Status::Today {
                            "▶"
                        } else {
                            "·"
                        },
                    )
                })
                .collect(),
            note: tasks
                .is_empty()
                .then(|| tr!("Noch nichts auf der Liste.", "Nothing on the list yet.")),
        },
        Block {
            title: tr!("WARTE AUF", "WAITING FOR"),
            hint: String::new(),
            rows: with(&[Status::Waiting])
                .into_iter()
                .map(|t| waiting_row(store, t))
                .collect(),
            note: None,
        },
        Block {
            title: tr!("ERLEDIGT", "DONE"),
            hint: String::new(),
            rows: with(&[Status::Done])
                .into_iter()
                .map(|t| faded(t, "✓"))
                .collect(),
            note: None,
        },
        Block {
            title: tr!("GESTRICHEN", "DROPPED"),
            hint: String::new(),
            rows: with(&[Status::Archived])
                .into_iter()
                .map(|t| faded(t, "×"))
                .collect(),
            note: None,
        },
    ];
    let mut out = String::from("\n");
    out.push_str(&header(
        &tr!("Liste {}", "List {}", l.name),
        &tr!("bis {}", "until {}", list::until_label(l.until)),
        width,
    ));
    out.push('\n');
    out.push_str(&layout(&blocks, width));
    out.push_str(&format!(
        " {}\n",
        term::dim(&tr!(
            "Aufnehmen: focus liste {} <Nr> · herausnehmen: focus liste {} ohne <Nr>",
            "Add: focus list {} <no> · take off: focus list {} without <no>",
            l.name,
            l.name
        ))
    ));
    out
}

/// Every open or waiting task that isn't on the list yet, oldest first, to pick from.
pub fn list_candidates(store: &Store, i: usize) -> String {
    let l = &store.lists[i];
    let mut open: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.is_active() && !l.nrs.contains(&t.nr))
        .collect();
    if open.is_empty() {
        return String::new();
    }
    open.sort_by_key(|t| (t.since, t.nr));
    let blocks = vec![Block {
        title: tr!("ZUM AUFNEHMEN", "TO ADD"),
        hint: tr!("von alt nach neu", "oldest first"),
        rows: open
            .iter()
            .map(|t| match t.status {
                Status::Waiting => waiting_row(store, t),
                Status::Today => row(store, t, "▶"),
                _ => row(store, t, "·"),
            })
            .collect(),
        note: None,
    }];
    let mut out = String::from("\n");
    out.push_str(&layout(&blocks, term::list_width()));
    // The example uses real numbers from above, so it can be copied as it is.
    let example: Vec<String> = open.iter().take(3).map(|t| t.nr.to_string()).collect();
    out.push_str(&format!(
        " {}\n",
        term::dim(&tr!(
            "Aufnehmen: focus liste {} {}",
            "Add: focus list {} {}",
            l.name,
            example.join(" ")
        ))
    ));
    out
}

/// `focus archiv` – done and dropped tasks of the last 14 days.
pub fn archive(store: &Store) -> String {
    let today = store.today;
    let mut list: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.is_restorable(today))
        .collect();
    if list.is_empty() {
        return tr!(
            "\n Im Archiv ist nichts. {}\n",
            "\n The archive is empty. {}\n",
            term::dim(&tr!(
                "Erledigtes und Gestrichenes bleibt hier {KEEP_DAYS} Tage.",
                "Done and dropped tasks stay here for {KEEP_DAYS} days."
            ))
        );
    }
    list.sort_by_key(|t| std::cmp::Reverse(t.done_on.or(t.archived_on)));
    let when = |d: Option<Date>| match d.map(|d| crate::date::diff(today, d)) {
        Some(0) => tr!("heute", "today"),
        Some(1) => tr!("gestern", "yesterday"),
        Some(n) => tr!("vor {n} Tagen", "{n} days ago"),
        None => String::new(),
    };
    let rows = |status: Status| -> Vec<Row> {
        list.iter()
            .filter(|t| t.status == status)
            .map(|t| Row {
                nr: t.nr,
                mark: if status == Status::Done { "✓" } else { "×" },
                text: t.display(),
                marker: t.marker(),
                mid: (when(t.done_on.or(t.archived_on)), Tone::Dim),
                right: topic_cell(store, t),
                faded: false,
            })
            .collect()
    };
    let blocks = vec![
        Block {
            title: tr!("ERLEDIGT", "DONE"),
            hint: String::new(),
            rows: rows(Status::Done),
            note: None,
        },
        Block {
            title: tr!("GESTRICHEN", "DROPPED"),
            hint: String::new(),
            rows: rows(Status::Archived),
            note: None,
        },
    ];
    let mut out = String::from("\n");
    out.push_str(&layout(&blocks, term::list_width()));
    out.push_str(&format!(
        " {}\n",
        term::dim(&tr!(
            "Zurückholen: focus zurück <Nr> · nach {KEEP_DAYS} Tagen löscht Focus endgültig",
            "Bring back: focus restore <no> · after {KEEP_DAYS} days Focus deletes for good"
        ))
    ));
    out
}

/// `focus hilfe`
pub fn help(path: &Path, away: Option<&str>) -> String {
    let de: &[(&str, &str)] = &[
        ("focus", "zeigt, was heute dran ist"),
        (
            "focus + Text #thema @person termin",
            "schreibt eine Aufgabe auf",
        ),
        (
            "focus +",
            "fragt nach dem Text (gut bei Zeichen wie ' oder ?)",
        ),
        ("focus heute 4", "legt Aufgabe 4 auf heute"),
        ("focus später 4", "nimmt Aufgabe 4 wieder von heute"),
        ("focus fertig 4", "hakt Aufgabe 4 ab"),
        (
            "focus ändern 4 morgen",
            "ändert Text, #thema, @person oder Termin",
        ),
        ("focus 4", "zeigt Aufgabe 4 mit ihren Notizen"),
        (
            "focus notiz 4 text",
            "Notiz oder Link dazu, auch zu #thema (4.2 ändert eine)",
        ),
        ("focus notiz 4.2 löschen", "löscht die zweite Notiz"),
        ("focus öffnen 4", "öffnet den Link aus den Notizen"),
        ("focus jetzt", "zeigt nur eine Aufgabe, mit Uhr"),
        ("focus alles", "zeigt alle Aufgaben in vier Feldern"),
        ("focus termine", "zeigt alles mit Termin, nach Tagen"),
        (
            "focus planen",
            "zeigt, was heute dran sein sollte, nach Fälligkeit",
        ),
        (
            "focus themen",
            "zeigt deine Themen und wie es dort vorangeht",
        ),
        (
            "focus themen ordnen",
            "wählt wichtige Themen oder tauscht: 4 statt 1",
        ),
        (
            "focus themen umbenennen a b",
            "benennt Thema a in b um (überall)",
        ),
        ("focus @anna", "zeigt alles, was du mit Anna hast"),
        ("focus personen", "zeigt alle Personen mit offenen Aufgaben"),
        ("focus #arbeit", "zeigt alles im Thema Arbeit"),
        ("focus #ohne", "zeigt die Aufgaben ohne Thema"),
        ("focus warten", "zeigt alles, was bei anderen liegt"),
        (
            "focus suche wort",
            "findet Aufgaben und Notizen an Themen, auch im Archiv",
        ),
        (
            "focus abgeben 4 @tom",
            "gibt Aufgabe 4 an Tom und merkt sie als „warte auf“",
        ),
        (
            "focus streichen 4",
            "streicht Aufgabe 4 (14 Tage im Archiv)",
        ),
        (
            "focus archiv",
            "zeigt Erledigtes und Gestrichenes, 14 Tage lang",
        ),
        (
            "focus archiv löschen 4",
            "löscht Aufgabe 4 endgültig (alle: archiv löschen alle)",
        ),
        ("focus zurück 4", "holt Aufgabe 4 aus dem Archiv zurück"),
        (
            "focus aufräumen",
            "geht liegengebliebene Aufgaben mit dir durch",
        ),
        (
            "focus liste name bis freitag",
            "sammelt Aufgaben für einen Termin: liste name 3 7, ohne 7",
        ),
        ("focus datei", "öffnet deine Aufgabendatei im Texteditor"),
        (
            "focus datei verschieben ort",
            "legt deine Aufgabendatei an einen anderen Ort",
        ),
        (
            "focus unterwegs ordner|link",
            "Seite und Datei für Neues fürs Handy, auch als Link (aus: abschalten)",
        ),
        (
            "focus einrichten",
            "Sprache, Orte, Kurzbefehl f und Tab-Taste",
        ),
        (
            "focus web",
            "öffnet Focus im Browser-Tab, im Look des Terminals",
        ),
        (
            "focus deinstallieren",
            "entfernt Focus wieder (deine Aufgaben nur auf Wunsch)",
        ),
        (
            "focus anleitung stichwort",
            "die ganze Anleitung, oder nur der passende Abschnitt",
        ),
    ];
    let en: &[(&str, &str)] = &[
        ("focus", "shows what's on for today"),
        ("focus + text #topic @person date", "writes down a task"),
        (
            "focus +",
            "asks for the text (good for characters like ' or ?)",
        ),
        ("focus today 4", "puts task 4 on today"),
        ("focus later 4", "takes task 4 off today again"),
        ("focus done 4", "checks off task 4"),
        (
            "focus edit 4 tomorrow",
            "changes text, #topic, @person or date",
        ),
        ("focus 4", "shows task 4 with its notes"),
        (
            "focus note 4 text",
            "a note or link for it, also for #topic (4.2 changes one)",
        ),
        ("focus note 4.2 delete", "deletes the second note"),
        ("focus open 4", "opens the link from the notes"),
        ("focus now", "shows just one task, with a clock"),
        ("focus all", "shows all tasks in four quadrants"),
        ("focus agenda", "shows everything with a due date, by day"),
        ("focus plan", "shows what should be on today, by due date"),
        ("focus topics", "shows your topics and how they're going"),
        (
            "focus topics order",
            "picks important topics or swaps: 3 instead 4",
        ),
        (
            "focus topics rename a b",
            "renames topic a to b (everywhere)",
        ),
        ("focus @anna", "shows everything you have with Anna"),
        ("focus people", "shows everyone with open tasks"),
        ("focus #work", "shows everything in the topic Work"),
        ("focus #none", "shows the tasks without a topic"),
        ("focus waiting", "shows everything that's with others"),
        (
            "focus search word",
            "finds tasks and topic notes, also in the archive",
        ),
        (
            "focus delegate 4 @tom",
            "hands task 4 to Tom and marks it “waiting for”",
        ),
        ("focus drop 4", "drops task 4 (14 days in the archive)"),
        ("focus archive", "shows done and dropped tasks, for 14 days"),
        (
            "focus archive delete 4",
            "deletes task 4 for good (all: archive delete all)",
        ),
        ("focus restore 4", "brings task 4 back from the archive"),
        (
            "focus review",
            "goes through tasks that got stuck, with you",
        ),
        (
            "focus list name until friday",
            "gathers tasks for a meeting: list name 3 7, without 7",
        ),
        ("focus file", "opens your task file in a text editor"),
        (
            "focus file move place",
            "moves your task file somewhere else",
        ),
        (
            "focus mobile folder|link",
            "page and file for new things for your phone, also via a link (off: turn off)",
        ),
        (
            "focus setup",
            "language, places, shortcut f and the Tab key",
        ),
        (
            "focus web",
            "opens Focus in a browser tab, looking like the terminal",
        ),
        (
            "focus uninstall",
            "removes Focus again (your tasks only if you want)",
        ),
        (
            "focus manual keyword",
            "the whole manual, or just the matching section",
        ),
    ];
    let rows = if i18n::en() { en } else { de };
    let mut out = format!(
        "\n {}\n\n",
        term::bold(trs!(
            "Focus – was ist heute dran?",
            "Focus – what's on for today?"
        ))
    );
    for (cmd, what) in rows {
        if term::text_width(cmd) > 28 {
            out.push_str(&format!(
                "   {}\n   {}{}\n",
                term::bold(cmd),
                " ".repeat(30),
                what
            ));
        } else {
            out.push_str(&format!(
                "   {}  {what}\n",
                term::bold(&term::pad_right(cmd, 28))
            ));
        }
    }
    out.push_str(&format!(
        "\n {}\n {}\n {}\n {}\n",
        term::dim(trs!(
            "Termine: heute, morgen, freitag, 3.12., in 2 wochen · jeden montag, alle 2 wochen freitag",
            "Dates: today, tomorrow, friday, 2026-12-03, in 2 weeks · every monday, every 2 weeks on friday"
        )),
        term::dim(trs!(
            "Statt „focus“ geht auch „f“, wenn du „focus einrichten“ benutzt hast.",
            "Instead of “focus” you can type “f” once you've run “focus setup”."
        )),
        term::dim(trs!(
            "Mehr zu allem: focus anleitung, etwa focus anleitung unterwegs",
            "More on everything: focus manual, for example focus manual mobile"
        )),
        term::dim(&tr!(
            "Deine Aufgaben liegen in {}",
            "Your tasks are in {}",
            path.display()
        )),
    ));
    if let Some(a) = away {
        out.push_str(&format!(
            " {}\n",
            term::dim(&tr!("Fürs Handy: {}", "For your phone: {}", a))
        ));
    }
    out
}

/// For confirmations: “Präsentation vorbereiten · Arbeit · fällig Freitag 27.11.”
pub fn summary(store: &Store, t: &Task) -> String {
    let mut parts = vec![t.display()];
    match store.topic_label(t) {
        Some(n) => parts.push(n),
        None => parts.push(tr!("ohne Thema", "no topic")),
    }
    if let (Some(n), Some(d)) = (t.every, t.due) {
        parts.push(format!("↻ {}", date::recurrence_label(n, d)));
    }
    if let Some(d) = t.due {
        parts.push(match crate::date::diff(d, store.today) {
            -6..=2 => format!("{} ({})", date::due_label(d, store.today), date::exact(d)),
            _ => tr!("fällig {}", "due {}", date::exact(d)),
        });
    }
    parts.join(" · ")
}

/// `focus 5`: one task with all its notes.
pub fn detail(store: &Store, nr: u32) -> String {
    let Some(i) = store.find(nr) else {
        return tr!(
            " Eine offene Aufgabe {nr} gibt es nicht.\n",
            " There's no open task {nr}.\n"
        );
    };
    let t = &store.tasks[i];
    let mut facts = Vec::new();
    match t.status {
        Status::Today => facts.push(tr!("steht auf heute", "on today")),
        Status::Waiting => {
            if let Some(p) = &t.waiting_for {
                facts.push(tr!("liegt bei {}", "with {}", tags::person_label(p)));
            }
        }
        _ => {}
    }
    if let Some(n) = store.topic_label(t) {
        facts.push(n);
    } else {
        facts.push(tr!("ohne Thema", "no topic"));
    }
    if let Some(d) = t.due {
        facts.push(date::due_label(d, store.today));
    }
    if let Some(n) = t.every {
        facts.push(format!(
            "↻ {}",
            date::recurrence_label(n, t.due.unwrap_or(store.today))
        ));
    }
    facts.push(date::age_label(t.since, store.today));

    let target = notes::Target::Task(nr, None);
    let mut out = format!(
        "\n {}  {}\n     {}\n",
        term::dim(&nr.to_string()),
        term::bold(&t.display()),
        term::dim(&facts.join(" · "))
    );
    let lines = notes::lines(store, &target);
    if lines.is_empty() {
        out.push_str(&format!(
            "\n {}\n",
            term::dim(&tr!(
                "Noch keine Notizen. Dazu: focus notiz {nr} Text oder Link",
                "No notes yet. Add one: focus note {nr} text or link"
            ))
        ));
    } else {
        out.push_str(&format!("\n{lines}\n"));
        let mut hints = vec![
            tr!("neu: focus notiz {nr} …", "new: focus note {nr} …"),
            tr!(
                "ändern: focus notiz {nr}.1 …",
                "change: focus note {nr}.1 …"
            ),
        ];
        if !store::links(&t.notes.join(" ")).is_empty() || !store::links(&t.text).is_empty() {
            hints.push(tr!("Link: focus öffnen {nr}", "link: focus open {nr}"));
        }
        out.push_str(&format!(" {}\n", term::dim(&hints.join(" · "))));
    }
    out
}

/// Today's tasks, short, for questions.
pub fn today_short(store: &Store) -> String {
    let mut out = String::new();
    for &i in &store.today_open() {
        let t = &store.tasks[i];
        out.push_str(&format!("   {:>3}  {}\n", t.nr, t.display()));
    }
    out
}
