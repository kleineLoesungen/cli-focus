//! `focus planen`: erst ein Überblick in einer Zeile, dann die Kandidaten für
//! heute, das Wichtigste zuerst und je Gruppe nach Fälligkeit. Was erst in mehr
//! als 7 Tagen fällig ist, fehlt. Im Terminal und im Browser gleich.

use crate::store::{self, Status, Store, Task};
use crate::{ops, review, term, tr, trs, view};

/// Die Gruppen, in dieser Reihenfolge.
const GROUPS: usize = 4;

fn group_title(g: usize) -> String {
    match g {
        0 => tr!("WICHTIG UND DRINGEND", "IMPORTANT AND URGENT"),
        1 => tr!("WICHTIG, OHNE EILE", "IMPORTANT, NO RUSH"),
        2 => tr!("DRINGEND, NICHT WICHTIG", "URGENT, NOT IMPORTANT"),
        _ => tr!("NACHHAKEN", "FOLLOW UP"),
    }
}

/// Bei anderen, aber fällig, überfällig oder schon lange: Zeit nachzuhaken.
fn needs_follow_up(store: &Store, t: &Task) -> bool {
    t.status == Status::Waiting && (store.is_urgent(t) || store.is_stale(t))
}

/// Die Kandidaten je Gruppe als Nummern. Was schon auf heute steht, fehlt.
fn candidates(store: &Store) -> [Vec<u32>; GROUPS] {
    let mut g: [Vec<&Task>; GROUPS] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for t in &store.tasks {
        if t.status == Status::Open {
            let r = ops::rank(store, t) as usize;
            if r < 3 {
                g[r].push(t);
            }
        } else if needs_follow_up(store, t) {
            g[3].push(t);
        }
    }
    g[0].sort_by_key(|t| (t.due, t.nr));
    g[1].sort_by_key(|t| (store.topic_rank(t), t.due.is_none(), t.due, t.since));
    g[2].sort_by_key(|t| (t.due, t.nr));
    g[3].sort_by_key(|t| (t.due.is_none(), t.due, t.since));
    g.map(|v| v.iter().map(|t| t.nr).collect())
}

/// „1 überfällig · 2 bald fällig · 5 wichtig ohne Eile · 1 zum Nachhaken · 4 weder noch“
fn overview(store: &Store, c: &[Vec<u32>; GROUPS]) -> String {
    let overdue = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open && store.is_overdue(t))
        .count();
    let soon = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open && store.is_urgent(t) && !store.is_overdue(t))
        .count();
    let neither = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open && ops::rank(store, t) == 3)
        .count();
    let mut parts = Vec::new();
    if overdue > 0 {
        parts.push(tr!("{overdue} überfällig", "{overdue} overdue"));
    }
    if soon > 0 {
        parts.push(tr!("{soon} bald fällig", "{soon} due soon"));
    }
    if !c[1].is_empty() {
        parts.push(tr!(
            "{} wichtig ohne Eile",
            "{} important, no rush",
            c[1].len()
        ));
    }
    if !c[3].is_empty() {
        parts.push(tr!("{} zum Nachhaken", "{} to follow up", c[3].len()));
    }
    if neither > 0 {
        parts.push(tr!("{neither} weder noch", "{neither} neither"));
    }
    parts.join(" · ")
}

fn today_count(store: &Store) -> String {
    tr!(
        "Heute: {} von {}",
        "Today: {} of {}",
        store.today_open().len(),
        store::today_limit()
    )
}

fn line(store: &Store, nr: u32) -> String {
    let i = store.find(nr).unwrap_or(0);
    format!(
        "   {}  {}",
        term::dim(&format!("{nr:>3}")),
        review::describe(store, i)
    )
}

/// Wann es fällig ist, grob: heute (oder schon vorbei), morgen, übermorgen,
/// in den nächsten 7 Tagen, ohne Termin. Später Fälliges hat `None`.
fn when(store: &Store, t: &Task) -> Option<usize> {
    match t.due.map(|d| (d - store.today).num_days()) {
        Some(..=0) => Some(0),
        Some(1) => Some(1),
        Some(2) => Some(2),
        Some(3..=7) => Some(3),
        Some(_) => None,
        None => Some(4),
    }
}

fn when_title(w: usize) -> String {
    match w {
        0 => tr!("Heute", "Today"),
        1 => tr!("Morgen", "Tomorrow"),
        2 => tr!("Übermorgen", "Day after tomorrow"),
        3 => tr!("Nächste 7 Tage", "Next 7 days"),
        _ => tr!("Ohne Termin", "No date"),
    }
}

pub fn run(store: &mut Store) -> Result<(), String> {
    let c = candidates(store);
    let width = term::width().min(80);
    println!();
    print!(
        "{}",
        view::header_line(
            &tr!("Plan für heute", "Plan for today"),
            &today_count(store),
            width
        )
    );
    let summary = overview(store, &c);
    if !summary.is_empty() {
        println!(" {}", summary);
    }

    if c.iter().all(Vec::is_empty) {
        println!(
            "\n {}",
            trs!(
                "Nichts Wichtiges oder Dringendes wartet auf dich.",
                "Nothing important or urgent is waiting for you."
            )
        );
        println!(
            " {}",
            term::dim(trs!(
                "Alles andere: focus alles",
                "Everything else: focus all"
            ))
        );
        return Ok(());
    }

    if !store.today_open().is_empty() {
        println!("\n {}", term::bold(trs!("AUF HEUTE", "ON TODAY")));
        print!("{}", view::today_short(store));
    }
    let mut later = 0;
    for (g, nrs) in c.iter().enumerate() {
        // Je Gruppe nach Fälligkeit; die Reihenfolge innerhalb bleibt.
        let mut by_when: [Vec<u32>; 5] = Default::default();
        for &nr in nrs {
            let Some(i) = store.find(nr) else { continue };
            match when(store, &store.tasks[i]) {
                Some(w) => by_when[w].push(nr),
                None => later += 1,
            }
        }
        if by_when.iter().all(Vec::is_empty) {
            continue;
        }
        println!("\n {}", term::bold(&group_title(g)));
        for (w, nrs) in by_when.iter().enumerate() {
            if nrs.is_empty() {
                continue;
            }
            println!("  {}", term::dim(&when_title(w)));
            for &nr in nrs {
                println!("{}", line(store, nr));
            }
        }
    }
    if later > 0 {
        println!(
            "\n {}",
            term::dim(&tr!(
                "{later} später fällig, nicht gezeigt",
                "{later} due later, not shown"
            ))
        );
    }
    println!(
        "\n {}",
        term::dim(trs!(
            "Auf heute legen: focus heute <Nr>",
            "Put on today: focus today <no>"
        ))
    );
    Ok(())
}
