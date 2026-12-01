//! Das fertige Programm, von außen aufgerufen: mit eigener Datei und festem Tag.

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

    /// Ohne Spieldatei, mit eigenem Zuhause und eigenen Einstellungen: wie echt.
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
            // Abgleichen mit einem Link gleich im Aufruf, nicht im Hintergrund.
            .env("FOCUS_ABGLEICH", "sofort")
            .env_remove("XDG_CONFIG_HOME")
            .env("NO_COLOR", "1")
            .env("COLUMNS", "80");
        c
    }

    /// Wie `ok`, aber in einer anderen Sprache.
    fn ok_lang(&self, lang: &str, args: &[&str]) -> String {
        let out = self
            .command("2026-11-26", args)
            .env("FOCUS_DATEI", self.file())
            .env("FOCUS_SPRACHE", lang)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "focus {args:?} schlug fehl:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Wie bei einer echten Installation: eigenes Zuhause, Sprache nicht festgelegt.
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
            "focus {args:?} schlug fehl:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn ok_at_home(&self, args: &[&str]) -> String {
        let out = self.run_at_home(args);
        assert!(
            out.status.success(),
            "focus {args:?} schlug fehl:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Die Datei für Neues von unterwegs.
    fn away(&self) -> PathBuf {
        self.dir.join("icloud").join("Focus-neu.md")
    }

    /// Die Seite zum Ansehen am Handy, neben der Datei für Neues.
    fn page(&self) -> PathBuf {
        self.dir.join("icloud").join("Focus.html")
    }

    /// Mit Spieldatei und ausdrücklich gesetzter Unterwegs-Datei.
    fn ok_away(&self, args: &[&str]) -> String {
        let out = self
            .command("2026-11-26", args)
            .env("FOCUS_DATEI", self.file())
            .env("FOCUS_UNTERWEGS", self.away())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "focus {args:?} schlug fehl:\n{}",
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
            "focus {args:?} schlug fehl:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn fails(&self, args: &[&str]) -> String {
        let out = self.run_on("2026-11-26", args);
        assert!(
            !out.status.success(),
            "focus {args:?} hätte fehlschlagen sollen"
        );
        String::from_utf8(out.stderr).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn ohne_aufgaben_erklaert_focus_den_ersten_schritt() {
    let s = Sandbox::new("leer");
    let out = s.ok(&[]);
    assert!(out.contains("Donnerstag, 26. November"));
    assert!(out.contains("focus + Präsentation vorbereiten #arbeit morgen"));
}

#[test]
fn aufschreiben_erkennt_thema_person_und_termin() {
    let s = Sandbox::new("plus");
    let out = s.ok(&["+", "Urlaub", "abstimmen", "@anna", "#familie", "morgen"]);
    assert!(
        out.contains(
            "Aufgabe 1: Urlaub abstimmen @anna · #familie · fällig morgen (Freitag 27.11.)"
        )
    );
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(datei.contains(
        "- [ ] Urlaub abstimmen @anna #familie  [Nr. 1 · fällig 27.11.2026 · seit 26.11.2026]"
    ));
}

#[test]
fn heute_hat_hoechstens_drei_plaetze() {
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
fn eine_erledigte_nummer_bleibt_14_tage_im_archiv_reserviert() {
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
    // Nach 14 Tagen ist sie endgültig weg, und die Nummer ist wieder frei.
    assert!(
        s.ok_on("2026-12-11", &["+", "Fünfte"])
            .contains("Aufgabe 1:")
    );
    assert!(!s.ok_on("2026-12-11", &["archiv"]).contains("Erste"));
}

#[test]
fn vier_wichtige_themen_gibt_es_nicht() {
    let s = Sandbox::new("themen");
    for t in ["A #eins", "B #zwei", "C #drei", "D #vier"] {
        s.ok(&["+", t]);
    }
    let err = s.fails(&["themen", "ordnen", "1", "2", "3", "4"]);
    assert!(err.contains("Höchstens 3 Themen"));
    // Nur mit Nummern, nach dem Alphabet: 1 Drei, 2 Eins, 3 Vier, 4 Zwei.
    let err = s.fails(&["themen", "ordnen", "vier", "1"]);
    assert!(err.contains("„vier“ ist keine"), "{err}");
    let out = s.ok(&["themen", "ordnen", "3", "2"]);
    assert!(out.contains("Wichtig sind jetzt: Eins, Vier"), "{out}");
    assert!(out.contains("Über der Linie ist noch Platz für ein Thema."));
    // Unter „Themen“ keine Nummern mehr: Die wichtigen haben keine Reihenfolge.
    assert!(!out.contains(" 1  #"), "{out}");
}

#[test]
fn themen_ordnen_zeigt_alles_und_tauscht_mit_statt() {
    let s = Sandbox::new("themen-tauschen");
    for t in ["A #eins", "B #zwei", "C #drei", "D #vier", "E #eins"] {
        s.ok(&["+", t]);
    }
    // Ohne Terminal: die ganze Liste mit Nummern, offenen Aufgaben und
    // welche wichtig sind, dazu wie man ordnet und tauscht.
    let out = s.ok(&["themen", "ordnen"]);
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} fehlt:\n{out}"));
    assert!(out.contains("3 von 3 wichtig"), "{out}");
    assert!(at(" 1  #drei") < at(" 2  #eins"));
    assert!(at(" 2  #eins") < at(" 3  #vier"));
    let zeile = |w: &str| {
        out.lines()
            .find(|l| l.contains(w))
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .unwrap_or_default()
    };
    assert_eq!(zeile("#eins"), "2 #eins 2 offen wichtig");
    assert_eq!(zeile("#vier"), "3 #vier 1 offen");
    assert!(out.contains("focus themen ordnen 1 2 4"), "{out}");
    assert!(out.contains("focus themen ordnen 3 statt 1"), "{out}");

    let out = s.ok(&["themen", "ordnen", "3", "statt", "4"]);
    assert!(
        out.contains("Vier ist jetzt wichtig, Zwei nicht mehr."),
        "{out}"
    );
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(
        datei.contains("## Themen\n- Drei\n- Eins\n- Vier\n---\n- Zwei\n"),
        "{datei}"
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
fn abgeben_erscheint_bei_der_person() {
    let s = Sandbox::new("personen");
    s.ok(&["+", "Fotos", "schicken"]);
    s.ok(&["+", "Ausflug", "klären", "@anna"]);
    s.ok(&["abgeben", "1", "@anna"]);
    let p = s.ok(&["@anna"]);
    assert!(p.contains("Ausflug klären @anna"));
    assert!(p.contains("WARTE AUF @anna"));
    assert!(p.contains("Fotos schicken"));
    let alle = s.ok(&["personen"]);
    assert!(
        alle.contains("@anna               1            1"),
        "{alle}"
    );
}

#[test]
fn ein_neuer_tag_bringt_einen_vorschlag() {
    let s = Sandbox::new("vorschlag");
    s.ok(&["+", "Bericht", "#arbeit", "morgen"]);
    s.ok(&["+", "Keller", "#haus"]);
    s.ok(&["+", "Laufen", "#sport"]);
    s.ok(&["+", "Nachbar", "#garten"]);
    s.ok(&["+", "Vereinskram", "#verein"]);
    let out = s.ok_on("2026-11-27", &[]);
    assert!(out.contains("Vorschlag von Focus"));
    assert!(out.contains("1 ▶ Bericht"), "{out}");
    // #verein ist das vierte Thema und damit unwichtig: nie im Vorschlag.
    assert!(!out.contains("Vereinskram"));
}

#[test]
fn unbekannte_befehle_helfen_weiter() {
    let s = Sandbox::new("unbekannt");
    let err = s.fails(&["kaufen", "Milch"]);
    assert!(err.contains("focus hilfe"));
    assert!(err.contains("focus + kaufen Milch"));
}

#[test]
fn die_vier_felder_passen_in_80_spalten() {
    let s = Sandbox::new("matrix");
    s.ok(&[
        "+", "Eine", "ziemlich", "lange", "Aufgabe", "mit", "viel", "Text", "#arbeit", "morgen",
    ]);
    s.ok(&["+", "Keller", "ausmisten"]);
    let out = s.ok(&["alles"]);
    assert!(out.contains("TUN"));
    assert!(out.contains("STREICHEN?"));
    for line in out.lines() {
        assert!(unicode_width(line) <= 80, "zu breit: {line}");
    }
    s.ok(&["+", "Fotos", "schicken"]);
    s.ok(&["abgeben", "3", "@anna"]);
    let out = s.ok(&["alles"]);
    for line in out.lines() {
        assert!(unicode_width(line) <= 80, "zu breit: {line}");
    }
    // Im Kasten sind alle Zeilen gleich breit, sonst springt der rechte Rand.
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
fn deinstallieren_ohne_terminal_aendert_nichts() {
    let s = Sandbox::new("deinstallieren");
    let err = s.fails(&["deinstallieren"]);
    assert!(err.contains("Terminalfenster"));
    // Auch keine leere Aufgabendatei angelegt.
    assert!(!s.file().exists());
}

#[test]
fn ein_thema_zeigt_offenes_abgegebenes_und_erledigtes() {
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
fn warten_zeigt_das_aelteste_zuerst() {
    let s = Sandbox::new("warten");
    assert!(s.ok(&["warten"]).contains("auf niemanden"));
    s.ok_on("2026-11-10", &["+", "Alt"]);
    s.ok_on("2026-11-10", &["abgeben", "1", "@tom"]);
    s.ok(&["+", "Neu"]);
    s.ok(&["abgeben", "2", "@anna"]);
    let out = s.ok(&["warten"]);
    let alt = out.find("Alt").unwrap();
    let neu = out.find("Neu").unwrap();
    assert!(alt < neu, "{out}");
    assert!(out.contains("seit 16 Tagen"));
    assert!(out.contains("nachhaken"));
}

#[test]
fn versehentlich_abgehakt_kommt_zurueck() {
    let s = Sandbox::new("zurueck");
    s.ok(&["+", "Präsentation"]);
    s.ok(&["heute", "1"]);
    assert!(s.ok(&["fertig", "1"]).contains("Erledigt: Präsentation"));
    assert!(s.ok(&["zurück", "1"]).contains("wieder auf heute"));
    assert!(s.ok(&[]).contains("1 ▶ Präsentation"));
}

#[test]
fn ueberfaelliges_erscheint_am_naechsten_tag_im_aufraeumen() {
    let s = Sandbox::new("ueberfaellig");
    // Ohne Thema, also unwichtig: Focus schlägt sie morgens nicht für heute vor.
    s.ok(&["+", "Steuer", "heute"]);
    s.ok(&["später", "1"]);
    assert!(s.ok(&["aufräumen"]).contains("Nichts aufzuräumen"));
    let out = s.ok_on("2026-11-27", &["aufräumen"]);
    assert!(out.contains("Steuer"), "{out}");
    assert!(out.contains("seit gestern fällig"));
    assert!(s.ok_on("2026-11-27", &[]).contains("1 überfällig"));
}

#[test]
fn unterwegs_aufgeschriebenes_wird_abgeholt_und_der_stand_geschrieben() {
    let s = Sandbox::new("unterwegs");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    s.ok_away(&["+", "Präsentation", "vorbereiten", "#arbeit", "morgen"]);
    s.ok_away(&["+", "Vertrag", "prüfen", "@tom", "#arbeit"]);
    s.ok_away(&["abgeben", "2", "@tom"]);

    // Die Seite zum Ansehen, mit Datum statt „morgen“: Am Handy liest man sie
    // vielleicht später.
    let seite = fs::read_to_string(s.page()).unwrap();
    assert!(seite.starts_with("<!doctype html>"));
    assert!(seite.contains("<p class=\"stand\">Stand: Donnerstag 26.11., "));
    // „Bald fällig“ ist nach Thema gruppiert wie „Offen“: das Thema als Überschrift.
    let bald = &seite[seite.find("Bald fällig").unwrap()..];
    assert!(
        bald.starts_with(
            "Bald fällig</h2>\n<h3>Arbeit <span class=\"yellow\">· wichtig</span></h3>"
        ),
        "{seite}"
    );
    assert!(seite.contains(
        "<span class=\"nr\">1</span><div><span class=\"t\">Präsentation vorbereiten</span><span class=\"meta\"><span class=\"yellow\">fällig Freitag 27.11.</span></span>"
    ), "{seite}");
    assert!(seite.contains("<span class=\"t\">Vertrag prüfen <span class=\"cyan\">@tom</span></span><span class=\"meta\">bei Tom seit 26.11.</span>"));
    assert!(seite.find("Warte auf").unwrap() > seite.find("Bald fällig").unwrap());
    assert!(
        !seite.contains("<script"),
        "ohne Skript, damit auch eine Vorschau sie zeigt"
    );

    // Die Datei für Neues hat nur „Neu“, ganz unten, damit Angehängtes von selbst
    // dort landet.
    let neu = fs::read_to_string(s.away()).unwrap();
    assert!(neu.ends_with("## Neu\n"), "„Neu“ gehört ans Ende:\n{neu}");
    assert!(!neu.contains("Präsentation"));
    assert!(neu.contains("Focus.html"));

    // Am Handy: zwei Zeilen, eine davon ohne Strich, und ein leerer Strich –
    // angehängt, wie es ein Kurzbefehl täte.
    let mut vom_handy = neu.clone();
    vom_handy.push_str("- Trikots bestellen #verein Samstag\nIdee für den Talentpfad\n-\n");
    fs::write(s.away(), vom_handy).unwrap();

    let out = s.ok_away(&[]);
    assert!(out.contains("Von unterwegs:"));
    assert!(
        out.contains("Aufgabe 3: Trikots bestellen · #verein · fällig übermorgen (Samstag 28.11.)")
    );
    assert!(out.contains("Aufgabe 4: Idee für den Talentpfad"));

    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(datei.contains("Trikots bestellen #verein"));
    assert!(datei.contains("Idee für den Talentpfad"));

    assert_eq!(
        fs::read_to_string(s.away()).unwrap(),
        neu,
        "„Neu“ sollte wieder leer sein"
    );
    let seite = fs::read_to_string(s.page()).unwrap();
    assert!(
        seite.contains("<h3>Verein <span class=\"yellow\">· wichtig</span></h3>"),
        "{seite}"
    );
    assert!(seite.contains("<span class=\"t\">Trikots bestellen</span><span class=\"meta\"><span class=\"yellow\">fällig Samstag 28.11.</span>"), "{seite}");

    // Ein zweiter Aufruf legt nichts doppelt an.
    let out = s.ok_away(&[]);
    assert!(!out.contains("Von unterwegs:"));
    assert_eq!(fs::read_to_string(s.file()).unwrap(), datei);
}

#[test]
fn ohne_aenderung_bleibt_die_unterwegs_datei_unberuehrt() {
    let s = Sandbox::new("unterwegs-ruhe");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    s.ok_away(&["+", "Brot", "kaufen"]);
    // Eine andere Uhrzeit allein ist kein Grund zum Schreiben.
    let alt: String = fs::read_to_string(s.page())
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
    fs::write(s.page(), &alt).unwrap();
    let neu = fs::read_to_string(s.away()).unwrap();
    s.ok_away(&["alles"]);
    assert_eq!(fs::read_to_string(s.page()).unwrap(), alt);
    assert_eq!(fs::read_to_string(s.away()).unwrap(), neu);
}

#[test]
fn eine_spieldatei_schreibt_nie_in_die_echte_unterwegs_datei() {
    let s = Sandbox::new("unterwegs-spiel");
    let echt = s.dir.join("echt").join("Focus-neu.md");
    fs::write(
        s.dir.join("einstellungen"),
        format!("unterwegs = {}\n", echt.display()),
    )
    .unwrap();
    s.ok(&["+", "Spielzeug"]);
    assert!(!echt.exists());
    assert!(!echt.parent().unwrap().exists());
}

#[test]
fn ein_verschwundener_ordner_wird_gemeldet_statt_angelegt() {
    let s = Sandbox::new("unterwegs-weg");
    let out = s.ok_away(&["+", "Brot"]);
    assert!(out.contains("Den Ordner für unterwegs gibt es nicht mehr"));
    assert!(!s.dir.join("icloud").exists());
}

#[test]
fn eine_nicht_geladene_icloud_datei_wird_nicht_ueberschrieben() {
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
fn die_unterwegs_datei_wird_eingeschaltet_und_abgeschaltet() {
    let s = Sandbox::new("unterwegs-befehl");
    fs::create_dir_all(s.dir.join("home").join("Documents")).unwrap();
    s.ok_at_home(&["+", "Brot", "kaufen"]);
    let ordner = s.dir.join("home").join("iCloud").join("Focus");
    let out = s.ok_at_home(&["unterwegs", ordner.to_str().unwrap()]);
    assert!(
        out.contains("Focus schreibt jetzt fürs Handy nach"),
        "{out}"
    );
    assert!(out.contains("Focus.html"), "{out}");
    assert!(out.contains("Focus-neu.md"), "{out}");
    assert!(
        fs::read_to_string(ordner.join("Focus.html"))
            .unwrap()
            .contains("<span class=\"t\">Brot kaufen</span>")
    );
    assert!(
        fs::read_to_string(ordner.join("Focus-neu.md"))
            .unwrap()
            .ends_with("## Neu\n")
    );
    let einstellungen = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(einstellungen.contains("unterwegs = ~/iCloud/Focus/Focus-neu.md"));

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
fn die_unterwegs_datei_kann_nicht_die_aufgabendatei_sein() {
    let s = Sandbox::new("unterwegs-gleich");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    s.ok_at_home(&["+", "Brot"]);
    let out = s.run_at_home(&["unterwegs", docs.join("Focus.md").to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Das ist deine Aufgabendatei selbst"));
}

#[test]
fn die_aufgabendatei_zieht_um_und_focus_findet_sie_wieder() {
    let s = Sandbox::new("verschieben");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    s.ok_at_home(&["+", "Brot", "kaufen"]);
    assert!(docs.join("Focus.md").exists());

    let ziel = s.dir.join("home").join("Planung");
    let out = s.ok_at_home(&["datei", "verschieben", ziel.to_str().unwrap()]);
    assert!(out.contains("Deine Aufgaben liegen jetzt in"));
    assert!(!docs.join("Focus.md").exists());
    assert!(ziel.join("Focus.md").exists());
    let einstellungen = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(einstellungen.contains("datei = ~/Planung/Focus.md"));

    let out = s.ok_at_home(&["alles"]);
    assert!(out.contains("Brot kaufen"));
    assert!(
        !docs.join("Focus.md").exists(),
        "der alte Ort darf nicht wieder entstehen"
    );
    assert!(s.ok_at_home(&["hilfe"]).contains("Planung/Focus.md"));

    // Zurück an den Standardort: Die Einstellung verschwindet wieder.
    s.ok_at_home(&["datei", "verschieben", docs.to_str().unwrap()]);
    assert!(docs.join("Focus.md").exists());
    assert!(!s.dir.join("einstellungen").exists());
}

#[test]
fn beim_umziehen_wird_keine_vorhandene_datei_ueberschrieben() {
    let s = Sandbox::new("verschieben-belegt");
    let docs = s.dir.join("home").join("Documents");
    fs::create_dir_all(&docs).unwrap();
    s.ok_at_home(&["+", "Brot"]);
    let ziel = s.dir.join("anderswo");
    fs::create_dir_all(&ziel).unwrap();
    fs::write(ziel.join("Focus.md"), "## Offen\n- Fremd\n").unwrap();

    let out = s.run_at_home(&["datei", "verschieben", ziel.to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Die überschreibe ich nicht"));
    assert_eq!(
        fs::read_to_string(ziel.join("Focus.md")).unwrap(),
        "## Offen\n- Fremd\n"
    );
    assert!(docs.join("Focus.md").exists());
    assert!(!s.dir.join("einstellungen").exists());
}

#[test]
fn mit_spieldatei_wird_nichts_verschoben() {
    let s = Sandbox::new("verschieben-spiel");
    let err = s.fails(&["datei", "verschieben", "/tmp/irgendwo"]);
    assert!(err.contains("Spieldatei"));
}

#[test]
fn ohne_heisst_ueberall_kein_thema() {
    let s = Sandbox::new("ohne");
    s.ok(&["+", "Bericht", "#arbeit"]);
    s.ok(&["+", "Mama", "anrufen"]);
    s.ok(&["+", "Idee", "#ohne"]);

    let out = s.ok(&["#ohne"]);
    assert!(out.contains("#ohne"));
    assert!(out.contains("Mama anrufen"));
    assert!(out.contains("Idee"));
    assert!(!out.contains("Bericht"));

    // Ein Thema geben: Die Aufgabe steht nicht mehr unter #ohne.
    s.ok(&["ändern", "2", "#arbeit"]);
    assert!(!s.ok(&["#ohne"]).contains("Mama anrufen"));
    // #ohne nimmt das Thema wieder weg.
    s.ok(&["ändern", "1", "#ohne"]);
    assert!(s.ok(&["#ohne"]).contains("Bericht"));

    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(
        !datei.to_lowercase().contains("ohne"),
        "„ohne“ darf nicht in der Datei landen:\n{datei}"
    );
    assert!(s.ok(&["themen"]).contains("#ohne"));
    assert!(
        s.fails(&["themen", "umbenennen", "arbeit", "ohne"])
            .contains("„Ohne“ ist vergeben")
    );
    assert!(s.fails(&["+", "#ohne"]).contains("Da fehlt noch"));
}

#[test]
fn ohne_in_einer_von_hand_geaenderten_datei_wird_kein_thema() {
    let s = Sandbox::new("ohne-von-hand");
    fs::write(
        s.file(),
        "## Themen\n1. Ohne\n2. Arbeit\n---\n\n## Offen\n- [ ] Brot #ohne\n- [ ] Bericht #arbeit\n",
    )
    .unwrap();
    let out = s.ok(&["#ohne"]);
    assert!(out.contains("Brot"));
    assert!(!out.contains("Bericht"));
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(!datei.contains("#ohne"));
    assert!(!datei.contains("1. Ohne"));
    assert!(datei.contains("## Themen\n- Arbeit"));
}

#[test]
fn ohne_ohne_aufgaben_ohne_thema() {
    let s = Sandbox::new("ohne-leer");
    s.ok(&["+", "Bericht", "#arbeit"]);
    assert!(
        s.ok(&["#ohne"])
            .contains("Alle offenen Aufgaben haben ein Thema.")
    );
}

#[test]
fn die_anleitung_zeigt_den_passenden_abschnitt() {
    let s = Sandbox::new("anleitung");
    let out = s.ok(&["anleitung", "aufraeumen"]);
    assert!(out.contains("Einmal pro Woche: aufräumen"));
    assert!(out.contains("focus aufräumen"));
    assert!(!out.contains("```"));
    assert!(!out.contains("ALLE BEFEHLE"));
    // Lesen legt keine Aufgabendatei an.
    assert!(!s.file().exists());

    let out = s.ok(&["anleitung", "gibtsnicht"]);
    assert!(out.contains("Zu „gibtsnicht“ steht nichts in der Anleitung"));
    assert!(out.contains("Typische Situationen"));

    let alles = s.ok(&["anleitung"]);
    assert!(alles.contains("ALLE BEFEHLE"));
    assert!(alles.contains("LIZENZ"));
}

#[test]
fn notizen_aufschreiben_aendern_loeschen_und_zeigen() {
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

    // In den Listen nur ein Zeichen, nicht die Notiz selbst.
    let alles = s.ok(&["#arbeit"]);
    assert!(alles.contains("Website-Relaunch ↗"));
    assert!(!alles.contains("figma"));
    assert!(s.ok(&["#ohne"]).contains("Mama anrufen ✎"));

    // In der Datei eingerückt unter der Aufgabe.
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(datei.contains(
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
fn notizen_bleiben_beim_aendern_archivieren_und_wiederholen() {
    let s = Sandbox::new("notizen-bleiben");
    s.ok(&["+", "Wochenplan", "#arbeit", "jeden", "freitag"]);
    s.ok(&["notiz", "1", "Vorlage", "https://docs.example.org/plan"]);
    s.ok(&["ändern", "1", "Wochenplan", "schreiben"]);
    s.ok(&["heute", "1"]);
    assert!(
        s.ok(&["1"])
            .contains("1.1  Vorlage https://docs.example.org/plan")
    );

    // Beim Abhaken kommt die nächste Wiederholung mit derselben Notiz.
    let out = s.ok(&["fertig", "1"]);
    assert!(out.contains("Nächstes Mal: Aufgabe"));
    let datei = fs::read_to_string(s.file()).unwrap();
    assert_eq!(
        datei
            .matches("  Vorlage https://docs.example.org/plan")
            .count(),
        2
    );
}

#[test]
fn eingerueckte_zeilen_von_hand_werden_notizen() {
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
    let thema = s.ok(&["#arbeit"]);
    assert!(thema.contains("NOTIZEN"));
    assert!(thema.contains("#arbeit.1  Wiki: https://wiki.example.org"));
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(
        !datei.contains("## Notizen"),
        "nichts darf nach „Notizen“ wandern:\n{datei}"
    );
    assert!(datei.contains("- Arbeit\n  Wiki: https://wiki.example.org\n"));
}

#[test]
fn themen_mit_notizen_bleiben_und_ziehen_beim_umbenennen_mit() {
    let s = Sandbox::new("notizen-themen");
    s.ok(&["+", "A", "#eins"]);
    s.ok(&["+", "B", "#zwei"]);
    s.ok(&["+", "C", "#drei"]);
    s.ok(&["+", "D", "#vier"]);
    // „Vier“ steht unter der Linie; mit Notiz bleibt es, auch ohne Aufgaben.
    s.ok(&["notiz", "#vier", "Idee", "für", "später"]);
    s.ok(&["streichen", "4"]);
    assert!(s.ok(&["themen"]).contains("#vier"));

    s.ok(&["themen", "umbenennen", "vier", "garten"]);
    assert!(
        s.ok(&["notiz", "#garten"])
            .contains("#garten.1  Idee für später")
    );
    s.ok(&["notiz", "#garten.1", "löschen"]);
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(!datei.contains("Idee für später"));
}

#[test]
fn links_werden_geoeffnet() {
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
    // Zwei Links, kein Terminal zum Fragen: Focus nennt beide.
    let out = run(&["öffnen", "1"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("2 Links"));
    assert!(err.contains("https://example.org/artikel"));
}

#[test]
fn notizen_stehen_in_der_unterwegs_datei() {
    let s = Sandbox::new("notizen-unterwegs");
    fs::create_dir_all(s.dir.join("icloud")).unwrap();
    s.ok_away(&["+", "Bericht", "#arbeit"]);
    s.ok_away(&["notiz", "1", "Gliederung", "im", "Wiki"]);
    s.ok_away(&["notiz", "#arbeit", "Wiki:", "https://wiki.example.org"]);
    let seite = fs::read_to_string(s.page()).unwrap();
    assert!(
        seite.contains(
            "<span class=\"t\">Bericht</span><span class=\"note\">Gliederung im Wiki</span>"
        ),
        "{seite}"
    );
    assert!(seite.contains(
        "<h3>Arbeit <span class=\"yellow\">· wichtig</span></h3>\n<p class=\"topic-note\">Wiki: <a href=\"https://wiki.example.org\">https://wiki.example.org</a></p>"
    ), "{seite}");
}

#[test]
fn suche_findet_auch_in_notizen_und_im_archiv() {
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
fn dateien_aus_der_zeit_als_focus_noch_fokus_hiess_werden_weiter_benutzt() {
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
fn neue_installationen_sprechen_englisch() {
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
    // Keine Einstellung nötig: Englisch ist der Standard.
    assert!(!s.dir.join("einstellungen").exists());
}

#[test]
fn eine_deutsche_aufgabendatei_bleibt_deutsch() {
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
    let einstellungen = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(einstellungen.contains("sprache = de"));
}

#[test]
fn beim_sprachwechsel_geht_nichts_verloren() {
    let s = Sandbox::new("sprachwechsel");
    s.ok(&["+", "Präsentation", "#arbeit", "morgen", "@tom"]);
    s.ok(&["+", "Wochenplan", "#arbeit", "jeden", "montag"]);
    s.ok(&["notiz", "1", "https://example.org"]);
    s.ok(&["abgeben", "1", "@tom"]);
    s.ok(&["+", "Brot"]);
    s.ok(&["fertig", "3"]);
    let deutsch = fs::read_to_string(s.file()).unwrap();

    // Auf Englisch gelesen und geschrieben …
    let out = s.ok_lang("en", &["all"]);
    assert!(
        out.contains("weekly plan") || out.contains("Wochenplan"),
        "{out}"
    );
    let englisch = fs::read_to_string(s.file()).unwrap();
    assert!(englisch.contains("## Waiting for\n- [ ] Präsentation #arbeit @tom  [No. 1 · due 2026-11-27 · waiting for @tom · since 2026-11-26]\n  https://example.org\n"), "{englisch}");
    assert!(englisch.contains("· every week]"));
    assert!(englisch.contains("done 2026-11-26"));
    // … und zurück auf Deutsch: wieder genau dieselbe Datei.
    s.ok(&["alles"]);
    assert_eq!(fs::read_to_string(s.file()).unwrap(), deutsch);
}

#[test]
fn englische_befehle_und_termine_gehen_immer() {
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
fn auf_englisch_gelten_englische_kuerzel_nicht_deutsche() {
    let s = Sandbox::new("kuerzel");
    // „do“ ist auf Englisch ein Wort, kein Donnerstag.
    let out = s.ok_lang("en", &["+", "things", "to", "do"]);
    assert!(out.contains("Task 1: things to do · no topic"), "{out}");
    let out = s.ok_lang("en", &["+", "call", "Anna", "on", "friday"]);
    assert!(out.contains("due tomorrow (Friday, Nov 27)"), "{out}");
    let out = s.ok_lang("en", &["+", "plan", "every", "2", "weeks", "on", "monday"]);
    assert!(out.contains("↻ every 2 weeks on Monday"), "{out}");
}

#[test]
fn die_englische_unterwegs_datei_hat_new_am_ende() {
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
    let seite = fs::read_to_string(s.page()).unwrap();
    assert!(seite.contains("<html lang=\"en\">"));
    assert!(
        seite.contains("<p class=\"stand\">As of: Thursday, Nov 26, "),
        "{seite}"
    );
    let file = s.dir.join("icloud").join("Focus-new.md");
    let neu = fs::read_to_string(&file).unwrap();
    assert!(neu.starts_with("# Focus · new\n"), "{neu}");
    assert!(neu.ends_with("## New\n"));
    fs::write(&file, neu + "order jerseys #club friday\n").unwrap();
    let out = run(&[]);
    assert!(out.contains("From your phone:"), "{out}");
    assert!(out.contains("Task 2: order jerseys · #club"));
    assert!(fs::read_to_string(&file).unwrap().ends_with("## New\n"));
}

#[test]
fn die_anleitung_gibt_es_in_beiden_sprachen() {
    let s = Sandbox::new("anleitung-englisch");
    let out = s.ok_lang("en", &["manual", "review"]);
    assert!(out.contains("Once a week: review"), "{out}");
    assert!(!out.contains("aufräumen"));
    let alles = s.ok_lang("en", &["manual"]);
    assert!(alles.contains("ALL COMMANDS"));
    assert!(!alles.contains("Command  "));
    assert!(
        s.ok(&["anleitung", "aufraeumen"])
            .contains("Einmal pro Woche: aufräumen")
    );
}

#[test]
fn die_hoechstzahlen_kommen_aus_den_einstellungen() {
    let s = Sandbox::new("hoechstzahlen");
    fs::write(s.dir.join("einstellungen"), "heute = 2\nwichtig = 1\n").unwrap();
    s.ok(&["+", "A", "#eins"]);
    s.ok(&["+", "B", "#zwei"]);
    s.ok(&["+", "C", "#eins"]);
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(
        datei.contains("## Themen\n- Eins\n---\n- Zwei\n"),
        "{datei}"
    );
    s.ok(&["heute", "1", "3"]);
    let err = s.fails(&["heute", "2"]);
    assert!(err.contains("Auf heute stehen schon 2 Aufgaben"), "{err}");
    assert!(s.ok(&["themen"]).contains("Welche 1 wichtig sind"));
    let err = s.fails(&["themen", "ordnen", "1", "2"]);
    assert!(err.contains("Höchstens 1 Themen"), "{err}");

    // Unsinnige Werte gelten nicht: Dann bleibt es bei drei.
    fs::write(s.dir.join("einstellungen"), "heute = 0\nwichtig = 50\n").unwrap();
    s.ok(&["heute", "2"]);
    assert!(s.ok(&[]).contains("0 von 3 erledigt"));
}

#[test]
fn wer_ohne_terminal_etwas_unwichtigeres_auf_heute_legt_bekommt_einen_hinweis() {
    let s = Sandbox::new("fokus-hinweis");
    s.ok(&["+", "Steuer", "#arbeit", "morgen"]);
    s.ok(&["+", "Website", "#arbeit"]);
    s.ok(&["+", "Keller", "ausmisten"]);
    // Was Focus morgens schon vorgeschlagen hat, kommt erst wieder herunter.
    for nr in ["1", "2"] {
        s.run_on("2026-11-26", &["später", nr]);
    }
    let out = s.ok(&["heute", "3"]);
    assert!(out.contains("Aufgabe 3 steht jetzt auf heute"), "{out}");
    assert!(
        out.contains("Hinweis: 2 wichtigere Aufgaben sind offen, etwa 1, 2."),
        "{out}"
    );
    // Was im selben Befehl mit auf heute kommt, zählt nicht als wichtiger.
    s.ok(&["später", "3"]);
    for nr in ["1", "2"] {
        s.run_on("2026-11-26", &["später", nr]);
    }
    let out = s.ok(&["heute", "1", "2", "3"]);
    assert!(!out.contains("Hinweis"), "{out}");
    // Für die wichtigste gibt es nichts Wichtigeres: kein Hinweis.
    s.ok(&["später", "1"]);
    assert!(!s.ok(&["heute", "1"]).contains("Hinweis"));
}

#[test]
fn ohne_wochenende_ist_montag_am_freitag_schon_dringend() {
    let s = Sandbox::new("wochenende");
    // Freitag, 27.11.: Montag ist drei Tage weg, mit Wochenende also nicht dringend.
    s.ok_on("2026-11-27", &["+", "Bericht", "#arbeit", "montag"]);
    s.ok_on("2026-11-27", &["+", "Mama", "anrufen", "montag"]);
    let heute = s.ok_on("2026-11-27", &[]);
    assert!(!heute.contains("DRINGEND, ABER NICHT WICHTIG"), "{heute}");

    fs::write(s.dir.join("einstellungen"), "wochenende = nein\n").unwrap();
    let ohne = s.ok_on("2026-11-27", &[]);
    assert!(ohne.contains("DRINGEND, ABER NICHT WICHTIG"), "{ohne}");
    assert!(ohne.contains("Mama anrufen"));
}

/// Ein kleiner WebDAV-Server für die Tests, der sich wie eine Nextcloud verhält:
/// Passwort, ETag, `If-Match` und `If-None-Match`, bei Freigaben
/// `X-Requested-With` für alles außer GET.
mod dav {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct State {
        files: HashMap<String, (String, u32)>,
        version: u32,
        /// Beim nächsten GET der Datei für Neues hängt „das Handy“ das hier an.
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
        /// `login`: „benutzer:passwort“, das der Server verlangt. `share`: verlangt
        /// `X-Requested-With` wie die Freigabe-Adresse einer Nextcloud.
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

        /// Wie das Handy: eine Zeile anhängen.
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
                        // Geliefert wird noch der Stand davor, mit dem alten ETag.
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

/// Mit Spieldatei und einem Link für unterwegs.
fn with_link(s: &Sandbox, link: &str, args: &[&str]) -> String {
    let out = s
        .command("2026-11-26", args)
        .env("FOCUS_DATEI", s.file())
        .env("FOCUS_UNTERWEGS", link)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "focus {args:?} schlug fehl:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

const INBOX: &str = "/public.php/dav/files/AbC123/Focus-neu.md";
const PAGE: &str = "/public.php/dav/files/AbC123/Focus.html";

#[test]
fn ein_freigabelink_bekommt_die_seite_und_bringt_neues_mit() {
    let s = Sandbox::new("link");
    let server = dav::Server::start(Some("anonymous:geheim"), true);
    fs::write(s.dir.join("einstellungen"), "unterwegs-passwort = geheim\n").unwrap();
    let link = format!("{}/s/AbC123", server.url);

    let out = with_link(&s, &link, &["+", "Brot", "kaufen"]);
    assert!(
        !out.contains("Verbindung") && !out.contains("Passwort"),
        "{out}"
    );
    let neu = server.get(INBOX).expect("Datei für Neues auf dem Server");
    assert!(neu.ends_with("## Neu\n"), "{neu}");
    assert!(
        server
            .get(PAGE)
            .unwrap()
            .contains("<span class=\"t\">Brot kaufen</span>")
    );

    // Am Handy angehängt. Der nächste Abgleich holt es und leert die Datei.
    server.append(INBOX, "- Milch #haus\n");
    with_link(&s, &link, &[]);
    assert_eq!(server.get(INBOX).unwrap(), neu);
    // Der Aufruf danach übernimmt es; die Seite auf dem Server zeigt es.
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
    // Nichts doppelt.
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
fn was_das_handy_waehrend_des_abgleichs_anhaengt_geht_nicht_verloren() {
    let s = Sandbox::new("link-gleichzeitig");
    let server = dav::Server::start(None, true);
    let link = format!("{}/s/AbC123", server.url);
    with_link(&s, &link, &["+", "Brot"]);
    server.append(INBOX, "- Milch\n");
    // Zwischen Holen und Leeren hängt das Handy noch etwas an: Focus leert nicht.
    server.race_once("- Eier\n");
    with_link(&s, &link, &[]);
    let neu = server.get(INBOX).unwrap();
    assert!(neu.contains("- Milch") && neu.contains("- Eier"), "{neu}");
    with_link(&s, &link, &[]);
    let out = with_link(&s, &link, &[]);
    assert!(out.contains("Aufgabe 2: Milch"), "{out}");
    assert!(out.contains("Aufgabe 3: Eier"), "{out}");
    let datei = fs::read_to_string(s.file()).unwrap();
    assert_eq!(datei.matches("Milch").count(), 1);
    assert_eq!(datei.matches("Eier").count(), 1);
}

#[test]
fn ein_falsches_passwort_und_keine_verbindung_werden_gemeldet() {
    let s = Sandbox::new("link-fehler");
    let server = dav::Server::start(Some("anonymous:geheim"), true);
    fs::write(s.dir.join("einstellungen"), "unterwegs-passwort = falsch\n").unwrap();
    let link = format!("{}/s/AbC123", server.url);
    with_link(&s, &link, &["+", "Brot"]);
    // Der Abgleich läuft nach dem Aufruf; gemeldet wird beim nächsten.
    let out = with_link(&s, &link, &[]);
    assert!(out.contains("nimmt das Passwort nicht an"), "{out}");
    assert!(server.get(PAGE).is_none());

    let s = Sandbox::new("link-offline");
    with_link(&s, "http://127.0.0.1:1/s/AbC123", &["+", "Brot"]);
    let out = with_link(&s, "http://127.0.0.1:1/s/AbC123", &[]);
    assert!(out.contains("Keine Verbindung zu 127.0.0.1:1"), "{out}");
    // Die Arbeit geht trotzdem weiter.
    assert!(fs::read_to_string(s.file()).unwrap().contains("Brot"));
}

#[test]
fn ein_webdav_ordner_mit_benutzer_und_passwort() {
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
fn ein_link_wird_eingerichtet_abgeglichen_und_abgeschaltet() {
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
    let einstellungen = fs::read_to_string(s.dir.join("einstellungen")).unwrap();
    assert!(einstellungen.contains(&format!("unterwegs = {link}/Focus-neu.md")));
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
    // Sofort abgleichen übernimmt gleich im selben Aufruf.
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
fn ein_link_mit_falschem_passwort_wird_nicht_gespeichert() {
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
fn aus_dem_archiv_wird_endgueltig_geloescht() {
    let s = Sandbox::new("archiv-loeschen");
    s.ok(&["+", "Brot", "kaufen"]);
    s.ok(&["+", "Steuer", "#arbeit"]);
    s.ok(&["+", "Keller"]);
    s.ok(&["notiz", "1", "beim Bäcker"]);
    s.ok(&["fertig", "1"]);
    s.ok(&["streichen", "2"]);

    let out = s.ok(&["archiv", "löschen", "1"]);
    assert!(out.contains("Endgültig gelöscht: Brot kaufen"), "{out}");
    let datei = fs::read_to_string(s.file()).unwrap();
    assert!(!datei.contains("Brot kaufen") && !datei.contains("beim Bäcker"));
    assert!(
        s.fails(&["zurück", "1"])
            .contains("Im Archiv gibt es keine Aufgabe 1")
    );
    // Offenes lässt sich so nicht löschen.
    assert!(
        s.fails(&["archiv", "löschen", "3"])
            .contains("Im Archiv gibt es keine Aufgabe 3")
    );

    // Alles auf einmal nur mit Rückfrage im Terminal.
    let err = s.fails(&["archiv", "leeren"]);
    assert!(err.contains("nur im Terminal"), "{err}");
    assert!(s.ok(&["archiv"]).contains("Steuer"));

    // Auf Englisch heißen die Wörter anders.
    let out = s.ok_lang("en", &["archive", "delete", "2"]);
    assert!(out.contains("Deleted for good: Steuer"), "{out}");
    assert!(s.ok(&["archiv"]).contains("Im Archiv ist nichts."));
    assert!(s.ok(&["alles"]).contains("Keller"));
}

#[test]
fn alles_zeigt_wirklich_alles_mit_anzahl() {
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
fn termine_nach_tagen() {
    let s = Sandbox::new("termine");
    s.ok_on("2026-11-20", &["+", "Steuer abgeben #arbeit 24.11."]);
    s.ok(&["+", "Reisekosten morgen"]);
    s.ok(&["+", "Website-Texte #arbeit 1.12."]);
    s.ok(&["+", "Trikots bestellen 12.12."]);
    s.ok(&["+", "Fotos schicken 30.11."]);
    s.ok(&["abgeben", "5", "@anna"]);
    s.ok(&["+", "Keller ausmisten"]);

    let out = s.ok(&["termine"]);
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} fehlt:\n{out}"));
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
        assert!(unicode_width(line) <= 80, "zu breit: {line}");
    }

    let en = s.ok_lang("en", &["agenda"]);
    assert!(en.contains("TOMORROW") && en.contains("with @anna"), "{en}");
}

#[test]
fn planen_zeigt_die_kandidaten_nach_faelligkeit() {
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
    let at = |w: &str| out.find(w).unwrap_or_else(|| panic!("{w} fehlt:\n{out}"));
    assert!(at("Plan für heute") < at("WICHTIG UND DRINGEND"));
    assert!(at("WICHTIG UND DRINGEND") < at("Präsentation"));
    assert!(at("WICHTIG, OHNE EILE") < at("Strategie"));
    assert!(at("DRINGEND, NICHT WICHTIG") < at("Reisekosten"));
    assert!(at("NACHHAKEN") < at("Fotos schicken"));
    assert!(out.contains("1 weder noch"), "{out}");
    assert!(!out.contains("Keller"), "{out}");
    assert!(out.contains("focus heute <Nr>"), "{out}");
    // In jeder Gruppe nach Fälligkeit; später Fälliges nur gezählt.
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
