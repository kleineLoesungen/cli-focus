//! Unterwegs: zwei Dateien in einem Ordner, den auch dein Handy sieht.
//!
//! `Focus.html` zeigt den Stand zum Ansehen am Handy. Die Datei für Neues
//! (`Focus-neu.md`) hat nur einen Abschnitt „Neu“ für das, was dir unterwegs
//! einfällt; Kurzbefehle hängen dort einfach eine Zeile an.
//!
//! Beides sind Kopien, nie die Aufgabendatei selbst, und schlichte Dateien:
//! Welcher Sync-Dienst sie zum Handy bringt (iCloud Drive, Google Drive,
//! Dropbox, Nextcloud, Syncthing …), ist egal. Bei jedem Aufruf holt Focus
//! zuerst die Zeilen unter „Neu“ als Aufgaben ab und schreibt danach beide
//! Dateien neu. Was zwischendurch unter „Neu“ dazukommt, bleibt stehen und
//! kommt beim nächsten Mal dran.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{Datelike, NaiveDate};

use crate::link::{self, Link, Login};
use crate::store::{Status, Store, Task};
use crate::{config, date, i18n, ops, store, tags, term, tr, trs};

/// Der Name der Datei für Neues in einem neu eingerichteten Ordner. Ein schon
/// eingerichteter Ort steht mit Dateinamen in den Einstellungen und bleibt.
pub fn file_name() -> &'static str {
    trs!("Focus-neu.md", "Focus-new.md")
}

/// Die Seite zum Ansehen liegt neben der Datei für Neues.
pub const PAGE_NAME: &str = "Focus.html";

/// Wo die Seite zum Ansehen liegt, wenn die Datei für Neues `inbox` ist.
pub fn page_path(inbox: &Path) -> PathBuf {
    inbox.parent().unwrap_or(Path::new(".")).join(PAGE_NAME)
}

fn new_heading() -> &'static str {
    trs!("## Neu", "## New")
}

/// Welcher Dienst den Ordner zum Handy bringt, entscheidest du.
pub fn sync_hint() -> &'static str {
    trs!(
        "Den Ordner muss ein Sync-Dienst zum Handy bringen, etwa iCloud Drive, Google Drive, Dropbox, OneDrive, Nextcloud oder Syncthing.",
        "A sync service has to bring the folder to your phone, for example iCloud Drive, Google Drive, Dropbox, OneDrive, Nextcloud or Syncthing."
    )
}

/// Vor dem Datum oben in der Datei. Gelesen werden beide.
fn stand() -> &'static str {
    trs!("Stand: ", "As of: ")
}
const STANDS: [&str; 2] = ["Stand: ", "As of: "];

/// Was für unterwegs eingestellt ist, so wie es dasteht: ein Ort oder ein Link.
///
/// `FOCUS_UNTERWEGS` geht vor (leer oder „aus“: nichts). Mit einer Spieldatei in
/// `FOCUS_DATEI` gilt die Einstellung nicht: Sonst stünde Spielzeug am Handy.
fn configured() -> Option<String> {
    if let Some(v) = std::env::var_os("FOCUS_UNTERWEGS") {
        let s = v.to_string_lossy().trim().to_string();
        if s.is_empty() || i18n::word(&s) == "aus" {
            return None;
        }
        return Some(s);
    }
    if store::play_file().is_some() {
        return None;
    }
    config::get_str(config::AWAY_KEY)
}

/// Wo die Datei für Neues liegt, oder `None`, wenn Focus nichts fürs Handy
/// schreibt. Bei einem Link ist es die lokale Kopie, die der Abgleich mit dem
/// Server austauscht.
pub fn path() -> Option<PathBuf> {
    let v = configured()?;
    Some(match Link::parse(&v) {
        Some(l) => link::local_inbox(&l),
        None => file_in(config::expand(&v)),
    })
}

/// Der Link, wenn unterwegs über einen Link läuft.
pub fn link() -> Option<Link> {
    configured().and_then(|v| Link::parse(&v))
}

/// Für Anzeigen: der Ordner oder der Link.
pub fn shown() -> Option<String> {
    let v = configured()?;
    Some(match Link::parse(&v) {
        Some(l) => l.shown().to_string(),
        None => file_in(config::expand(&v))
            .parent()
            .unwrap_or(Path::new("."))
            .display()
            .to_string(),
    })
}

/// Ein Ordner bekommt den üblichen Dateinamen, eine `.md`-Datei bleibt, wie sie ist.
pub fn file_in(p: PathBuf) -> PathBuf {
    let is_md = p
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("txt"));
    if is_md && !p.is_dir() {
        p
    } else {
        p.join(file_name())
    }
}

/// Was beim Abholen herauskam.
#[derive(Default)]
pub struct Pickup {
    /// Die Zeilen unter „Neu“, die jetzt Aufgaben sind (so, wie sie dort standen).
    pub taken: Vec<String>,
    /// Bestätigungen zum Anzeigen.
    pub messages: Vec<String>,
    /// iCloud hat die Datei noch nicht auf den Mac geladen: diesmal nichts tun.
    pub pending: bool,
}

/// Holt die Zeilen unter „Neu“ als Aufgaben in die Aufgabendatei.
pub fn pick_up(store: &mut Store, path: &Path) -> Result<Pickup, String> {
    if still_in_cloud(path) {
        return Ok(Pickup {
            pending: true,
            messages: vec![tr!(
                "Die Unterwegs-Datei ist noch nicht aus iCloud geladen. Beim nächsten Aufruf hole ich sie ab.",
                "The mobile file isn't downloaded from iCloud yet. I'll pick it up next time."
            )],
            ..Pickup::default()
        });
    }
    let text = read(path)?;
    let mut pickup = Pickup::default();
    for raw in new_lines(&text) {
        let Some(entry) = clean(&raw) else {
            pickup.taken.push(raw);
            continue;
        };
        // Klappt das Aufschreiben nicht, bleibt die Zeile stehen.
        if let Ok(msg) = ops::add(store, &entry) {
            pickup.messages.push(msg);
            pickup.taken.push(raw);
        }
    }
    Ok(pickup)
}

/// Schreibt die Datei für Neues und die Seite zum Ansehen. Zeilen unter „Neu“,
/// die nicht abgeholt wurden, bleiben stehen; dafür liest Focus die Datei direkt
/// vor dem Schreiben noch einmal. `Ok(true)`, wenn sich etwas geändert hat.
pub fn write(store: &Store, path: &Path, taken: &[String]) -> Result<bool, String> {
    if still_in_cloud(path) {
        return Ok(false);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    if !dir.as_os_str().is_empty() && !dir.is_dir() {
        return Err(tr!(
            "Den Ordner für unterwegs gibt es nicht mehr: {}. Neu festlegen: focus unterwegs <ordner>, abschalten: focus unterwegs aus",
            "The folder for your phone is gone: {}. Set a new one: focus mobile <folder>, turn off: focus mobile off",
            dir.display()
        ));
    }
    let current = read(path)?;
    let mut keep = new_lines(&current);
    for t in taken {
        if let Some(i) = keep.iter().position(|k| k == t) {
            keep.remove(i);
        }
    }
    let mut changed = false;
    // Nur schreiben, wenn sich etwas ändert: Sonst kämen Kurzbefehle, die gerade
    // anhängen, und der Sync-Dienst unnötig in die Quere.
    let inbox = render_inbox(&keep);
    if inbox != current {
        replace(path, &inbox)?;
        changed = true;
    }
    let page = page_path(path);
    if !still_in_cloud(&page) {
        let now = chrono::Local::now().format("%H:%M").to_string();
        let html = render_html(store, &keep, &now, path);
        if without_stand(&html) != without_stand(&read(&page)?) {
            replace(&page, &html)?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Erst daneben schreiben, dann umbenennen: Der Sync-Dienst sieht nie eine halbe Datei.
fn replace(path: &Path, text: &str) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let tmp = dir.join(format!(
        ".{}.neu",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(file_name())
    ));
    fs::write(&tmp, text)
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| {
            tr!(
                "Ich kann {} nicht schreiben: {e}",
                "I can't write {}: {e}",
                path.display()
            )
        })
}

fn read(path: &Path) -> Result<String, String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(tr!(
            "Ich kann {} nicht lesen: {e}",
            "I can't read {}: {e}",
            path.display()
        )),
    }
}

/// iCloud ersetzt nicht geladene Dateien durch `.Name.icloud`. Dann wird sie
/// angefordert, und Focus lässt sie diesmal in Ruhe, statt sie für leer zu halten.
fn still_in_cloud(path: &Path) -> bool {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    let stub = dir.join(format!(".{}.icloud", name.to_string_lossy()));
    if path.exists() || !stub.exists() {
        return false;
    }
    let _ = Command::new("brctl").arg("download").arg(path).output();
    true
}

/// Die nicht leeren Zeilen unter „## Neu“, bis zur nächsten Überschrift oder zum
/// Ende der Datei. Der Hinweis darüber zählt nicht.
pub(crate) fn new_lines(text: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("## ") {
            let h = h.trim().to_lowercase();
            inside = h.starts_with("neu") || h.starts_with("new");
            continue;
        }
        if inside && !t.is_empty() {
            out.push(t.to_string());
        }
    }
    out
}

/// Aus „- [ ] Trikots bestellen #verein freitag“ wird, was `focus +` bekäme.
/// `None` für Zeilen ohne Inhalt, etwa ein einzelnes „-“.
fn clean(line: &str) -> Option<String> {
    let mut s = line.trim();
    for prefix in ["- [ ]", "* [ ]", "- [x]", "-", "*", "•", "+", "–"] {
        // Nur als eigenes Zeichen vorn: „+49 anrufen“ bleibt, wie es ist.
        if let Some(rest) = s.strip_prefix(prefix)
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            s = rest.trim_start();
            break;
        }
    }
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// Ohne die Uhrzeit hinter „Stand:“: Die allein ist kein Grund zum Schreiben,
/// ein neuer Tag schon.
fn without_stand(text: &str) -> String {
    text.lines()
        .map(|l| {
            if STANDS.iter().any(|p| l.contains(p))
                && let Some(i) = l.rfind(", ")
                && is_time(&l[i + 2..])
            {
                format!("{}{}", &l[..i], &l[i + 7..])
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Fängt mit einer Uhrzeit wie „06:10“ an?
fn is_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 5
        && b[0].is_ascii_digit()
        && b[1].is_ascii_digit()
        && b[2] == b':'
        && b[3].is_ascii_digit()
        && b[4].is_ascii_digit()
}

/// Die Datei für Neues: ein kurzer Hinweis und darunter „Neu“. Was Kurzbefehle
/// oder andere Apps anhängen, landet so von selbst unter „Neu“.
pub fn render_inbox(keep: &[String]) -> String {
    let mut s = String::from(trs!("# Focus · Neues\n\n", "# Focus · new\n\n"));
    s.push_str(&tr!(
        "Eine Zeile je Aufgabe unter „Neu“, wie bei „focus +“, etwa „Trikots bestellen\n\
         #verein freitag“. Focus übernimmt sie beim nächsten Aufruf am Computer und\n\
         leert den Abschnitt wieder. Was ansteht, zeigt {}.\n\n",
        "One line per task under “New”, like with “focus +”, for example “order\n\
         jerseys #club friday”. Focus picks them up the next time it runs on your\n\
         computer and empties the section again. {} shows what's on.\n\n",
        PAGE_NAME
    ));
    s.push_str(new_heading());
    s.push('\n');
    for k in keep {
        s.push_str(k);
        s.push('\n');
    }
    s
}

/// Die Seite zum Ansehen am Handy, im Stil von `focus web`: dunkel, hell, wenn
/// das Handy hell ist, ohne Skript, damit auch eine Vorschau sie zeigt. Termine
/// stehen mit Datum da („fällig Samstag 28.11.“), nicht als „morgen“: Am Handy
/// liest man sie vielleicht erst übermorgen.
pub fn render_html(store: &Store, keep: &[String], now: &str, inbox: &Path) -> String {
    let today = store.today;
    let mut s = String::from("<!doctype html>\n");
    s.push_str(&format!(
        "<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Focus</title>\n{PAGE_STYLE}</head>\n<body>\n",
        trs!("de", "en")
    ));
    s.push_str("<h1><span class=\"green\">›</span> focus</h1>\n");
    // Eine eigene Zeile: Die Uhrzeit darin allein ist kein Grund zum Schreiben.
    s.push_str(&format!(
        "<p class=\"stand\">{}{}, {now}</p>\n",
        stand(),
        esc(&date::exact(today))
    ));

    let done = store.done_today();
    let open_today = store.today_open();
    if !done.is_empty() || !open_today.is_empty() {
        s.push_str(&format!(
            "<h2 class=\"green\">{} · {}</h2>\n<ul>\n",
            trs!("Heute", "Today"),
            esc(&date::exact(today))
        ));
        for &i in &done {
            let t = &store.tasks[i];
            s.push_str(&li("✓", "done", t, Vec::new()));
        }
        for &i in &open_today {
            s.push_str(&task_li(store, &store.tasks[i], true));
        }
        s.push_str("</ul>\n");
    }

    // Themen-Notizen nur beim ersten Auftauchen des Themas, nicht doppelt.
    let mut noted: Vec<String> = Vec::new();
    let soon: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open && store.is_urgent(t))
        .collect();
    if !soon.is_empty() {
        s.push_str(&format!("<h2>{}</h2>\n", trs!("Bald fällig", "Due soon")));
        s.push_str(&by_topic(store, &soon, &mut noted));
    }

    let mut waiting: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Waiting)
        .collect();
    waiting.sort_by_key(|t| (t.since, t.nr));
    if !waiting.is_empty() {
        s.push_str(&format!(
            "<h2>{}</h2>\n<ul>\n",
            trs!("Warte auf", "Waiting for")
        ));
        for t in &waiting {
            let mut meta = Vec::new();
            let since = short_date(t.since, today);
            meta.push(esc(&match &t.waiting_for {
                Some(p) => tr!(
                    "bei {} seit {since}",
                    "with {} since {since}",
                    tags::display(p)
                ),
                None => tr!("seit {since}", "since {since}"),
            }));
            if let Some(d) = t.due {
                meta.push(due_html(store, t, d));
            }
            s.push_str(&li(&t.nr.to_string(), "", t, meta));
        }
        s.push_str("</ul>\n");
    }

    let rest: Vec<&Task> = store
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open && !store.is_urgent(t))
        .collect();
    if !rest.is_empty() {
        s.push_str(&format!("<h2>{}</h2>\n", trs!("Offen", "Open")));
        s.push_str(&by_topic(store, &rest, &mut noted));
    }

    if !store.tasks.iter().any(Task::is_active) {
        s.push_str(&format!(
            "<p class=\"empty\">{}</p>\n",
            trs!("Gerade ist nichts offen.", "Nothing is open right now.")
        ));
    }

    // Was in der Datei für Neues steht und noch nicht übernommen ist.
    if !keep.is_empty() {
        s.push_str(&format!(
            "<h2>{}</h2>\n<ul>\n",
            trs!("Noch nicht übernommen", "Not picked up yet")
        ));
        for k in keep {
            s.push_str(&format!(
                "<li class=\"new\"><span class=\"nr\">+</span><div><span class=\"t\">{}</span></div></li>\n",
                esc(k)
            ));
        }
        s.push_str("</ul>\n");
    }

    let inbox_name = inbox
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name().to_string());
    s.push_str(&format!(
        "<footer>{}</footer>\n</body>\n</html>\n",
        tr!(
            "Neues: eine Zeile an {} anhängen, etwa per Kurzbefehl. Focus übernimmt sie beim nächsten Aufruf am Computer. Abhaken und ändern geht am Computer.",
            "New things: add a line to {}, for example with a shortcut. Focus picks it up the next time it runs on your computer. Checking off and changing happens on the computer.",
            esc(&inbox_name)
        )
    ));
    s
}

/// Aufgaben nach Thema, so wie in der Liste: erst die wichtigen Themen, dann
/// die übrigen, zuletzt ohne Thema; darin nach Termin. Unter einem Thema stehen
/// seine Notizen, aber nur beim ersten Mal (`noted`).
fn by_topic(store: &Store, list: &[&Task], noted: &mut Vec<String>) -> String {
    let mut s = String::new();
    let mut groups: Vec<(Option<String>, bool)> = store
        .important
        .iter()
        .map(|n| (Some(n.clone()), true))
        .chain(store.other.iter().map(|n| (Some(n.clone()), false)))
        .collect();
    groups.push((None, false));
    for (name, important) in groups {
        let key = name.as_deref().map(tags::key);
        let mut tasks: Vec<&&Task> = list
            .iter()
            .filter(|t| t.topic_tag().map(|tag| tags::key(&tag)) == key)
            .collect();
        if tasks.is_empty() {
            continue;
        }
        tasks.sort_by_key(|t| (t.due.is_none(), t.due, t.nr));
        let title = match &name {
            Some(n) if important => format!(
                "{} <span class=\"yellow\">· {}</span>",
                esc(n),
                trs!("wichtig", "important")
            ),
            Some(n) => esc(n),
            None => format!(
                "<span class=\"d\">{}</span>",
                trs!("Ohne Thema", "No topic")
            ),
        };
        s.push_str(&format!("<h3>{title}</h3>\n"));
        if let Some(n) = &name
            && !noted.contains(n)
        {
            noted.push(n.clone());
            for note in store.notes_of_topic(n) {
                s.push_str(&format!("<p class=\"topic-note\">{}</p>\n", linked(note)));
            }
        }
        s.push_str("<ul>\n");
        for t in tasks {
            s.push_str(&task_li(store, t, false));
        }
        s.push_str("</ul>\n");
    }
    s
}

/// Eine Aufgabe mit Thema (wo es nicht schon als Überschrift dasteht) und Termin.
fn task_li(store: &Store, t: &Task, with_topic: bool) -> String {
    let mut meta = Vec::new();
    if with_topic && let Some(n) = store.topic_name(t) {
        meta.push(esc(&n));
    }
    if let Some(d) = t.due {
        meta.push(due_html(store, t, d));
    }
    li(&t.nr.to_string(), "", t, meta)
}

/// Eine Zeile der Liste: Nummer, Text, darunter klein Thema und Termin und die
/// Notizen. Unterwegs sind die Notizen der Zusammenhang, der sonst fehlt.
fn li(nr: &str, class: &str, t: &Task, meta: Vec<String>) -> String {
    let class = if class.is_empty() {
        String::new()
    } else {
        format!(" class=\"{class}\"")
    };
    let mut s = format!(
        "<li{class}><span class=\"nr\">{nr}</span><div><span class=\"t\">{}</span>",
        people(&t.display())
    );
    if !meta.is_empty() {
        s.push_str(&format!("<span class=\"meta\">{}</span>", meta.join(" · ")));
    }
    for n in &t.notes {
        s.push_str(&format!("<span class=\"note\">{}</span>", linked(n)));
    }
    s.push_str("</div></li>\n");
    s
}

/// Überfällig rot, bald fällig gelb, alles andere gedämpft.
fn due_html(store: &Store, t: &Task, d: NaiveDate) -> String {
    let class = if t.every.is_none() && d < store.today {
        "red"
    } else if store.is_urgent(t) {
        "yellow"
    } else {
        "d"
    };
    format!(
        "<span class=\"{class}\">{}</span>",
        esc(&due_text(t, d, store.today))
    )
}

fn esc(s: &str) -> String {
    crate::web::escape(s)
}

/// Personen wie in `focus web` farbig.
fn people(text: &str) -> String {
    words_html(text, |w| {
        (w.len() > 1 && w.starts_with('@'))
            .then(|| format!("<span class=\"cyan\">{}</span>", esc(w)))
    })
}

/// Links in Notizen lassen sich antippen.
fn linked(text: &str) -> String {
    words_html(text, |w| {
        (w.starts_with("https://") || w.starts_with("http://")).then(|| {
            let url = esc(w);
            format!("<a href=\"{url}\">{url}</a>")
        })
    })
}

/// Wort für Wort: was `special` erkennt, wird so geschrieben, alles andere maskiert.
fn words_html(text: &str, special: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if !word.is_empty() {
            out.push_str(&special(word).unwrap_or_else(|| esc(word)));
            word.clear();
        }
    };
    for c in text.chars() {
        if c.is_whitespace() {
            flush(&mut word, &mut out);
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// Farben und Schrift wie `focus web`, ohne Skript.
const PAGE_STYLE: &str = r#"<link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E %3Crect width='64' height='64' rx='14' fill='%2315171a'/%3E %3Crect x='2' y='2' width='60' height='60' rx='12' fill='none' stroke='%232a2e34' stroke-width='2'/%3E %3Cpath d='M15 20 L29 32 L15 44' fill='none' stroke='%237fc77f' stroke-width='6' stroke-linecap='round' stroke-linejoin='round'/%3E %3Crect x='33' y='41' width='17' height='6' rx='2' fill='%237fc77f'/%3E %3Ccircle cx='49' cy='17' r='4' fill='%236cc5d6'/%3E %3C/svg%3E">
<style>
  :root {
    --bg: #15171a; --fg: #d8dade; --dim: #7c828c; --line: #2a2e34;
    --green: #7fc77f; --red: #ef7b72; --yellow: #e2c46c; --cyan: #6cc5d6; --link: #8fb8f0;
  }
  @media (prefers-color-scheme: light) {
    :root {
      --bg: #fbfbf8; --fg: #24272b; --dim: #868b93; --line: #e3e3de;
      --green: #2f8a3a; --red: #c0392b; --yellow: #9a7400; --cyan: #127a8c; --link: #2457a6;
    }
  }
  html { background: var(--bg); }
  body {
    margin: 0 auto; max-width: 72ch; padding: 20px 16px 48px;
    background: var(--bg); color: var(--fg);
    font: 15px/1.45 ui-monospace, "SF Mono", Menlo, Consolas, monospace;
    -webkit-text-size-adjust: 100%;
  }
  h1 { margin: 0; font-size: 22px; }
  .stand { margin: 2px 0 0; color: var(--dim); }
  h2 { margin: 28px 0 4px; padding-bottom: 6px; border-bottom: 1px solid var(--line); font-size: inherit; }
  h3 { margin: 18px 0 2px; font-size: inherit; color: var(--cyan); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; gap: 1.2ch; padding: 8px 0; border-bottom: 1px solid var(--line); }
  li > div { flex: 1; min-width: 0; }
  .nr { flex: 0 0 3ch; text-align: right; color: var(--dim); }
  .meta, .note { display: block; margin-top: 2px; font-size: 13px; color: var(--dim); }
  .note { padding-left: 1ch; border-left: 2px solid var(--line); }
  li.done .nr, li.new .nr { color: var(--green); font-weight: 700; }
  li.done .t { color: var(--dim); text-decoration: line-through; }
  li.new .t { color: var(--dim); }
  .topic-note { margin: 2px 0 4px; font-size: 13px; color: var(--dim); }
  .empty { margin-top: 28px; color: var(--dim); }
  footer { margin-top: 32px; font-size: 13px; color: var(--dim); }
  a { color: var(--link); text-decoration: none; word-break: break-all; }
  .d { color: var(--dim); } .red { color: var(--red); font-weight: 700; }
  .green { color: var(--green); } .yellow { color: var(--yellow); } .cyan { color: var(--cyan); }
</style>
"#;

fn due_text(t: &Task, d: NaiveDate, today: NaiveDate) -> String {
    let when = if d.year() == today.year() {
        date::exact(d)
    } else {
        format!("{} {}", date::weekday(d), date::to_file(d))
    };
    match t.every {
        Some(n) => tr!(
            "↻ {}, nächstes Mal {when}",
            "↻ {}, next time {when}",
            date::recurrence_label(n, d)
        ),
        None if d < today => tr!("überfällig seit {when}", "overdue since {when}"),
        None => tr!("fällig {when}", "due {when}"),
    }
}

fn short_date(d: NaiveDate, today: NaiveDate) -> String {
    if d.year() == today.year() {
        date::short(d)
    } else {
        date::to_file(d)
    }
}

/// `focus unterwegs`, `focus unterwegs <ordner>`, `focus unterwegs aus`
pub fn command(args: &[String]) -> Result<String, String> {
    let arg = args.join(" ");
    let arg = arg.trim();
    if arg.is_empty() {
        return Ok(status());
    }
    // Abgeglichen hat main schon vor dem Laden, damit das Geholte gleich übernommen wird.
    if i18n::word(arg) == "abgleichen" {
        return Ok(String::new());
    }
    if std::env::var_os("FOCUS_UNTERWEGS").is_some() {
        return Err(tr!(
            "Gerade gilt FOCUS_UNTERWEGS. Ohne die Variable noch einmal versuchen.",
            "FOCUS_UNTERWEGS is in effect. Try again without the variable."
        ));
    }
    if let Some(p) = store::play_file() {
        return Err(tr!(
            "Gerade gilt die Spieldatei FOCUS_DATEI={}. Was Focus fürs Handy schreibt, gehört zu deinen echten Aufgaben; ohne FOCUS_DATEI noch einmal versuchen.",
            "The practice file FOCUS_DATEI={} is in effect. What Focus writes for your phone belongs to your real tasks; try again without FOCUS_DATEI.",
            p.display()
        ));
    }
    if i18n::word(arg) == "aus" {
        let before = shown();
        let had_link = link().is_some();
        config::set(config::AWAY_KEY, None)?;
        if had_link {
            link::unsave()?;
            link::forget();
        }
        return Ok(match before {
            Some(place) => tr!(
                " {} Focus schreibt nichts mehr fürs Handy. Die letzten Dateien bleiben in {}",
                " {} Focus no longer writes anything for your phone. The last files stay in {}",
                term::green("✓"),
                place
            ),
            None => tr!(
                " Focus hat nichts fürs Handy geschrieben.",
                " Focus wasn't writing anything for your phone."
            ),
        });
    }
    if let Some(l) = Link::parse(arg) {
        return set_link(&l);
    }
    let target = file_in(config::typed_path(arg).ok_or_else(|| {
        tr!(
            "Wohin? Zum Beispiel: focus unterwegs ~/Dropbox/Focus",
            "Where to? For example: focus mobile ~/Dropbox/Focus"
        )
    })?);
    let had_link = link().is_some();
    set(&target)?;
    if had_link {
        link::unsave()?;
        link::forget();
    }
    let mut msg = tr!(
        " {} Focus schreibt jetzt fürs Handy nach {}\n{}\n   {}",
        " {} Focus now writes for your phone to {}\n{}\n   {}",
        term::green("✓"),
        target.parent().unwrap_or(Path::new(".")).display(),
        places(&target),
        term::dim(trs!(
            "Am Handy eine Zeile an die Datei für Neues anhängen, etwa per Kurzbefehl; beim nächsten Aufruf hier holt Focus sie ab.",
            "On your phone, add a line to the file for new things, for example with a shortcut; Focus picks it up the next time it runs here."
        ))
    );
    msg.push_str(&format!("\n   {}", term::dim(sync_hint())));
    Ok(msg)
}

/// `focus unterwegs`: wo die Dateien liegen, bei einem Link auch, ob der letzte
/// Abgleich geklappt hat.
fn status() -> String {
    let hint = term::dim(trs!(
        "Anderer Ort: focus unterwegs <ordner> oder <link> · abschalten: focus unterwegs aus",
        "Somewhere else: focus mobile <folder> or <link> · turn off: focus mobile off"
    ));
    match path() {
        Some(p) => format!("{}\n {hint}", describe(&p)),
        None => tr!(
            " Focus schreibt noch nichts fürs Handy.\n {}",
            " Focus doesn't write anything for your phone yet.\n {}",
            term::dim(trs!(
                "Einschalten: focus unterwegs <ordner>, ein Ordner, den auch dein Handy sieht, oder ein Nextcloud- oder WebDAV-Link",
                "Turn on: focus mobile <folder>, a folder your phone can see too, or a Nextcloud or WebDAV link"
            ))
        ),
    }
}

/// Wohin Focus fürs Handy schreibt, mit beiden Dateien; bei einem Link auch, ob
/// der letzte Abgleich geklappt hat.
pub fn describe(inbox: &Path) -> String {
    if let Some(l) = link() {
        let state = match link::last_error() {
            Some(e) => term::yellow(&tr!(
                " Der letzte Abgleich ging schief: {e}",
                " The last sync failed: {e}"
            )),
            None => term::dim(trs!(
                " Focus gleicht nach jedem Aufruf im Hintergrund ab; sofort: focus unterwegs abgleichen",
                " Focus syncs in the background after every call; right now: focus mobile sync"
            )),
        };
        return tr!(
            " Fürs Handy gleicht Focus mit {} ab:\n{}\n{state}",
            " For your phone, Focus syncs with {}:\n{}\n{state}",
            l.shown(),
            link::places(&l)
        );
    }
    tr!(
        " Fürs Handy schreibt Focus nach {}:\n{}",
        " For your phone, Focus writes to {}:\n{}",
        inbox.parent().unwrap_or(Path::new(".")).display(),
        places(inbox)
    )
}

/// `focus unterwegs <link>`: Zugangsdaten erfragen, prüfen, erst dann speichern.
fn set_link(l: &Link) -> Result<String, String> {
    let login = link::ask_login(l)?;
    link::check(l, &login)?;
    link::save(l, &login)?;
    link::reset();
    let mut msg = tr!(
        " {} Focus gleicht fürs Handy jetzt mit {} ab\n{}\n   {}",
        " {} Focus now syncs with {} for your phone\n{}\n   {}",
        term::green("✓"),
        l.shown(),
        link::places(l),
        term::dim(trs!(
            "Am Handy: die Seite abrufen und eine Zeile an die Datei für Neues anhängen, etwa per Kurzbefehl. Focus gleicht nach jedem Aufruf im Hintergrund ab.",
            "On your phone: get the page and add a line to the file for new things, for example with a shortcut. Focus syncs in the background after every call."
        ))
    );
    if login.password.is_some() {
        msg.push_str(&format!(
            "\n   {}",
            term::dim(&tr!(
                "Das Passwort steht in {}, nur für dich lesbar.",
                "The password is in {}, readable only by you.",
                config::path().display()
            ))
        ));
    }
    Ok(msg)
}

/// Vor dem Laden, für `focus unterwegs abgleichen`: gleich abgleichen und sagen, was kam.
pub fn sync_now() -> String {
    let Some(l) = link() else {
        return tr!(
            " Abgleichen gibt es nur mit einem Link. Einrichten: focus unterwegs <link>",
            " Syncing only exists with a link. Set one up: focus mobile <link>"
        );
    };
    match link::sync(&l, &Login::configured()) {
        Ok(r) if r.skipped => format!(
            " {}",
            term::dim(trs!(
                "Ein Abgleich läuft gerade schon.",
                "A sync is already running."
            ))
        ),
        Ok(r) => {
            link::clear_error();
            let mut msg = tr!(
                " {} Abgeglichen mit {}",
                " {} Synced with {}",
                term::green("✓"),
                l.shown()
            );
            if r.uploaded {
                msg.push_str(trs!(", Seite hochgeladen", ", page uploaded"));
            }
            msg
        }
        Err(e) => {
            link::set_error(&e);
            format!(" {}", term::yellow(&e))
        }
    }
}

/// Nach dem Schreiben: Läuft unterwegs über einen Link, gleicht Focus im Hintergrund ab.
pub fn sync_later() {
    if link().is_some() {
        link::sync_later();
    }
}

/// Die beiden Dateien fürs Handy, je eine Zeile.
pub fn places(inbox: &Path) -> String {
    tr!(
        " Ansehen:  {}\n Neues:    {}",
        " View:     {}\n New:      {}",
        page_path(inbox).display(),
        inbox.display()
    )
}

/// Legt den Ort fest (auch aus `focus einrichten`). Den Ordner legt Focus an.
pub fn set(target: &Path) -> Result<(), String> {
    if same_file(target, &store::file_path()) {
        return Err(tr!(
            "Das ist deine Aufgabendatei selbst. Die Datei für Neues braucht einen eigenen Ort.",
            "That's your task file itself. The file for new things needs a place of its own."
        ));
    }
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(|e| crate::setup::cant_create(dir, &e))?;
    }
    config::set(config::AWAY_KEY, Some(target))
}

/// Gleich, auch wenn einer der Pfade über einen Link oder `..` geht.
pub fn same_file(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| {
        p.canonicalize().unwrap_or_else(|_| {
            match (
                p.parent().and_then(|d| d.canonicalize().ok()),
                p.file_name(),
            ) {
                (Some(d), Some(n)) => d.join(n),
                _ => p.to_path_buf(),
            }
        })
    };
    canon(a) == canon(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neu_reicht_bis_zum_dateiende() {
        let text = "# Focus · Neues\n\nEine Zeile je Aufgabe unter „Neu“ …\n\n## Neu\n- Trikots bestellen #verein\nper Kurzbefehl angehängt";
        assert_eq!(
            new_lines(text),
            vec!["- Trikots bestellen #verein", "per Kurzbefehl angehängt"]
        );
    }

    #[test]
    fn ohne_neu_zaehlt_nichts() {
        assert!(new_lines("# Focus · Neues\n\nEine Zeile je Aufgabe …\n").is_empty());
        assert!(new_lines("").is_empty());
    }

    #[test]
    fn striche_und_kaestchen_fallen_weg() {
        assert_eq!(clean("- [ ] Laufen gehen").as_deref(), Some("Laufen gehen"));
        assert_eq!(clean("* Brot").as_deref(), Some("Brot"));
        assert_eq!(clean("+ Brot morgen").as_deref(), Some("Brot morgen"));
        assert_eq!(clean("-"), None);
        assert_eq!(clean("+49 anrufen").as_deref(), Some("+49 anrufen"));
        assert_eq!(clean("Einfach so").as_deref(), Some("Einfach so"));
    }

    #[test]
    fn was_zwischendurch_dazukam_bleibt_unter_neu_stehen() {
        let dir = std::env::temp_dir().join(format!("focus-unterwegs-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(file_name());
        // Abgeholt wurde „A“; während Focus lief, kam am Handy „B“ dazu.
        fs::write(&file, "# Focus unterwegs\n\n## Neu\n\n- A\n- B\n").unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
        let store = Store::parse("## Offen\n- [ ] A\n", dir.join("Focus.md"), today);
        assert!(write(&store, &file, &["- A".to_string()]).unwrap());
        let text = fs::read_to_string(&file).unwrap();
        assert_eq!(new_lines(&text), vec!["- B"]);
        let page = fs::read_to_string(dir.join(PAGE_NAME)).unwrap();
        assert!(page.contains("<span class=\"nr\">1</span><div><span class=\"t\">A</span>"));
        // „B“ ist noch nicht abgeholt; die Seite sagt das.
        assert!(page.contains("<span class=\"t\">- B</span>"));
        // Ein zweites Schreiben ohne Änderung lässt beide Dateien in Ruhe.
        assert!(!write(&store, &file, &[]).unwrap());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ein_ordner_bekommt_den_dateinamen() {
        assert_eq!(
            file_in(PathBuf::from("/nirgends/Focus")),
            PathBuf::from("/nirgends/Focus/Focus-neu.md")
        );
        assert_eq!(
            file_in(PathBuf::from("/nirgends/Liste.md")),
            PathBuf::from("/nirgends/Liste.md")
        );
    }

    #[test]
    fn die_uhrzeit_allein_ist_keine_aenderung() {
        let a = "# x\n\nStand: Freitag 27.11., 06:10\n\n## Neu\n";
        let b = "# x\n\nStand: Freitag 27.11., 07:45\n\n## Neu\n";
        let c = "# x\n\nStand: Samstag 28.11., 06:10\n\n## Neu\n";
        assert_eq!(without_stand(a), without_stand(b));
        assert_ne!(without_stand(a), without_stand(c));
        let a = "<p class=\"stand\">Stand: Freitag 27.11., 06:10</p>";
        let b = "<p class=\"stand\">Stand: Freitag 27.11., 07:45</p>";
        assert_eq!(without_stand(a), without_stand(b));
        assert_eq!(
            without_stand(a),
            "<p class=\"stand\">Stand: Freitag 27.11.</p>"
        );
    }

    #[test]
    fn die_seite_liegt_neben_der_datei_fuer_neues() {
        assert_eq!(
            page_path(Path::new("/nirgends/Focus/Focus-neu.md")),
            PathBuf::from("/nirgends/Focus/Focus.html")
        );
    }

    #[test]
    fn die_datei_fuer_neues_hat_nur_neu() {
        let text = render_inbox(&["- Milch".to_string()]);
        assert!(text.ends_with("## Neu\n- Milch\n"), "{text}");
        assert_eq!(new_lines(&text), vec!["- Milch"]);
        assert!(text.contains("Focus.html"));
    }

    #[test]
    fn die_seite_maskiert_und_verlinkt() {
        assert_eq!(
            people("Brot <Vollkorn> & @anna"),
            "Brot &lt;Vollkorn&gt; &amp; <span class=\"cyan\">@anna</span>"
        );
        assert_eq!(
            linked("Wiki: https://wiki.example.org/a?b=1&c=2"),
            "Wiki: <a href=\"https://wiki.example.org/a?b=1&amp;c=2\">https://wiki.example.org/a?b=1&amp;c=2</a>"
        );
    }
}
