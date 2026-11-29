//! `focus planen`: erst ein Überblick in einer Zeile, dann die Kandidaten für
//! heute einzeln, das Wichtigste zuerst. Eine Taste je Aufgabe, bis heute voll ist.

use crate::store::{self, Status, Store, Task};
use crate::{i18n, ops, review, term, tr, trs, view};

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

    if !term::is_interactive() {
        if !store.today_open().is_empty() {
            println!("\n {}", term::bold(trs!("AUF HEUTE", "ON TODAY")));
            print!("{}", view::today_short(store));
        }
        for (g, nrs) in c.iter().enumerate() {
            if nrs.is_empty() {
                continue;
            }
            println!("\n {}", term::bold(&group_title(g)));
            for &nr in nrs {
                println!("{}", line(store, nr));
            }
        }
        println!(
            "\n {}",
            term::dim(trs!(
                "Auf heute legen: focus heute <Nr> · Schritt für Schritt: focus planen in einem Terminalfenster",
                "Put on today: focus today <no> · step by step: focus plan in a terminal window"
            ))
        );
        return Ok(());
    }

    // Was schon auf heute steht, zum Beispiel Focus' Vorschlag vom Morgen.
    if !store.today_open().is_empty() {
        println!(
            "\n {}",
            if store.suggested {
                trs!(
                    "Auf heute steht Focus' Vorschlag:",
                    "Today has Focus' suggestion:"
                )
            } else {
                trs!("Auf heute steht schon:", "Today already has:")
            }
        );
        print!("{}", view::today_short(store));
        print!(
            " {}  ",
            term::dim(trs!(
                "Enter behält sie · [n] neu wählen · q fertig",
                "Enter keeps them · [n] pick anew · q done"
            ))
        );
        let key = term::read_key().map_err(term::io_err)?;
        println!();
        match key {
            'q' | '\x1b' => return finish(store),
            'n' => {
                for nr in today_nrs(store) {
                    ops::later(store, nr)?;
                }
                store.suggested = false;
                println!(
                    " {}",
                    term::dim(trs!("→ Heute ist wieder leer.", "→ Today is empty again."))
                );
                store.save()?;
            }
            _ => {}
        }
    }

    println!(
        "\n {}",
        term::dim(trs!(
            "Eine Taste je Aufgabe. Enter zeigt die nächste, q hört auf.",
            "One key per task. Enter shows the next one, q stops."
        ))
    );

    // Neu ermitteln: Was eben von heute genommen wurde, gehört wieder dazu.
    let c = candidates(store);
    let mut swapping = false;
    for (g, nrs) in c.iter().enumerate() {
        let nrs: Vec<u32> = nrs
            .iter()
            .copied()
            .filter(|&nr| store.find(nr).is_some())
            .collect();
        if nrs.is_empty() {
            continue;
        }
        println!(
            "\n {}  {}",
            term::bold(&group_title(g)),
            term::dim(&nrs.len().to_string())
        );
        for nr in nrs {
            let Some(i) = store.find(nr) else { continue };
            let status = store.tasks[i].status;
            if !matches!(status, Status::Open | Status::Waiting) {
                continue;
            }
            if !swapping && store.today_open().len() >= store::today_limit() {
                print!(
                    "\n {}\n {}  ",
                    term::green(&tr!(
                        "Heute ist voll: {} Aufgaben.",
                        "Today is full: {} tasks.",
                        store::today_limit()
                    )),
                    term::dim(trs!(
                        "[w] weiter ansehen und tauschen · Enter fertig",
                        "[s] keep looking and swap · Enter done"
                    ))
                );
                let key = term::read_key().map_err(term::io_err)?;
                println!();
                if !matches!(key, 'w' | 's') {
                    return finish(store);
                }
                swapping = true;
            }
            let waiting = status == Status::Waiting;
            println!("{}", line(store, nr));
            let keys = match (i18n::en(), waiting) {
                (false, false) => {
                    "[h] heute · Enter weiter · [f] erledigt · [x] streichen · [g] nächste Gruppe"
                }
                (false, true) => {
                    "[n] nachhaken (auf heute) · Enter weiter · [f] erledigt · [g] nächste Gruppe"
                }
                (true, false) => "[t] today · Enter next · [d] done · [x] drop · [g] next group",
                (true, true) => "[f] follow up (on today) · Enter next · [d] done · [g] next group",
            };
            print!("   {}  ", term::dim(keys));
            let result = loop {
                let key = german_key(term::read_key().map_err(term::io_err)?, waiting);
                let r = match (key, waiting) {
                    ('\n' | ' ', _) => Some(Step::Next),
                    ('q' | '\x1b', _) => {
                        println!();
                        return finish(store);
                    }
                    ('g', _) => Some(Step::NextGroup),
                    ('f', _) => Some(Step::Did(ops::done(store, nr))),
                    ('x', false) => Some(Step::Did(
                        ops::strike(store, nr).map(|_| tr!(" gestrichen", " dropped")),
                    )),
                    ('h', false) => {
                        println!();
                        Some(Step::Did(ops::put_today(store, nr, None)))
                    }
                    ('n', true) => Some(Step::Did(ops::follow_up(store, nr))),
                    _ => None,
                };
                if let Some(r) = r {
                    break r;
                }
            };
            match result {
                // [g]: der Rest dieser Gruppe bleibt, wie er ist.
                Step::NextGroup => {
                    println!();
                    break;
                }
                Step::Next => println!(),
                Step::Did(Ok(msg)) => println!(
                    "\n   {}",
                    term::dim(&format!("→ {}", msg.trim_start_matches(' ')))
                ),
                Step::Did(Err(e)) => println!("\n   {}", term::red(&e)),
            }
            store.save()?;
        }
    }
    finish(store)
}

/// Was eine Taste bewirkt hat.
enum Step {
    Next,
    NextGroup,
    Did(Result<String, String>),
}

fn today_nrs(store: &Store) -> Vec<u32> {
    store
        .today_open()
        .iter()
        .map(|&i| store.tasks[i].nr)
        .collect()
}

/// Englische Tasten auf die deutschen, mit denen `run` arbeitet.
fn german_key(key: char, waiting: bool) -> char {
    if !i18n::en() {
        return key;
    }
    match (key, waiting) {
        ('t', false) => 'h',
        ('f', true) => 'n',
        ('d', _) => 'f',
        ('h' | 'n' | 'f', _) => '?',
        (k, _) => k,
    }
}

/// Zum Schluss die Liste für heute und der nächste Schritt.
fn finish(store: &mut Store) -> Result<(), String> {
    store.save()?;
    if store.today_open().is_empty() {
        println!(
            "\n {}",
            trs!(
                "Auf heute steht noch nichts. Auswählen: focus heute <Nr>",
                "Nothing on today yet. To pick: focus today <no>"
            )
        );
        return Ok(());
    }
    println!(
        "\n {}  {}",
        term::bold(trs!("Dein Plan für heute", "Your plan for today")),
        term::dim(&today_count(store))
    );
    print!("{}", view::today_short(store));
    println!(
        " {}",
        term::dim(trs!("Loslegen: focus jetzt", "Get going: focus now"))
    );
    Ok(())
}
