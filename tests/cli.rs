//! The finished program, called from outside: with its own file and a fixed day.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let dir = std::env::temp_dir().join(format!("focus-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Sandbox { dir }
    }

    fn file(&self) -> PathBuf {
        self.dir.join("Focus.md")
    }

    fn run_on(&self, day: &str, args: &[&str]) -> Output {
        self.command(day, args)
            .env("FOCUS_DATEI", self.file())
            .output()
            .unwrap()
    }

    /// Without a practice file, with its own home and its own settings: like the real thing.
    fn run_at_home(&self, args: &[&str]) -> Output {
        self.command("2026-11-26", args)
            .env_remove("FOCUS_DATEI")
            .env("HOME", self.dir.join("home"))
            .output()
            .unwrap()
    }

    fn command(&self, day: &str, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_focus"));
        c.args(args)
            .env("FOCUS_HEUTE", day)
            .env("FOCUS_SPRACHE", "de")
            .env("FOCUS_EINSTELLUNGEN", self.dir.join("einstellungen"))
            .env_remove("FOCUS_UNTERWEGS")
            // Sync with a link right in the call, not in the background.
            .env("FOCUS_ABGLEICH", "sofort")
            .env_remove("XDG_CONFIG_HOME")
            .env("NO_COLOR", "1")
            .env("COLUMNS", "80");
        c
    }

    /// Like `ok`, but in another language.
    fn ok_lang(&self, lang: &str, args: &[&str]) -> String {
        let out = self
            .command("2026-11-26", args)
            .env("FOCUS_DATEI", self.file())
            .env("FOCUS_SPRACHE", lang)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "focus {args:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// As with a real installation: own home, language not set.
    fn ok_fresh(&self, args: &[&str]) -> String {
        let out = self
            .command("2026-11-26", args)
            .env_remove("FOCUS_DATEI")
            .env_remove("FOCUS_SPRACHE")
            .env("HOME", self.dir.join("home"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "focus {args:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn ok_at_home(&self, args: &[&str]) -> String {
        let out = self.run_at_home(args);
        assert!(
            out.status.success(),
            "focus {args:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// The file for new tasks from the phone.
    fn away(&self) -> PathBuf {
        self.dir.join("icloud").join("Focus-neu.md")
    }

    /// The page for viewing on the phone, next to the file for new tasks.
    fn page(&self) -> PathBuf {
        self.dir.join("icloud").join("Focus.html")
    }

    /// With a practice file and an explicitly set mobile file.
    fn ok_away(&self, args: &[&str]) -> String {
        let out = self
            .command("2026-11-26", args)
            .env("FOCUS_DATEI", self.file())
            .env("FOCUS_UNTERWEGS", self.away())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "focus {args:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        self.ok_on("2026-11-26", args)
    }

    fn ok_on(&self, day: &str, args: &[&str]) -> String {
        let out = self.run_on(day, args);
        assert!(
            out.status.success(),
            "focus {args:?} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn fails(&self, args: &[&str]) -> String {
        let out = self.run_on("2026-11-26", args);
        assert!(!out.status.success(), "focus {args:?} should have failed");
        String::from_utf8(out.stderr).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn without_tasks_focus_explains_the_first_step() {
    let s = Sandbox::new("leer");
    let out = s.ok(&[]);
    assert!(out.contains("Donnerstag, 26. November"));
    assert!(out.contains("focus + Präsentation vorbereiten #arbeit morgen"));
}

#[test]
fn adding_recognizes_topic_person_and_date() {
    let s = Sandbox::new("plus");
    let out = s.ok(&["+", "Urlaub", "abstimmen", "@anna", "#familie", "morgen"]);
    assert!(
        out.contains(
            "Aufgabe 1: Urlaub abstimmen @anna · #familie · fällig morgen (Freitag 27.11.)"
        )
    );
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(task_file.contains(
        "- [ ] Urlaub abstimmen @anna #familie  [Nr. 1 · fällig 27.11.2026 · seit 26.11.2026]"
    ));
}

#[test]
fn today_has_at_most_three_places() {
    let s = Sandbox::new("heute");
    for t in ["A", "B", "C", "D"] {
        s.ok(&["+", t]);
    }
    s.ok(&["heute", "1", "2", "3"]);
    let err = s.fails(&["heute", "4"]);
    assert!(err.contains("focus heute 4 statt <Nr>"));
    let out = s.ok(&["heute", "4", "statt", "2"]);
    assert!(out.contains("Aufgabe 2 ist wieder von heute herunter."));
    assert!(out.contains("0 von 3 erledigt"));
}

#[test]
fn a_done_number_stays_reserved_for_14_days() {
    let s = Sandbox::new("nummern");
    s.ok(&["+", "Erste"]);
    s.ok(&["+", "Zweite"]);
    s.ok(&["fertig", "1"]);
    assert!(s.ok(&["+", "Dritte"]).contains("Aufgabe 3:"));
    assert!(
        s.ok_on("2026-11-27", &["+", "Vierte"])
            .contains("Aufgabe 4:")
    );
    assert!(s.ok_on("2026-11-27", &["archiv"]).contains("Erste"));
    // After 14 days it's gone for good, and the number is free again.
    assert!(
        s.ok_on("2026-12-11", &["+", "Fünfte"])
            .contains("Aufgabe 1:")
    );
    assert!(!s.ok_on("2026-12-11", &["archiv"]).contains("Erste"));
}

#[test]
fn there_are_no_four_important_topics() {
    let s = Sandbox::new("themen");
    for t in ["A #eins", "B #zwei", "C #drei", "D #vier"] {
        s.ok(&["+", t]);
    }
    let err = s.fails(&["themen", "ordnen", "1", "2", "3", "4"]);
    assert!(err.contains("Höchstens 3 Themen"));
    // Numbers only, alphabetical: 1 Drei, 2 Eins, 3 Vier, 4 Zwei.
    let err = s.fails(&["themen", "ordnen", "vier", "1"]);
    assert!(err.contains("„vier“ ist keine"), "{err}");
    let out = s.ok(&["themen", "ordnen", "3", "2"]);
    assert!(out.contains("Wichtig sind jetzt: Eins, Vier"), "{out}");
    assert!(out.contains("Über der Linie ist noch Platz für ein Thema."));
    // No numbers under “topics” any more: the important ones have no order.
    assert!(!out.contains(" 1  #"), "{out}");
}

#[test]
fn topic_order_shows_everything_and_swaps_with_instead() {
    let s = Sandbox::new("themen-tauschen");
    for t in ["A #eins", "B #zwei", "C #drei", "D #vier", "E #eins"] {
        s.ok(&["+", t]);
    }
    // Without a terminal: the whole list with numbers, open tasks and
    // which are important, plus how to order and swap.
    let out = s.ok(&["themen", "ordnen"]);
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} missing:\n{out}"));
    assert!(out.contains("3 von 3 wichtig"), "{out}");
    assert!(at(" 1  #drei") < at(" 2  #eins"));
    assert!(at(" 2  #eins") < at(" 3  #vier"));
    let line_of = |w: &str| {
        out.lines()
            .find(|l| l.contains(w))
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };
    assert_eq!(line_of("#eins"), "2 #eins 2 offen wichtig");
    assert_eq!(line_of("#vier"), "3 #vier 1 offen");
    assert!(out.contains("focus themen ordnen 1 2 4"), "{out}");
    assert!(out.contains("focus themen ordnen 3 statt 1"), "{out}");

    let out = s.ok(&["themen", "ordnen", "3", "statt", "4"]);
    assert!(
        out.contains("Vier ist jetzt wichtig, Zwei nicht mehr."),
        "{out}"
    );
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(
        task_file.contains("## Themen\n- Drei\n- Eins\n- Vier\n---\n- Zwei\n"),
        "{task_file}"
    );
    assert!(
        s.fails(&["themen", "ordnen", "2", "statt", "3"])
            .contains("Eins ist schon wichtig")
    );
    let en = s.ok_lang("en", &["topics", "order", "4", "instead", "3"]);
    assert!(
        en.contains("Zwei is important now, Vier no longer."),
        "{en}"
    );
}

#[test]
fn delegated_task_shows_up_at_the_person() {
    let s = Sandbox::new("personen");
    s.ok(&["+", "Fotos", "schicken"]);
    s.ok(&["+", "Ausflug", "klären", "@anna"]);
    s.ok(&["abgeben", "1", "@anna"]);
    let p = s.ok(&["@anna"]);
    assert!(p.contains("Ausflug klären @anna"));
    assert!(p.contains("WARTE AUF @anna"));
    assert!(p.contains("Fotos schicken"));
    let all = s.ok(&["personen"]);
    assert!(all.contains("@anna               1            1"), "{all}");
}

#[test]
fn a_new_day_brings_a_suggestion() {
    let s = Sandbox::new("vorschlag");
    s.ok(&["+", "Bericht", "#arbeit", "morgen"]);
    s.ok(&["+", "Keller", "#haus"]);
    s.ok(&["+", "Laufen", "#sport"]);
    s.ok(&["+", "Nachbar", "#garten"]);
    s.ok(&["+", "Vereinskram", "#verein"]);
    let out = s.ok_on("2026-11-27", &[]);
    assert!(out.contains("Vorschlag von Focus"));
    assert!(out.contains("1 ▶ Bericht"), "{out}");
    // #verein is the fourth topic and therefore unimportant: never suggested.
    assert!(!out.contains("Vereinskram"));
}

#[test]
fn unknown_commands_help() {
    let s = Sandbox::new("unbekannt");
    let err = s.fails(&["kaufen", "Milch"]);
    assert!(err.contains("focus hilfe"));
    assert!(err.contains("focus + kaufen Milch"));
}

#[test]
fn the_four_quadrants_fit_into_80_columns() {
    let s = Sandbox::new("matrix");
    s.ok(&[
        "+", "Eine", "ziemlich", "lange", "Aufgabe", "mit", "viel", "Text", "#arbeit", "morgen",
    ]);
    s.ok(&["+", "Keller", "ausmisten"]);
    let out = s.ok(&["alles"]);
    assert!(out.contains("TUN"));
    assert!(out.contains("STREICHEN?"));
    for line in out.lines() {
        assert!(unicode_width(line) <= 80, "too wide: {line}");
    }
    s.ok(&["+", "Fotos", "schicken"]);
    s.ok(&["abgeben", "3", "@anna"]);
    let out = s.ok(&["alles"]);
    for line in out.lines() {
        assert!(unicode_width(line) <= 80, "too wide: {line}");
    }
    // Inside the box all lines are equally wide, otherwise the right edge jumps.
    let box_widths: Vec<usize> = out
        .lines()
        .filter(|l| l.contains('│') || l.contains('┌'))
        .map(unicode_width)
        .collect();
    assert!(box_widths.windows(2).all(|w| w[0] == w[1]), "{out}");
}

fn unicode_width(s: &str) -> usize {
    s.chars().count()
}

#[test]
fn uninstall_without_terminal_changes_nothing() {
    let s = Sandbox::new("deinstallieren");
    let err = s.fails(&["deinstallieren"]);
    assert!(err.contains("Terminalfenster"));
    // No empty task file created either.
    assert!(!s.file().exists());
}

#[test]
fn a_topic_shows_open_delegated_and_done_tasks() {
    let s = Sandbox::new("thema");
    s.ok(&["+", "Präsentation", "#arbeit", "morgen"]);
    s.ok(&["+", "Vertrag", "prüfen", "#arbeit"]);
    s.ok(&["+", "Rechnung", "#arbeit"]);
    s.ok(&["+", "Keller", "#haus"]);
    s.ok(&["abgeben", "2", "@tom"]);
    s.ok(&["fertig", "3"]);
    let out = s.ok(&["#arbeit"]);
    assert!(out.contains("#arbeit   wichtig"), "{out}");
    assert!(out.contains("Präsentation"));
    assert!(out.contains("LIEGT BEI ANDEREN"));
    assert!(out.contains("bei @tom"));
    assert!(out.contains("erledigt: Rechnung"));
    assert!(!out.contains("Keller"));
}

#[test]
fn waiting_shows_the_oldest_first() {
    let s = Sandbox::new("warten");
    assert!(s.ok(&["warten"]).contains("auf niemanden"));
    s.ok_on("2026-11-10", &["+", "Alt"]);
    s.ok_on("2026-11-10", &["abgeben", "1", "@tom"]);
    s.ok(&["+", "Neu"]);
    s.ok(&["abgeben", "2", "@anna"]);
    let out = s.ok(&["warten"]);
    let old = out.find("Alt").unwrap();
    let inbox = out.find("Neu").unwrap();
    assert!(old < inbox, "{out}");
    assert!(out.contains("seit 16 Tagen"));
    assert!(out.contains("nachhaken"));

    // With a due date, it comes before the person.
    s.ok(&["ändern", "2", "morgen"]);
    let out = s.ok(&["warten"]);
    assert!(out.contains("fällig morgen · bei @anna"), "{out}");
    assert!(
        s.ok_lang("en", &["waiting"])
            .contains("due tomorrow · with @anna")
    );
}

#[test]
fn checked_off_by_accident_comes_back() {
    let s = Sandbox::new("zurueck");
    s.ok(&["+", "Präsentation"]);
    s.ok(&["heute", "1"]);
    assert!(s.ok(&["fertig", "1"]).contains("Erledigt: Präsentation"));
    assert!(s.ok(&["zurück", "1"]).contains("wieder auf heute"));
    assert!(s.ok(&[]).contains("1 ▶ Präsentation"));
}

#[test]
fn overdue_shows_up_in_review_the_next_day() {
    let s = Sandbox::new("ueberfaellig");
    // No topic, so unimportant: Focus doesn't suggest it for today in the morning.
    s.ok(&["+", "Steuer", "heute"]);
    s.ok(&["später", "1"]);
    assert!(s.ok(&["aufräumen"]).contains("Nichts aufzuräumen"));
    let out = s.ok_on("2026-11-27", &["aufräumen"]);
    assert!(out.contains("Steuer"), "{out}");
    assert!(out.contains("seit gestern fällig"));
    assert!(s.ok_on("2026-11-27", &[]).contains("1 überfällig"));
}

#[test]
fn tasks_from_the_phone_are_picked_up_and_the_state_written() {
    let s = Sandbox::new("unterwegs");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    s.ok_away(&["+", "Präsentation", "vorbereiten", "#arbeit", "morgen"]);
    s.ok_away(&["+", "Vertrag", "prüfen", "@tom", "#arbeit"]);
    s.ok_away(&["abgeben", "2", "@tom"]);

    // The page for viewing, with a date instead of “tomorrow”: on the phone it
    // may be read later.
    let page = fs::read_to_string(s.page()).unwrap();
    assert!(page.starts_with("<!doctype html>"));
    assert!(page.contains("<p class=\"stand\">Stand: Donnerstag 26.11., "));
    // “Due soon” is grouped by topic like “Open”: the topic as heading.
    let soon = &page[page.find("Bald fällig").unwrap()..];
    assert!(
        soon.starts_with(
            "Bald fällig</h2>\n<h3>Arbeit <span class=\"yellow\">· wichtig</span></h3>"
        ),
        "{page}"
    );
    assert!(page.contains(
        "<span class=\"nr\">1</span><div><span class=\"t\">Präsentation vorbereiten</span><span class=\"meta\"><span class=\"yellow\">fällig Freitag 27.11.</span></span>"
    ), "{page}");
    assert!(page.contains("<span class=\"t\">Vertrag prüfen <span class=\"cyan\">@tom</span></span><span class=\"meta\">bei Tom seit 26.11.</span>"));
    assert!(page.find("Warte auf").unwrap() > page.find("Bald fällig").unwrap());
    assert!(
        !page.contains("<script"),
        "ohne Skript, damit auch eine Vorschau sie zeigt"
    );

    // The file for new tasks only has “New”, at the very bottom, so appended lines
    // land there by themselves.
    let inbox = fs::read_to_string(s.away()).unwrap();
    assert!(
        inbox.ends_with("## Neu\n"),
        "“Neu” belongs at the end:\n{inbox}"
    );
    assert!(!inbox.contains("Präsentation"));
    assert!(inbox.contains("Focus.html"));

    // On the phone: two lines, one of them without a dash, and an empty dash –
    // appended the way a shortcut would.
    let mut from_phone = inbox.clone();
    from_phone.push_str("- Trikots bestellen #verein Samstag\nIdee für den Talentpfad\n-\n");
    fs::write(s.away(), from_phone).unwrap();

    let out = s.ok_away(&[]);
    assert!(out.contains("Von unterwegs:"));
    assert!(
        out.contains("Aufgabe 3: Trikots bestellen · #verein · fällig übermorgen (Samstag 28.11.)")
    );
    assert!(out.contains("Aufgabe 4: Idee für den Talentpfad"));

    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(task_file.contains("Trikots bestellen #verein"));
    assert!(task_file.contains("Idee für den Talentpfad"));

    assert_eq!(
        fs::read_to_string(s.away()).unwrap(),
        inbox,
        "“Neu” should be empty again"
    );
    let page = fs::read_to_string(s.page()).unwrap();
    assert!(
        page.contains("<h3>Verein <span class=\"yellow\">· wichtig</span></h3>"),
        "{page}"
    );
    assert!(page.contains("<span class=\"t\">Trikots bestellen</span><span class=\"meta\"><span class=\"yellow\">fällig Samstag 28.11.</span>"), "{page}");

    // A second call creates nothing twice.
    let out = s.ok_away(&[]);
    assert!(!out.contains("Von unterwegs:"));
    assert_eq!(fs::read_to_string(s.file()).unwrap(), task_file);
}

#[test]
fn without_changes_the_mobile_file_stays_untouched() {
    let s = Sandbox::new("unterwegs-ruhe");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    s.ok_away(&["+", "Brot", "kaufen"]);
    // A different time alone is no reason to write.
    let old: String = fs::read_to_string(s.page())
        .unwrap()
        .lines()
        .map(|l| {
            if l.starts_with("<p class=\"stand\">") {
                "<p class=\"stand\">Stand: Donnerstag 26.11., 00:00</p>".to_string()
            } else {
                l.to_string()
            }
        })
        .map(|l| l + "\n")
        .collect();
    fs::write(s.page(), &old).unwrap();
    let inbox = fs::read_to_string(s.away()).unwrap();
    s.ok_away(&["alles"]);
    assert_eq!(fs::read_to_string(s.page()).unwrap(), old);
    assert_eq!(fs::read_to_string(s.away()).unwrap(), inbox);
}

#[test]
fn a_practice_file_never_writes_to_the_real_mobile_file() {
    let s = Sandbox::new("unterwegs-spiel");
    let real = s.dir.join("echt").join("Focus-neu.md");
    fs::write(
        s.dir.join("einstellungen"),
        format!("unterwegs = {}\n", real.display()),
    )
    .unwrap();
    s.ok(&["+", "Spielzeug"]);
    assert!(!real.exists());
    assert!(!real.parent().unwrap().exists());
}

#[test]
fn a_missing_folder_is_reported_not_created() {
    let s = Sandbox::new("unterwegs-weg");
    let out = s.ok_away(&["+", "Brot"]);
    assert!(out.contains("Den Ordner für unterwegs gibt es nicht mehr"));
    assert!(!s.dir.join("icloud").exists());
}

#[test]
fn an_icloud_file_not_downloaded_is_not_overwritten() {
    let s = Sandbox::new("unterwegs-icloud");
    let dir = s.dir.join("icloud");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".Focus-neu.md.icloud"), "Platzhalter").unwrap();
    let out = s.ok_away(&["+", "Brot"]);
    assert!(out.contains("noch nicht aus iCloud geladen"));
    assert!(!s.away().exists());
    assert!(!s.page().exists());
}

#[test]
fn the_mobile_file_is_turned_on_and_off() {
    let s = Sandbox::new("unterwegs-befehl");
    fs::create_dir_all(s.dir.join("home").join("Documents")).unwrap();
    s.ok_at_home(&["+", "Brot", "kaufen"]);
    let folder = s.dir.join("home").join("iCloud").join("Focus");
    let out = s.ok_at_home(&["unterwegs", folder.to_str().unwrap()]);
    assert!(
        out.contains("Focus schreibt jetzt fürs Handy nach"),
        "{out}"
    );
    assert!(out.contains("Focus.html"), "{out}");
    assert!(out.contains("Focus-neu.md"), "{out}");
    assert!(
        fs::read_to_string(folder.join("Focus.html"))
            .unwrap()
            .contains("<span class=\"t\">Brot kaufen</span>")
    );
    assert!(
        fs::read_to_string(folder.join("Focus-neu.md"))
            .unwrap()
            .ends_with("## Neu\n")
    );
    let settings = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(settings.contains("unterwegs = ~/iCloud/Focus/Focus-neu.md"));

    let out = s.ok_at_home(&["unterwegs"]);
    assert!(out.contains("Ansehen:") && out.contains("Neues:"), "{out}");
    assert!(s.ok_at_home(&["hilfe"]).contains("Fürs Handy:"));

    let out = s.ok_at_home(&["unterwegs", "aus"]);
    assert!(out.contains("Focus schreibt nichts mehr fürs Handy"));
    assert!(!s.dir.join("einstellungen").exists());
    assert!(
        s.ok_at_home(&["unterwegs"])
            .contains("Focus schreibt noch nichts fürs Handy")
    );
}

#[test]
fn the_mobile_file_cannot_be_the_task_file() {
    let s = Sandbox::new("unterwegs-gleich");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    s.ok_at_home(&["+", "Brot"]);
    let out = s.run_at_home(&["unterwegs", docs.join("Focus.md").to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Das ist deine Aufgabendatei selbst"));
}

#[test]
fn the_task_file_moves_and_focus_finds_it_again() {
    let s = Sandbox::new("verschieben");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    s.ok_at_home(&["+", "Brot", "kaufen"]);
    assert!(docs.join("Focus.md").exists());

    let target = s.dir.join("home").join("Planung");
    let out = s.ok_at_home(&["datei", "verschieben", target.to_str().unwrap()]);
    assert!(out.contains("Deine Aufgaben liegen jetzt in"));
    assert!(!docs.join("Focus.md").exists());
    assert!(target.join("Focus.md").exists());
    let settings = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(settings.contains("datei = ~/Planung/Focus.md"));

    let out = s.ok_at_home(&["alles"]);
    assert!(out.contains("Brot kaufen"));
    assert!(
        !docs.join("Focus.md").exists(),
        "der alte Ort darf nicht wieder entstehen"
    );
    assert!(s.ok_at_home(&["hilfe"]).contains("Planung/Focus.md"));

    // Back to the default location: the setting disappears again.
    s.ok_at_home(&["datei", "verschieben", docs.to_str().unwrap()]);
    assert!(docs.join("Focus.md").exists());
    assert!(!s.dir.join("einstellungen").exists());
}

#[test]
fn moving_never_overwrites_an_existing_file() {
    let s = Sandbox::new("verschieben-belegt");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    s.ok_at_home(&["+", "Brot"]);
    let target = s.dir.join("anderswo");
    fs::create_dir_all(&target).unwrap();
    fs::write(target.join("Focus.md"), "## Offen\n- Fremd\n").unwrap();

    let out = s.run_at_home(&["datei", "verschieben", target.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Die überschreibe ich nicht"));
    assert_eq!(
        fs::read_to_string(target.join("Focus.md")).unwrap(),
        "## Offen\n- Fremd\n"
    );
    assert!(docs.join("Focus.md").exists());
    assert!(!s.dir.join("einstellungen").exists());
}

#[test]
fn nothing_is_moved_with_a_practice_file() {
    let s = Sandbox::new("verschieben-spiel");
    let err = s.fails(&["datei", "verschieben", "/tmp/irgendwo"]);
    assert!(err.contains("Spieldatei"));
}

#[test]
fn none_means_no_topic_everywhere() {
    let s = Sandbox::new("ohne");
    s.ok(&["+", "Bericht", "#arbeit"]);
    s.ok(&["+", "Mama", "anrufen"]);
    s.ok(&["+", "Idee", "#ohne"]);

    let out = s.ok(&["#ohne"]);
    assert!(out.contains("#ohne"));
    assert!(out.contains("Mama anrufen"));
    assert!(out.contains("Idee"));
    assert!(!out.contains("Bericht"));

    // Give it a topic: the task is no longer under #ohne.
    s.ok(&["ändern", "2", "#arbeit"]);
    assert!(!s.ok(&["#ohne"]).contains("Mama anrufen"));
    // #ohne removes the topic again.
    s.ok(&["ändern", "1", "#ohne"]);
    assert!(s.ok(&["#ohne"]).contains("Bericht"));

    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(
        !task_file.to_lowercase().contains("ohne"),
        "“ohne” must not end up in the file:\n{task_file}"
    );
    assert!(s.ok(&["themen"]).contains("#ohne"));
    assert!(
        s.fails(&["themen", "umbenennen", "arbeit", "ohne"])
            .contains("„Ohne“ ist vergeben")
    );
    assert!(s.fails(&["+", "#ohne"]).contains("Da fehlt noch"));
}

#[test]
fn none_in_a_hand_edited_file_is_no_topic() {
    let s = Sandbox::new("ohne-von-hand");
    fs::write(
        s.file(),
        "## Themen\n1. Ohne\n2. Arbeit\n---\n\n## Offen\n- [ ] Brot #ohne\n- [ ] Bericht #arbeit\n",
    )
    .unwrap();
    let out = s.ok(&["#ohne"]);
    assert!(out.contains("Brot"));
    assert!(!out.contains("Bericht"));
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(!task_file.contains("#ohne"));
    assert!(!task_file.contains("1. Ohne"));
    assert!(task_file.contains("## Themen\n- Arbeit"));
}

#[test]
fn none_without_tasks_without_topic() {
    let s = Sandbox::new("ohne-leer");
    s.ok(&["+", "Bericht", "#arbeit"]);
    assert!(
        s.ok(&["#ohne"])
            .contains("Alle offenen Aufgaben haben ein Thema.")
    );
}

#[test]
fn the_manual_shows_the_matching_section() {
    let s = Sandbox::new("anleitung");
    let out = s.ok(&["anleitung", "aufraeumen"]);
    assert!(out.contains("Einmal pro Woche: aufräumen"));
    assert!(out.contains("focus aufräumen"));
    assert!(!out.contains("```"));
    assert!(!out.contains("ALLE BEFEHLE"));
    // Reading doesn't create a task file.
    assert!(!s.file().exists());

    let out = s.ok(&["anleitung", "gibtsnicht"]);
    assert!(out.contains("Zu „gibtsnicht“ steht nichts in der Anleitung"));
    assert!(out.contains("Typische Situationen"));

    let all = s.ok(&["anleitung"]);
    assert!(all.contains("ALLE BEFEHLE"));
    assert!(all.contains("LIZENZ"));
}

#[test]
fn notes_are_added_edited_deleted_and_shown() {
    let s = Sandbox::new("notizen");
    s.ok(&["+", "Website-Relaunch", "#arbeit", "12.12."]);
    s.ok(&["+", "Mama", "anrufen"]);

    let out = s.ok(&["notiz", "1", "Figma:", "https://figma.com/file/abc"]);
    assert!(out.contains("Notiz 1.1: Figma: https://figma.com/file/abc"));
    s.ok(&["notiz", "1", "Ansprechpartner", "Max"]);
    s.ok(&["notiz", "2", "Nummer", "steht", "im", "Handy"]);

    let out = s.ok(&["notiz", "1.2", "Ansprechpartnerin", "Lisa"]);
    assert!(out.contains("Notiz 1.2 geändert: Ansprechpartnerin Lisa"));
    assert!(out.contains("vorher: Ansprechpartner Max"));

    let detail = s.ok(&["1"]);
    assert!(detail.contains("Website-Relaunch"));
    assert!(detail.contains("1.1  Figma: https://figma.com/file/abc"));
    assert!(detail.contains("1.2  Ansprechpartnerin Lisa"));

    // In lists only a marker, not the note itself.
    let all = s.ok(&["#arbeit"]);
    assert!(all.contains("Website-Relaunch ↗"));
    assert!(!all.contains("figma"));
    assert!(s.ok(&["#ohne"]).contains("Mama anrufen ✎"));

    // In the file indented below the task.
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(task_file.contains(
        "#arbeit  [Nr. 1 · fällig 12.12.2026 · seit 26.11.2026]\n  Figma: https://figma.com/file/abc\n  Ansprechpartnerin Lisa\n"
    ));

    let out = s.ok(&["notiz", "1.1", "löschen"]);
    assert!(out.contains("Notiz 1.1 gelöscht: Figma: https://figma.com/file/abc"));
    assert!(out.contains("Zurückholen: focus notiz 1 Figma: https://figma.com/file/abc"));
    assert!(s.ok(&["1"]).contains("1.1  Ansprechpartnerin Lisa"));

    assert!(s.fails(&["notiz", "1.5", "x"]).contains("nur eine Notiz"));
    assert!(
        s.fails(&["notiz", "9", "x"])
            .contains("Eine offene Aufgabe 9 gibt es nicht")
    );
    assert!(
        s.fails(&["notiz", "#gibtsnicht", "x"])
            .contains("kenne ich nicht")
    );
}

#[test]
fn notes_stay_when_editing_archiving_and_repeating() {
    let s = Sandbox::new("notizen-bleiben");
    s.ok(&["+", "Wochenplan", "#arbeit", "jeden", "freitag"]);
    s.ok(&["notiz", "1", "Vorlage", "https://docs.example.org/plan"]);
    s.ok(&["ändern", "1", "Wochenplan", "schreiben"]);
    s.ok(&["heute", "1"]);
    assert!(
        s.ok(&["1"])
            .contains("1.1  Vorlage https://docs.example.org/plan")
    );

    // Checking off brings the next repeat with the same note.
    let out = s.ok(&["fertig", "1"]);
    assert!(out.contains("Nächstes Mal: Aufgabe"));
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert_eq!(
        task_file
            .matches("  Vorlage https://docs.example.org/plan")
            .count(),
        2
    );
}

#[test]
fn indented_lines_written_by_hand_become_notes() {
    let s = Sandbox::new("notizen-von-hand");
    fs::write(
        s.file(),
        "## Themen\n1. Arbeit\n   Wiki: https://wiki.example.org\n---\n\n## Offen\n- [ ] Bericht #arbeit\n  Gliederung steht im Wiki\n  - Kapitel 3 fehlt\n  - [ ] Unteraufgabe bleibt eine Aufgabe\n",
    )
    .unwrap();
    let detail = s.ok(&["1"]);
    assert!(detail.contains("1.1  Gliederung steht im Wiki"));
    assert!(detail.contains("1.2  - Kapitel 3 fehlt"));
    assert!(s.ok(&["2"]).contains("Unteraufgabe bleibt eine Aufgabe"));
    let topic = s.ok(&["#arbeit"]);
    assert!(topic.contains("NOTIZEN"));
    assert!(topic.contains("#arbeit.1  Wiki: https://wiki.example.org"));
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(
        !task_file.contains("## Notizen"),
        "nothing may move to “Notizen”:\n{task_file}"
    );
    assert!(task_file.contains("- Arbeit\n  Wiki: https://wiki.example.org\n"));
}

#[test]
fn topics_with_notes_stay_and_move_along_when_renamed() {
    let s = Sandbox::new("notizen-themen");
    s.ok(&["+", "A", "#eins"]);
    s.ok(&["+", "B", "#zwei"]);
    s.ok(&["+", "C", "#drei"]);
    s.ok(&["+", "D", "#vier"]);
    // “Vier” is below the line; with a note it stays, even without tasks.
    s.ok(&["notiz", "#vier", "Idee", "für", "später"]);
    s.ok(&["streichen", "4"]);
    assert!(s.ok(&["themen"]).contains("#vier"));

    s.ok(&["themen", "umbenennen", "vier", "garten"]);
    assert!(
        s.ok(&["notiz", "#garten"])
            .contains("#garten.1  Idee für später")
    );
    s.ok(&["notiz", "#garten.1", "löschen"]);
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(!task_file.contains("Idee für später"));
}

#[test]
fn links_are_opened() {
    let s = Sandbox::new("oeffnen");
    s.ok(&["+", "Artikel", "lesen", "https://example.org/artikel"]);
    s.ok(&[
        "notiz",
        "1",
        "Kommentare:",
        "https://example.org/kommentare",
    ]);
    s.ok(&["notiz", "1", "ohne", "Link"]);
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_focus"))
            .args(args)
            .env("FOCUS_DATEI", s.file())
            .env("FOCUS_HEUTE", "2026-11-26")
            .env("FOCUS_SPRACHE", "de")
            .env("FOCUS_EINSTELLUNGEN", s.dir.join("einstellungen"))
            .env("FOCUS_BROWSER", "echo")
            .env("NO_COLOR", "1")
            .output()
            .unwrap()
    };
    let out = run(&["öffnen", "1.1"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("https://example.org/kommentare"));
    let out = run(&["öffnen", "1.2"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("In Notiz 1.2 steht kein Link"));
    // Two links, no terminal to ask in: Focus names both.
    let out = run(&["öffnen", "1"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("2 Links"));
    assert!(err.contains("https://example.org/artikel"));
}

#[test]
fn notes_are_in_the_mobile_file() {
    let s = Sandbox::new("notizen-unterwegs");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    s.ok_away(&["+", "Bericht", "#arbeit"]);
    s.ok_away(&["notiz", "1", "Gliederung", "im", "Wiki"]);
    s.ok_away(&["notiz", "#arbeit", "Wiki:", "https://wiki.example.org"]);
    let page = fs::read_to_string(s.page()).unwrap();
    assert!(
        page.contains(
            "<span class=\"t\">Bericht</span><span class=\"note\">Gliederung im Wiki</span>"
        ),
        "{page}"
    );
    assert!(page.contains(
        "<h3>Arbeit <span class=\"yellow\">· wichtig</span></h3>\n<p class=\"topic-note\">Wiki: <a href=\"https://wiki.example.org\">https://wiki.example.org</a></p>"
    ), "{page}");
}

#[test]
fn search_also_finds_in_notes_and_the_archive() {
    let s = Sandbox::new("suche");
    s.ok(&["+", "Angebot", "prüfen", "#arbeit"]);
    s.ok(&["+", "Keller", "ausmisten"]);
    s.ok(&["notiz", "2", "Schlüssel", "liegt", "bei", "Oma"]);
    s.ok(&["+", "Pflanzen", "gießen"]);
    s.ok(&["fertig", "3"]);
    let out = s.ok(&["suche", "pruefen"]);
    assert!(out.contains("1 · Angebot prüfen"), "{out}");
    assert!(!out.contains("Keller"), "{out}");
    assert!(
        s.ok(&["suche", "schlüssel", "oma"])
            .contains("2 · Keller ausmisten")
    );
    assert!(s.ok(&["suche", "arbeit"]).contains("Angebot"));
    let out = s.ok(&["suche", "pflanzen"]);
    assert!(
        out.contains("IM ARCHIV") && out.contains("✓ Pflanzen gießen"),
        "{out}"
    );
    assert!(s.ok(&["suche", "xyz"]).contains("finde ich nichts"));
}

#[test]
fn files_from_when_focus_was_called_fokus_are_still_used() {
    let s = Sandbox::new("alter-name");
    let home = s.dir.join("home");
    let docs = home.join("Documents");
    fs::create_dir_all(&docs).unwrap();
    fs::write(docs.join("Fokus.md"), "## Offen\n- [ ] Alte Aufgabe\n").unwrap();
    let alte_einstellungen = home.join(".config").join("fokus");
    fs::create_dir_all(&alte_einstellungen).unwrap();
    fs::write(alte_einstellungen.join("einstellungen"), "leeren = ja\n").unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_focus"))
        .args(["hilfe"])
        .env("HOME", &home)
        .env("FOCUS_HEUTE", "2026-11-26")
        .env("FOCUS_SPRACHE", "de")
        .env("NO_COLOR", "1")
        .env_remove("FOCUS_DATEI")
        .env_remove("FOCUS_EINSTELLUNGEN")
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Documents/Fokus.md"), "{text}");

    let out = Command::new(env!("CARGO_BIN_EXE_focus"))
        .args(["alles"])
        .env("HOME", &home)
        .env("FOCUS_HEUTE", "2026-11-26")
        .env("FOCUS_SPRACHE", "de")
        .env("NO_COLOR", "1")
        .env_remove("FOCUS_DATEI")
        .env_remove("FOCUS_EINSTELLUNGEN")
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("Alte Aufgabe"));
    assert!(!docs.join("Focus.md").exists());
    assert!(!home.join(".config").join("focus").exists());
}

#[test]
fn new_installations_speak_english() {
    let s = Sandbox::new("englisch-neu");
    fs::create_dir_all(s.dir.join("home").join("Documents")).unwrap();
    let out = s.ok_fresh(&[]);
    assert!(
        out.contains("No tasks yet. Write down the first one:"),
        "{out}"
    );
    let out = s.ok_fresh(&["+", "prepare", "slides", "#work", "tomorrow"]);
    assert!(
        out.contains("Task 1: prepare slides · #work · due tomorrow (Friday, Nov 27)"),
        "{out}"
    );
    let file = fs::read_to_string(s.dir.join("home").join("Documents").join("Focus.md")).unwrap();
    assert!(file.contains("## Topics\n- Work\n"));
    assert!(
        file.contains(
            "## Open\n- [ ] prepare slides #work  [No. 1 · due 2026-11-27 · since 2026-11-26]"
        ),
        "{file}"
    );
    // No setting needed: English is the default.
    assert!(!s.dir.join("einstellungen").exists());
}

#[test]
fn a_german_task_file_stays_german() {
    let s = Sandbox::new("deutsch-bleibt");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    fs::write(
        docs.join("Focus.md"),
        "## Offen\n- [ ] Brot kaufen  [Nr. 1 · seit 20.11.2026]\n",
    )
    .unwrap();
    let out = s.ok_fresh(&["alles"]);
    assert!(out.contains("Brot kaufen"));
    assert!(out.contains("WICHTIG"), "{out}");
    let settings = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(settings.contains("sprache = de"));
}

#[test]
fn switching_language_loses_nothing() {
    let s = Sandbox::new("sprachwechsel");
    s.ok(&["+", "Präsentation", "#arbeit", "morgen", "@tom"]);
    s.ok(&["+", "Wochenplan", "#arbeit", "jeden", "montag"]);
    s.ok(&["notiz", "1", "https://example.org"]);
    s.ok(&["abgeben", "1", "@tom"]);
    s.ok(&["+", "Brot"]);
    s.ok(&["fertig", "3"]);
    let german = fs::read_to_string(s.file()).unwrap();

    // Read and written in English …
    let out = s.ok_lang("en", &["all"]);
    assert!(
        out.contains("weekly plan") || out.contains("Wochenplan"),
        "{out}"
    );
    let english = fs::read_to_string(s.file()).unwrap();
    assert!(english.contains("## Waiting for\n- [ ] Präsentation #arbeit @tom  [No. 1 · due 2026-11-27 · waiting for @tom · since 2026-11-26]\n  https://example.org\n"), "{english}");
    assert!(english.contains("· every week]"));
    assert!(english.contains("done 2026-11-26"));
    // … and back to German: exactly the same file again.
    s.ok(&["alles"]);
    assert_eq!(fs::read_to_string(s.file()).unwrap(), german);
}

#[test]
fn english_commands_and_dates_always_work() {
    let s = Sandbox::new("englische-woerter");
    s.ok(&["+", "Bericht", "#arbeit", "tomorrow"]);
    let out = s.ok(&["today", "1"]);
    assert!(out.contains("Aufgabe 1 steht jetzt auf heute"), "{out}");
    s.ok(&["edit", "1", "no", "date"]);
    assert!(!fs::read_to_string(s.file()).unwrap().contains("fällig"));
    s.ok(&["done", "1"]);
    assert!(s.ok(&["archive"]).contains("Bericht"));
    assert!(
        s.ok(&["#none"])
            .contains("Alle offenen Aufgaben haben ein Thema.")
    );
}

#[test]
fn english_uses_english_abbreviations_not_german() {
    let s = Sandbox::new("kuerzel");
    // “do” is a word in English, not Thursday.
    let out = s.ok_lang("en", &["+", "things", "to", "do"]);
    assert!(out.contains("Task 1: things to do · no topic"), "{out}");
    let out = s.ok_lang("en", &["+", "call", "Anna", "on", "friday"]);
    assert!(out.contains("due tomorrow (Friday, Nov 27)"), "{out}");
    let out = s.ok_lang("en", &["+", "plan", "every", "2", "weeks", "on", "monday"]);
    assert!(out.contains("↻ every 2 weeks on Monday"), "{out}");
}

#[test]
fn the_english_mobile_file_has_new_at_the_end() {
    let s = Sandbox::new("mobile-englisch");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    let run = |args: &[&str]| {
        let out = s
            .command("2026-11-26", args)
            .env("FOCUS_DATEI", s.file())
            .env("FOCUS_UNTERWEGS", s.dir.join("icloud"))
            .env("FOCUS_SPRACHE", "en")
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    run(&["+", "report", "#work"]);
    let page = fs::read_to_string(s.page()).unwrap();
    assert!(page.contains("<html lang=\"en\">"));
    assert!(
        page.contains("<p class=\"stand\">As of: Thursday, Nov 26, "),
        "{page}"
    );
    let file = s.dir.join("icloud").join("Focus-new.md");
    let inbox = fs::read_to_string(&file).unwrap();
    assert!(inbox.starts_with("# Focus · new\n"), "{inbox}");
    assert!(inbox.ends_with("## New\n"));
    fs::write(&file, inbox + "order jerseys #club friday\n").unwrap();
    let out = run(&[]);
    assert!(out.contains("From your phone:"), "{out}");
    assert!(out.contains("Task 2: order jerseys · #club"));
    assert!(fs::read_to_string(&file).unwrap().ends_with("## New\n"));
}

#[test]
fn the_manual_exists_in_both_languages() {
    let s = Sandbox::new("anleitung-englisch");
    let out = s.ok_lang("en", &["manual", "review"]);
    assert!(out.contains("Once a week: review"), "{out}");
    assert!(!out.contains("aufräumen"));
    let all = s.ok_lang("en", &["manual"]);
    assert!(all.contains("ALL COMMANDS"));
    assert!(!all.contains("Command  "));
    assert!(
        s.ok(&["anleitung", "aufraeumen"])
            .contains("Einmal pro Woche: aufräumen")
    );
}

#[test]
fn the_limits_come_from_the_settings() {
    let s = Sandbox::new("hoechstzahlen");
    fs::write(s.dir.join("einstellungen"), "heute = 2\nwichtig = 1\n").unwrap();
    s.ok(&["+", "A", "#eins"]);
    s.ok(&["+", "B", "#zwei"]);
    s.ok(&["+", "C", "#eins"]);
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(
        task_file.contains("## Themen\n- Eins\n---\n- Zwei\n"),
        "{task_file}"
    );
    s.ok(&["heute", "1", "3"]);
    let err = s.fails(&["heute", "2"]);
    assert!(err.contains("Auf heute stehen schon 2 Aufgaben"), "{err}");
    assert!(s.ok(&["themen"]).contains("Welche 1 wichtig sind"));
    let err = s.fails(&["themen", "ordnen", "1", "2"]);
    assert!(err.contains("Höchstens 1 Themen"), "{err}");

    // Nonsensical values don't count: then it stays at three.
    fs::write(s.dir.join("einstellungen"), "heute = 0\nwichtig = 50\n").unwrap();
    s.ok(&["heute", "2"]);
    assert!(s.ok(&[]).contains("0 von 3 erledigt"));
}

#[test]
fn without_terminal_a_less_important_task_gets_a_hint() {
    let s = Sandbox::new("fokus-hinweis");
    s.ok(&["+", "Steuer", "#arbeit", "morgen"]);
    s.ok(&["+", "Website", "#arbeit"]);
    s.ok(&["+", "Keller", "ausmisten"]);
    // What Focus suggested in the morning comes off first.
    for nr in ["1", "2"] {
        s.run_on("2026-11-26", &["später", nr]);
    }
    let out = s.ok(&["heute", "3"]);
    assert!(out.contains("Aufgabe 3 steht jetzt auf heute"), "{out}");
    assert!(
        out.contains("Hinweis: 2 wichtigere Aufgaben sind offen, etwa 1, 2."),
        "{out}"
    );
    // What goes onto today in the same command doesn't count as more important.
    s.ok(&["später", "3"]);
    for nr in ["1", "2"] {
        s.run_on("2026-11-26", &["später", nr]);
    }
    let out = s.ok(&["heute", "1", "2", "3"]);
    assert!(!out.contains("Hinweis"), "{out}");
    // Nothing is more important than the most important one: no hint.
    s.ok(&["später", "1"]);
    assert!(!s.ok(&["heute", "1"]).contains("Hinweis"));
}

#[test]
fn without_weekend_monday_is_urgent_on_friday() {
    let s = Sandbox::new("wochenende");
    // Friday, Nov 27: Monday is three days away, so with the weekend not urgent.
    s.ok_on("2026-11-27", &["+", "Bericht", "#arbeit", "montag"]);
    s.ok_on("2026-11-27", &["+", "Mama", "anrufen", "montag"]);
    let today = s.ok_on("2026-11-27", &[]);
    assert!(!today.contains("DRINGEND, ABER NICHT WICHTIG"), "{today}");

    fs::write(s.dir.join("einstellungen"), "wochenende = nein\n").unwrap();
    let without = s.ok_on("2026-11-27", &[]);
    assert!(
        without.contains("DRINGEND, ABER NICHT WICHTIG"),
        "{without}"
    );
    assert!(without.contains("Mama anrufen"));
}

/// A small WebDAV server for the tests that behaves like a Nextcloud:
/// password, ETag, `If-Match` and `If-None-Match`, for shares
/// `X-Requested-With` for everything except GET.
mod dav {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct State {
        files: HashMap<String, (String, u32)>,
        version: u32,
        /// On the next GET of the file for new tasks “the phone” appends this.
        race: Option<String>,
    }

    pub struct Server {
        pub url: String,
        state: Arc<Mutex<State>>,
    }

    fn base64(s: &str) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let b = s.as_bytes();
        let mut out = String::new();
        for c in b.chunks(3) {
            let n = (c[0] as u32) << 16
                | (*c.get(1).unwrap_or(&0) as u32) << 8
                | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() {
                    out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    impl Server {
        /// `login`: “user:password” the server requires. `share`: requires
        /// `X-Requested-With` like the share address of a Nextcloud.
        pub fn start(login: Option<&str>, share: bool) -> Server {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let state = Arc::new(Mutex::new(State::default()));
            let shared = state.clone();
            let auth = login.map(|l| format!("Basic {}", base64(l)));
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    handle(stream, &shared, auth.as_deref(), share);
                }
            });
            Server { url, state }
        }

        pub fn get(&self, path: &str) -> Option<String> {
            self.state
                .lock()
                .unwrap()
                .files
                .get(path)
                .map(|f| f.0.clone())
        }

        /// Like the phone: append a line.
        pub fn append(&self, path: &str, line: &str) {
            let mut st = self.state.lock().unwrap();
            st.version += 1;
            let v = st.version;
            let f = st.files.entry(path.to_string()).or_default();
            f.0.push_str(line);
            f.1 = v;
        }

        pub fn race_once(&self, line: &str) {
            self.state.lock().unwrap().race = Some(line.to_string());
        }
    }

    fn handle(stream: TcpStream, state: &Mutex<State>, auth: Option<&str>, share: bool) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut first = String::new();
        reader.read_line(&mut first).unwrap();
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("").to_string();
        let mut headers = HashMap::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_lowercase(), v.trim().to_string());
            }
        }
        let mut out = stream;
        if headers
            .get("expect")
            .is_some_and(|e| e.eq_ignore_ascii_case("100-continue"))
        {
            out.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").unwrap();
        }
        let len: usize = headers
            .get("content-length")
            .and_then(|l| l.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0; len];
        reader.read_exact(&mut body).unwrap();
        let body = String::from_utf8(body).unwrap();

        let mut st = state.lock().unwrap();
        let (code, text, etag) =
            if auth.is_some() && headers.get("authorization").map(String::as_str) != auth {
                (401, String::new(), None)
            } else if method == "GET" {
                if path.ends_with(".md")
                    && let Some(line) = st.race.take()
                {
                    st.version += 1;
                    let v = st.version;
                    if let Some(f) = st.files.get_mut(&path) {
                        let old = f.0.clone();
                        f.0.push_str(&line);
                        f.1 = v;
                        // Still delivers the state before, with the old ETag.
                        let etag = format!("\"v{}\"", v - 1);
                        drop(st);
                        return respond(out, 200, &old, Some(etag));
                    }
                }
                match st.files.get(&path) {
                    Some((t, v)) => (200, t.clone(), Some(format!("\"v{v}\""))),
                    None => (404, String::new(), None),
                }
            } else if method == "PUT" {
                let current = st.files.get(&path).map(|f| format!("\"v{}\"", f.1));
                let missing_header = share && !headers.contains_key("x-requested-with");
                let changed = headers
                    .get("if-match")
                    .is_some_and(|m| Some(m) != current.as_ref());
                let exists =
                    headers.get("if-none-match").is_some_and(|m| m == "*") && current.is_some();
                if missing_header || changed || exists {
                    (412, String::new(), None)
                } else {
                    st.version += 1;
                    let v = st.version;
                    st.files.insert(path.clone(), (body, v));
                    (201, String::new(), Some(format!("\"v{v}\"")))
                }
            } else {
                (405, String::new(), None)
            };
        drop(st);
        respond(out, code, &text, etag);
    }

    fn respond(mut out: TcpStream, code: u16, text: &str, etag: Option<String>) {
        let mut head = format!(
            "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n",
            text.len()
        );
        if let Some(e) = etag {
            head.push_str(&format!("ETag: {e}\r\n"));
        }
        head.push_str("\r\n");
        let _ = out.write_all(head.as_bytes());
        let _ = out.write_all(text.as_bytes());
    }
}

/// With a practice file and a link for the phone.
fn with_link(s: &Sandbox, link: &str, args: &[&str]) -> String {
    let out = s
        .command("2026-11-26", args)
        .env("FOCUS_DATEI", s.file())
        .env("FOCUS_UNTERWEGS", link)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "focus {args:?} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

const INBOX: &str = "/public.php/dav/files/AbC123/Focus-neu.md";
const PAGE: &str = "/public.php/dav/files/AbC123/Focus.html";

#[test]
fn a_share_link_gets_the_page_and_brings_new_tasks() {
    let s = Sandbox::new("link");
    let server = dav::Server::start(Some("anonymous:geheim"), true);
    fs::write(s.dir.join("einstellungen"), "unterwegs-passwort = geheim\n").unwrap();
    let link = format!("{}/s/AbC123", server.url);

    let out = with_link(&s, &link, &["+", "Brot", "kaufen"]);
    assert!(
        !out.contains("Verbindung") && !out.contains("Passwort"),
        "{out}"
    );
    let inbox = server.get(INBOX).expect("file for new tasks on the server");
    assert!(inbox.ends_with("## Neu\n"), "{inbox}");
    assert!(
        server
            .get(PAGE)
            .unwrap()
            .contains("<span class=\"t\">Brot kaufen</span>")
    );

    // Appended on the phone. The next sync fetches it and empties the file.
    server.append(INBOX, "- Milch #haus\n");
    with_link(&s, &link, &[]);
    assert_eq!(server.get(INBOX).unwrap(), inbox);
    // The call after that picks it up; the page on the server shows it.
    let out = with_link(&s, &link, &[]);
    assert!(out.contains("Von unterwegs:"), "{out}");
    assert!(out.contains("Aufgabe 2: Milch"), "{out}");
    assert!(
        fs::read_to_string(s.file())
            .unwrap()
            .contains("Milch #haus")
    );
    assert!(
        server
            .get(PAGE)
            .unwrap()
            .contains("<span class=\"t\">Milch</span>")
    );
    // Nothing twice.
    with_link(&s, &link, &[]);
    let out = with_link(&s, &link, &[]);
    assert!(!out.contains("Von unterwegs:"), "{out}");
    assert_eq!(
        fs::read_to_string(s.file())
            .unwrap()
            .matches("Milch")
            .count(),
        1
    );
}

#[test]
fn what_the_phone_appends_during_sync_is_not_lost() {
    let s = Sandbox::new("link-gleichzeitig");
    let server = dav::Server::start(None, true);
    let link = format!("{}/s/AbC123", server.url);
    with_link(&s, &link, &["+", "Brot"]);
    server.append(INBOX, "- Milch\n");
    // Between fetching and emptying the phone appends something else: Focus doesn't empty.
    server.race_once("- Eier\n");
    with_link(&s, &link, &[]);
    let inbox = server.get(INBOX).unwrap();
    assert!(
        inbox.contains("- Milch") && inbox.contains("- Eier"),
        "{inbox}"
    );
    with_link(&s, &link, &[]);
    let out = with_link(&s, &link, &[]);
    assert!(out.contains("Aufgabe 2: Milch"), "{out}");
    assert!(out.contains("Aufgabe 3: Eier"), "{out}");
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert_eq!(task_file.matches("Milch").count(), 1);
    assert_eq!(task_file.matches("Eier").count(), 1);
}

#[test]
fn a_wrong_password_and_no_connection_are_reported() {
    let s = Sandbox::new("link-fehler");
    let server = dav::Server::start(Some("anonymous:geheim"), true);
    fs::write(s.dir.join("einstellungen"), "unterwegs-passwort = falsch\n").unwrap();
    let link = format!("{}/s/AbC123", server.url);
    with_link(&s, &link, &["+", "Brot"]);
    // The sync runs after the call; it's reported on the next one.
    let out = with_link(&s, &link, &[]);
    assert!(out.contains("nimmt das Passwort nicht an"), "{out}");
    assert!(server.get(PAGE).is_none());

    let s = Sandbox::new("link-offline");
    with_link(&s, "http://127.0.0.1:1/s/AbC123", &["+", "Brot"]);
    let out = with_link(&s, "http://127.0.0.1:1/s/AbC123", &[]);
    assert!(out.contains("Keine Verbindung zu 127.0.0.1:1"), "{out}");
    // Work goes on anyway.
    assert!(fs::read_to_string(s.file()).unwrap().contains("Brot"));
}

#[test]
fn a_webdav_folder_with_user_and_password() {
    let s = Sandbox::new("link-webdav");
    let server = dav::Server::start(Some("seb:app-passwort"), false);
    fs::write(
        s.dir.join("einstellungen"),
        "unterwegs-benutzer = seb\nunterwegs-passwort = app-passwort\n",
    )
    .unwrap();
    let link = format!("{}/remote.php/dav/files/seb/Focus/", server.url);
    let out = with_link(&s, &link, &["+", "Brot", "kaufen"]);
    assert!(
        !out.contains("Verbindung") && !out.contains("Benutzer"),
        "{out}"
    );
    assert!(
        server
            .get("/remote.php/dav/files/seb/Focus/Focus-neu.md")
            .is_some()
    );
    assert!(
        server
            .get("/remote.php/dav/files/seb/Focus/Focus.html")
            .unwrap()
            .contains("Brot kaufen")
    );
}

#[test]
fn a_link_is_set_up_synced_and_turned_off() {
    let s = Sandbox::new("link-befehl");
    fs::create_dir_all(s.dir.join("home").join("Documents")).unwrap();
    let server = dav::Server::start(None, true);
    s.ok_at_home(&["+", "Brot", "kaufen"]);
    let link = format!("{}/s/AbC123", server.url);
    let out = s.ok_at_home(&["unterwegs", &link]);
    assert!(out.contains("Focus gleicht fürs Handy jetzt mit"), "{out}");
    assert!(
        out.contains(&format!("Ansehen:  {}{PAGE}", server.url)),
        "{out}"
    );
    assert!(
        out.contains(&format!("Neues:    {}{INBOX}", server.url)),
        "{out}"
    );
    let settings = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(settings.contains(&format!("unterwegs = {link}/Focus-neu.md")));
    assert!(server.get(INBOX).is_some());
    assert!(server.get(PAGE).unwrap().contains("Brot kaufen"));

    assert!(
        s.ok_at_home(&["unterwegs"])
            .contains("Fürs Handy gleicht Focus mit")
    );
    assert!(
        s.ok_at_home(&["hilfe"])
            .contains(&format!("Fürs Handy: {link}"))
    );
    server.append(INBOX, "- Milch\n");
    // Syncing right away picks it up in the same call.
    let out = s.ok_at_home(&["unterwegs", "abgleichen"]);
    assert!(out.contains("Abgeglichen mit"), "{out}");
    assert!(out.contains("Aufgabe 2: Milch"), "{out}");

    let out = s.ok_at_home(&["unterwegs", "aus"]);
    assert!(
        out.contains("Focus schreibt nichts mehr fürs Handy"),
        "{out}"
    );
    assert!(!s.dir.join("einstellungen").exists());
    assert!(!s.dir.join("unterwegs").exists());
}

#[test]
fn a_link_with_a_wrong_password_is_not_stored() {
    let s = Sandbox::new("link-abgelehnt");
    fs::create_dir_all(s.dir.join("home").join("Documents")).unwrap();
    let server = dav::Server::start(Some("anonymous:geheim"), true);
    let out = s.run_at_home(&["unterwegs", &format!("{}/s/AbC123", server.url)]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("nimmt das Passwort nicht an"));
    assert!(
        !fs::read_to_string(s.dir.join("einstellungen"))
            .unwrap_or_default()
            .contains("unterwegs")
    );
}

#[test]
fn archive_entries_are_deleted_for_good() {
    let s = Sandbox::new("archiv-loeschen");
    s.ok(&["+", "Brot", "kaufen"]);
    s.ok(&["+", "Steuer", "#arbeit"]);
    s.ok(&["+", "Keller"]);
    s.ok(&["notiz", "1", "beim Bäcker"]);
    s.ok(&["fertig", "1"]);
    s.ok(&["streichen", "2"]);

    let out = s.ok(&["archiv", "löschen", "1"]);
    assert!(out.contains("Endgültig gelöscht: Brot kaufen"), "{out}");
    let task_file = fs::read_to_string(s.file()).unwrap();
    assert!(!task_file.contains("Brot kaufen") && !task_file.contains("beim Bäcker"));
    assert!(
        s.fails(&["zurück", "1"])
            .contains("Im Archiv gibt es keine Aufgabe 1")
    );
    // Open tasks can't be deleted this way.
    assert!(
        s.fails(&["archiv", "löschen", "3"])
            .contains("Im Archiv gibt es keine Aufgabe 3")
    );

    // A word the archive doesn't know names the two that exist.
    let err = s.fails(&["archiv", "leeren"]);
    assert!(err.contains("focus archiv löschen alle"), "{err}");
    assert!(s.ok(&["archiv"]).contains("Steuer"));

    // In English the words are different.
    let out = s.ok_lang("en", &["archive", "delete", "2"]);
    assert!(out.contains("Deleted for good: Steuer"), "{out}");
    assert!(s.ok(&["archiv"]).contains("Im Archiv ist nichts."));
    assert!(s.ok(&["alles"]).contains("Keller"));
}

#[test]
fn deleting_all_of_the_archive_needs_no_second_question() {
    let s = Sandbox::new("archiv-alle");
    s.ok(&["+", "Brot"]);
    s.ok(&["+", "Keller"]);
    s.ok(&["+", "Steuer"]);
    s.ok(&["fertig", "1"]);
    s.ok(&["streichen", "2"]);

    let out = s.ok(&["archiv", "löschen", "alle"]);
    assert!(out.contains("2 Aufgaben endgültig gelöscht."), "{out}");
    assert!(s.ok(&["archiv"]).contains("Im Archiv ist nichts."));
    // Open tasks stay.
    assert!(s.ok(&["alles"]).contains("Steuer"));

    // "alle" mixed with numbers is rejected rather than deleting everything.
    s.ok(&["fertig", "3"]);
    s.fails(&["archiv", "löschen", "alle", "3"]);
    assert!(s.ok(&["archiv"]).contains("Steuer"));

    let en = s.ok_lang("en", &["archive", "delete", "all"]);
    assert!(en.contains("1 task deleted for good."), "{en}");
}

#[test]
fn review_without_a_terminal_shows_the_archive_with_how_to_delete() {
    let s = Sandbox::new("aufraeumen-archiv");
    s.ok(&["+", "Brot"]);
    s.ok(&["fertig", "1"]);

    let out = s.ok(&["aufräumen"]);
    assert!(out.contains("Nichts aufzuräumen."), "{out}");
    assert!(out.contains("ERLEDIGT") && out.contains("Brot"), "{out}");
    assert!(out.contains("focus archiv löschen alle"), "{out}");

    let en = s.ok_lang("en", &["review"]);
    assert!(en.contains("focus archive delete all"), "{en}");
}

#[test]
fn all_shows_every_task_with_counts() {
    let s = Sandbox::new("alles-anzahl");
    for i in 1..=9 {
        s.ok(&["+", &format!("Aufgabe {i}")]);
    }
    let out = s.ok(&["alles"]);
    assert!(
        out.contains("Aufgabe 1") && out.contains("Aufgabe 9"),
        "{out}"
    );
    assert!(!out.contains("weitere"), "{out}");
    assert!(out.contains("STREICHEN? · 9"), "{out}");
    assert!(out.contains("TUN · 0"), "{out}");
    assert!(out.contains("9 offen"), "{out}");
}

#[test]
fn agenda_by_day() {
    let s = Sandbox::new("termine");
    s.ok_on("2026-11-20", &["+", "Steuer abgeben #arbeit 24.11."]);
    s.ok(&["+", "Reisekosten morgen"]);
    s.ok(&["+", "Website-Texte #arbeit 1.12."]);
    s.ok(&["+", "Trikots bestellen 12.12."]);
    s.ok(&["+", "Fotos schicken 30.11."]);
    s.ok(&["abgeben", "5", "@anna"]);
    s.ok(&["+", "Keller ausmisten"]);

    let out = s.ok(&["termine"]);
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} missing:\n{out}"));
    assert!(at("ÜBERFÄLLIG") < at("Steuer abgeben"));
    assert!(at("Steuer abgeben") < at("MORGEN"));
    assert!(at("MORGEN") < at("Reisekosten"));
    assert!(at("Reisekosten") < at("MONTAG"));
    assert!(at("MONTAG") < at("Fotos schicken"));
    assert!(at("Fotos schicken") < at("DIENSTAG"));
    assert!(at("DIENSTAG") < at("Website-Texte"));
    assert!(at("Website-Texte") < at("SPÄTER"));
    assert!(at("SPÄTER") < at("Trikots"));
    assert!(out.contains("bei @anna"), "{out}");
    assert!(out.contains("12.12."), "{out}");
    assert!(out.contains("1 ohne Termin"), "{out}");
    assert!(!out.contains("Keller"), "{out}");
    for line in out.lines() {
        assert!(unicode_width(line) <= 80, "too wide: {line}");
    }

    let en = s.ok_lang("en", &["agenda"]);
    assert!(en.contains("TOMORROW") && en.contains("with @anna"), "{en}");
}

#[test]
fn plan_shows_the_candidates_by_due_date() {
    let s = Sandbox::new("planen");
    s.ok_on("2026-11-01", &["+", "Fotos schicken"]);
    s.ok_on("2026-11-01", &["abgeben", "1", "@anna"]);
    s.ok(&["+", "Präsentation #arbeit morgen"]);
    s.ok(&["+", "Strategie skizzieren #arbeit"]);
    s.ok(&["+", "Reisekosten morgen"]);
    s.ok(&["+", "Keller ausmisten"]);
    s.ok(&["+", "Jahresplanung #arbeit in 3 wochen"]);
    s.ok(&["+", "Konzept #arbeit in 5 tagen"]);

    let out = s.ok(&["planen"]);
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} missing:\n{out}"));
    assert!(at("Plan für heute") < at("WICHTIG UND DRINGEND"));
    assert!(at("WICHTIG UND DRINGEND") < at("Präsentation"));
    assert!(at("WICHTIG, OHNE EILE") < at("Strategie"));
    assert!(at("DRINGEND, NICHT WICHTIG") < at("Reisekosten"));
    assert!(at("NACHHAKEN") < at("Fotos schicken"));
    assert!(out.contains("1 weder noch"), "{out}");
    assert!(!out.contains("Keller"), "{out}");
    assert!(out.contains("focus heute <Nr>"), "{out}");
    // By due date within each group; anything due later is only counted.
    assert!(at("WICHTIG UND DRINGEND") < at("Morgen"));
    assert!(at("WICHTIG, OHNE EILE") < at("Nächste 7 Tage"));
    assert!(at("Nächste 7 Tage") < at("Konzept"));
    assert!(at("Konzept") < at("Ohne Termin"));
    assert!(at("Ohne Termin") < at("Strategie"));
    assert!(!out.contains("Jahresplanung"), "{out}");
    assert!(out.contains("1 später fällig, nicht gezeigt"), "{out}");
    assert!(!out.contains("[h] heute"), "{out}");

    let en = s.ok_lang("en", &["plan"]);
    assert!(
        en.contains("FOLLOW UP") && en.contains("Plan for today"),
        "{en}"
    );
}

#[test]
fn search_finds_notes_on_topics() {
    let s = Sandbox::new("search-topic-notes");
    s.ok(&["+", "Keller ausmisten #haus"]);
    s.ok(&["+", "Angebot schicken #arbeit"]);
    s.ok(&["notiz", "#arbeit", "VPN: vpn.firma.de, Profil Büro"]);
    s.ok(&["notiz", "#arbeit", "Wiki: https://wiki.example.org"]);
    s.ok(&["notiz", "#haus", "Wasserzähler im Keller links"]);

    // Only a topic note matches: no "nothing open" hint for tasks.
    let out = s.ok(&["suche", "vpn"]);
    assert!(out.contains("NOTIZEN AN THEMEN"), "{out}");
    assert!(out.contains("#arbeit.1  VPN: vpn.firma.de"), "{out}");
    assert!(!out.contains("Offen ist nichts davon"), "{out}");
    assert!(!out.contains("Wiki"), "{out}");

    // The topic name counts as part of the note; a link gets the open hint.
    let out = s.ok(&["suche", "arbeit", "wiki"]);
    assert!(out.contains("#arbeit.2  Wiki"), "{out}");
    assert!(out.contains("focus öffnen #arbeit.2"), "{out}");

    // Notes on topics and tasks together, notes first.
    let out = s.ok(&["suche", "keller"]);
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} missing:\n{out}"));
    assert!(at("#haus.1  Wasserzähler") < at("GEFUNDEN: KELLER"));
    assert!(at("GEFUNDEN: KELLER") < at("Keller ausmisten"));

    let en = s.ok_lang("en", &["search", "keller"]);
    assert!(
        en.contains("TOPIC NOTES") && en.contains("FOUND: KELLER"),
        "{en}"
    );
}

#[test]
fn a_list_gathers_tasks_oldest_first_and_sorts_them_by_state() {
    let s = Sandbox::new("liste");
    s.ok_on("2026-11-20", &["+", "Budget", "klären"]);
    s.ok_on("2026-11-25", &["+", "Angebot", "prüfen"]);
    s.ok(&["+", "Fotos", "schicken"]);
    s.ok(&["+", "Keller"]);

    // Without a terminal: every task to pick from, oldest first, with a hint instead of a question.
    let made = s.ok(&["liste", "jourfixe", "bis", "dienstag"]);
    assert!(made.contains("Liste jourfixe angelegt"), "{made}");
    let budget = made.find("Budget").unwrap();
    let angebot = made.find("Angebot").unwrap();
    let keller = made.find("Keller").unwrap();
    assert!(budget < angebot && angebot < keller, "{made}");
    assert!(
        made.contains("Aufnehmen: focus liste jourfixe 1 2 3"),
        "{made}"
    );

    s.ok(&["liste", "jourfixe", "1", "2", "3", "4"]);
    s.ok(&["abgeben", "3", "@tom"]);
    s.ok(&["fertig", "2"]);
    s.ok(&["streichen", "4"]);
    let out = s.ok(&["liste", "jourfixe"]);
    for (block, task) in [
        ("OFFEN", "Budget"),
        ("WARTE AUF", "Fotos"),
        ("ERLEDIGT", "Angebot"),
        ("GESTRICHEN", "Keller"),
    ] {
        let b = out.find(block).unwrap_or_else(|| panic!("{block}: {out}"));
        assert!(out[b..].find(task).is_some(), "{task} after {block}: {out}");
    }

    let without = s.ok(&["liste", "jourfixe", "ohne", "1"]);
    assert!(!without.contains("Budget"), "{without}");
    let file = fs::read_to_string(s.file()).unwrap();
    assert!(
        file.contains("## Listen\n- jourfixe · bis 01.12.2026 · 2, 3, 4\n"),
        "{file}"
    );

    let all = s.ok(&["liste"]);
    assert!(
        all.contains("jourfixe") && all.contains("3 Aufgaben · 1 erledigt"),
        "{all}"
    );

    let en = s.ok_lang("en", &["list", "jourfixe"]);
    assert!(en.contains("WAITING FOR") && en.contains("DROPPED"), "{en}");
}

#[test]
fn a_list_goes_after_its_date_and_the_tasks_stay() {
    let s = Sandbox::new("liste-ablauf");
    s.ok(&["+", "Budget"]);
    s.ok(&["liste", "jourfixe", "bis", "morgen"]);
    s.ok(&["liste", "jourfixe", "1"]);

    let next = s.ok_on("2026-11-28", &["liste"]);
    assert!(next.contains("Die Liste jourfixe ist abgelaufen"), "{next}");
    assert!(next.contains("Noch keine Listen"), "{next}");
    let file = fs::read_to_string(s.file()).unwrap();
    assert!(
        !file.contains("## Listen") && file.contains("Budget"),
        "{file}"
    );
}

#[test]
fn a_list_says_what_is_wrong() {
    let s = Sandbox::new("liste-fehler");
    s.ok(&["+", "Budget"]);
    assert!(
        s.fails(&["liste", "jourfixe"])
            .contains("focus liste jourfixe bis freitag")
    );
    assert!(
        s.fails(&["liste", "jourfixe", "1"])
            .contains("gibt es nicht")
    );
    assert!(s.fails(&["liste", "3"]).contains("ein Wort mit Buchstaben"));
    s.ok(&["liste", "jourfixe", "bis", "freitag"]);
    assert!(
        s.fails(&["liste", "jourfixe", "9"])
            .contains("offene Aufgabe 9")
    );
    assert!(
        s.fails(&["liste", "jourfixe", "ohne"])
            .contains("Welche Aufgabe?")
    );

    let gone = s.ok(&["liste", "jourfixe", "löschen"]);
    assert!(gone.contains("gelöscht. Die Aufgaben bleiben."), "{gone}");
    assert!(fs::read_to_string(s.file()).unwrap().contains("Budget"));
}
