//! Unterwegs über einen Link statt eines Sync-Ordners: ein Nextcloud-Freigabelink
//! (`https://cloud…/s/TOKEN`) oder ein WebDAV-Ordner mit Benutzer und Passwort.
//!
//! Focus arbeitet dabei mit lokalen Kopien neben den Einstellungen: Die Seite
//! und die Datei für Neues schreibt es wie bei einem Ordner, nur eben dorthin.
//! Nach jedem Aufruf gleicht ein zweiter Focus-Prozess im Hintergrund ab, damit
//! niemand auf das Netz wartet:
//!
//! 1. Die Datei für Neues vom Server holen. Stehen unter „Neu“ Zeilen, leert
//!    Focus sie auf dem Server – nur, wenn sie seit dem Holen niemand geändert
//!    hat (`If-Match`) – und legt die Zeilen in den lokalen Eingang.
//! 2. `Focus.html` hochladen, wenn sie sich seit dem letzten Mal geändert hat.
//!
//! Beim nächsten Aufruf übernimmt Focus die Zeilen aus dem Eingang wie aus der
//! Datei für Neues. Was beim Abgleich schiefging, steht in einer Statusdatei und
//! erscheint beim nächsten Aufruf als Hinweis.
//!
//! Für die Anfragen ruft Focus `curl` auf. Adresse und Zugangsdaten gehen über
//! die Standardeingabe an curl, damit sie nicht in der Prozessliste stehen.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::{away, config, tr, trs};

pub const USER_KEY: &str = "unterwegs-benutzer";
pub const PASSWORD_KEY: &str = "unterwegs-passwort";

/// Ein Link, wie er in den Einstellungen steht, aufgelöst für WebDAV.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// Wie eingegeben, mit Dateinamen: so steht es in den Einstellungen.
    pub configured: String,
    /// Der WebDAV-Ordner, mit `/` am Ende.
    pub base: String,
    /// Der Name der Datei für Neues.
    pub inbox: String,
    /// Ein Nextcloud-Freigabelink (sonst ein WebDAV-Ordner).
    pub share: bool,
}

pub fn is_url(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    s.starts_with("https://") || s.starts_with("http://")
}

impl Link {
    /// Aus dem eingetippten oder gespeicherten Link. Ohne Dateinamen am Ende
    /// bekommt er den üblichen Namen der Datei für Neues.
    pub fn parse(input: &str) -> Option<Link> {
        let input = input.trim();
        if !is_url(input) {
            return None;
        }
        // Anker und Parameter gehören nicht zum Ort.
        let url = input.split(['#', '?']).next().unwrap_or(input);
        let url = url.trim_end_matches('/');
        let (folder, inbox) = match url.rsplit_once('/') {
            Some((folder, last)) if is_inbox_name(last) && !folder.ends_with(":/") => {
                (folder.to_string(), last.to_string())
            }
            _ => (url.to_string(), away::file_name().to_string()),
        };
        let (base, share) = match share_parts(&folder) {
            Some((server, token)) => (format!("{server}/public.php/dav/files/{token}/"), true),
            None => (format!("{folder}/"), false),
        };
        Some(Link {
            configured: format!("{folder}/{inbox}"),
            base,
            inbox,
            share,
        })
    }

    /// Was am Handy abgerufen wird: die Seite und die Datei für Neues.
    pub fn page_url(&self) -> String {
        format!("{}{}", self.base, away::PAGE_NAME)
    }

    pub fn inbox_url(&self) -> String {
        format!("{}{}", self.base, self.inbox)
    }

    /// Für Anzeigen: der Link ohne den Dateinamen.
    pub fn shown(&self) -> &str {
        self.configured
            .rsplit_once('/')
            .map(|(f, _)| f)
            .unwrap_or(&self.configured)
    }
}

fn is_inbox_name(s: &str) -> bool {
    let s = s.to_lowercase();
    (s.ends_with(".md") || s.ends_with(".txt")) && !s.contains(':')
}

/// `https://cloud.example.org/s/TOKEN` oder `…/index.php/s/TOKEN` → Server und Token.
fn share_parts(url: &str) -> Option<(String, String)> {
    let (server, token) = url
        .rsplit_once("/index.php/s/")
        .or_else(|| url.rsplit_once("/s/"))?;
    let token = token.split('/').next().unwrap_or("");
    let ok = !token.is_empty() && token.chars().all(|c| c.is_ascii_alphanumeric());
    (ok && server.contains("://")).then(|| (server.to_string(), token.to_string()))
}

/// Wo Focus die lokalen Kopien hält: neben den Einstellungen.
pub fn cache_dir() -> PathBuf {
    config::path()
        .parent()
        .unwrap_or(Path::new("."))
        .join("unterwegs")
}

/// Die lokale Kopie der Datei für Neues. Den Ordner legt Focus an.
pub fn local_inbox(link: &Link) -> PathBuf {
    let dir = cache_dir();
    let _ = fs::create_dir_all(&dir);
    dir.join(&link.inbox)
}

fn spool() -> PathBuf {
    cache_dir().join("eingang.txt")
}

fn status_file() -> PathBuf {
    cache_dir().join("status")
}

fn uploaded_marker() -> PathBuf {
    cache_dir().join(".hochgeladen.html")
}

/// Zugangsdaten aus den Einstellungen.
#[derive(Default, Clone)]
pub struct Login {
    pub user: Option<String>,
    pub password: Option<String>,
}

impl Login {
    pub fn configured() -> Login {
        Login {
            user: config::get_str(USER_KEY),
            password: config::get_str(PASSWORD_KEY),
        }
    }

    /// Für curl: Ein Freigabelink meldet sich als „anonymous“ mit dem Passwort
    /// der Freigabe an.
    fn credentials(&self, link: &Link) -> Option<String> {
        match (&self.user, &self.password) {
            (_, Some(p)) if link.share => Some(format!("anonymous:{p}")),
            (Some(u), Some(p)) => Some(format!("{u}:{p}")),
            (Some(u), None) => Some(format!("{u}:")),
            _ => None,
        }
    }
}

struct Response {
    code: u16,
    body: String,
    etag: Option<String>,
}

enum Body<'a> {
    None,
    Put {
        text: &'a str,
        kind: &'a str,
        condition: Condition,
    },
}

/// Nur schreiben, wenn die Datei noch so ist wie beim Holen, oder es sie noch nicht gibt.
enum Condition {
    Always,
    Unchanged(String),
    Missing,
}

/// Ein Text für curls Konfiguration: in Anführungszeichen, `\` und `"` maskiert.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Das letzte ETag aus den Kopfzeilen (nach einem „100 Continue“ kommen zwei Blöcke).
fn etag_in(headers: &str) -> Option<String> {
    headers
        .lines()
        .rev()
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim()
                .eq_ignore_ascii_case("etag")
                .then(|| v.trim().to_string())
        })
        .find(|v| !v.is_empty())
}

fn request(link: &Link, login: &Login, url: &str, body: Body) -> Result<Response, String> {
    let dir = cache_dir();
    fs::create_dir_all(&dir).map_err(|e| crate::setup::cant_create(&dir, &e))?;
    let id = std::process::id();
    let out = dir.join(format!(".antwort-{id}"));
    let head = dir.join(format!(".kopf-{id}"));
    let send = dir.join(format!(".senden-{id}"));

    let mut conf = format!("url = {}\n", quote(url));
    if let Some(c) = login.credentials(link) {
        conf.push_str(&format!("user = {}\n", quote(&c)));
    }
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--max-time", "20", "-K", "-", "-H", "Expect:"])
        .arg("-o")
        .arg(&out)
        .arg("-D")
        .arg(&head)
        .args(["-w", "%{http_code}"]);
    if link.share {
        cmd.args(["-H", "X-Requested-With: XMLHttpRequest"]);
    }
    if let Body::Put {
        text,
        kind,
        condition,
    } = &body
    {
        fs::write(&send, text).map_err(|e| e.to_string())?;
        cmd.arg("-T")
            .arg(&send)
            .args(["-H", &format!("Content-Type: {kind}")]);
        match condition {
            Condition::Always => {}
            Condition::Unchanged(etag) => {
                cmd.args(["-H", &format!("If-Match: {etag}")]);
            }
            Condition::Missing => {
                cmd.args(["-H", "If-None-Match: *"]);
            }
        }
    }
    let result = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(conf.as_bytes())?;
            }
            child.wait_with_output()
        });
    let read = |p: &Path| fs::read_to_string(p).unwrap_or_default();
    let response = match result {
        Err(e) if e.kind() == ErrorKind::NotFound => Err(tr!(
            "Für den Link braucht Focus das Programm curl, es fehlt aber.",
            "For the link, Focus needs the program curl, but it's missing."
        )),
        Err(e) => Err(e.to_string()),
        Ok(o) if !o.status.success() => {
            let err = String::from_utf8_lossy(&o.stderr);
            let err = err.trim().trim_start_matches("curl: ");
            Err(tr!(
                "Keine Verbindung zu {}: {err}",
                "No connection to {}: {err}",
                host(url)
            ))
        }
        Ok(o) => Ok(Response {
            code: String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse()
                .unwrap_or(0),
            body: read(&out),
            etag: etag_in(&read(&head)),
        }),
    };
    for p in [&out, &head, &send] {
        let _ = fs::remove_file(p);
    }
    response
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split('/').next().unwrap_or(rest)
}

/// Ein Fehler zu einem Statuscode, verständlich formuliert.
fn http_error(link: &Link, code: u16, url: &str) -> String {
    match code {
        401 | 403 if link.share => tr!(
            "Der Freigabelink nimmt das Passwort nicht an, oder die Freigabe erlaubt kein Bearbeiten. Neu einrichten: focus unterwegs <link>",
            "The share link doesn't accept the password, or the share doesn't allow editing. Set it up again: focus mobile <link>"
        ),
        401 | 403 => tr!(
            "Der Server nimmt Benutzer oder Passwort nicht an. Neu einrichten: focus unterwegs <link>",
            "The server doesn't accept the user or password. Set it up again: focus mobile <link>"
        ),
        404 => tr!(
            "Den Ordner gibt es auf dem Server nicht: {}",
            "The folder doesn't exist on the server: {}",
            link.shown()
        ),
        _ => tr!(
            "Der Server antwortet mit {code} auf {}",
            "The server answers {code} to {}",
            url
        ),
    }
}

fn ok(code: u16) -> bool {
    (200..300).contains(&code)
}

/// Prüft beim Einrichten, ob der Link geht, und legt die Datei für Neues an.
pub fn check(link: &Link, login: &Login) -> Result<(), String> {
    let url = link.inbox_url();
    let r = request(link, login, &url, Body::None)?;
    match r.code {
        c if ok(c) => Ok(()),
        404 => {
            let text = away::render_inbox(&[]);
            let r = request(
                link,
                login,
                &url,
                Body::Put {
                    text: &text,
                    kind: "text/markdown; charset=utf-8",
                    condition: Condition::Missing,
                },
            )?;
            if ok(r.code) || r.code == 412 {
                Ok(())
            } else {
                Err(http_error(link, r.code, &url))
            }
        }
        c => Err(http_error(link, c, &url)),
    }
}

/// Was ein Abgleich gebracht hat.
#[derive(Default, Debug)]
pub struct Report {
    /// So viele Zeilen kamen vom Handy in den Eingang.
    pub fetched: usize,
    pub uploaded: bool,
    /// Ein anderer Abgleich lief schon.
    pub skipped: bool,
}

/// Sperre, damit nie zwei Abgleiche gleichzeitig laufen. Eine Sperre, die älter
/// als zwei Minuten ist, stammt von einem abgebrochenen Abgleich.
struct Lock(PathBuf);

impl Lock {
    fn take(path: PathBuf, stale: Duration) -> Option<Lock> {
        for _ in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(_) => return Some(Lock(path)),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let old = fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| SystemTime::now().duration_since(t).ok())
                        .is_some_and(|age| age > stale);
                    if !old {
                        return None;
                    }
                    let _ = fs::remove_file(&path);
                }
                Err(_) => return None,
            }
        }
        None
    }

    /// Wartet kurz: Der Eingang ist nur für Augenblicke gesperrt.
    fn wait(path: PathBuf) -> Option<Lock> {
        for _ in 0..150 {
            if let Some(l) = Lock::take(path.clone(), Duration::from_secs(30)) {
                return Some(l);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn spool_lock() -> PathBuf {
    cache_dir().join(".eingang.sperre")
}

/// Gleicht jetzt ab: Neues holen, die Seite hochladen.
pub fn sync(link: &Link, login: &Login) -> Result<Report, String> {
    let dir = cache_dir();
    fs::create_dir_all(&dir).map_err(|e| crate::setup::cant_create(&dir, &e))?;
    let Some(_lock) = Lock::take(dir.join(".abgleich.sperre"), Duration::from_secs(120)) else {
        return Ok(Report {
            skipped: true,
            ..Report::default()
        });
    };
    let mut report = Report::default();

    // 1. Neues vom Handy holen.
    let url = link.inbox_url();
    let r = request(link, login, &url, Body::None)?;
    let empty = away::render_inbox(&[]);
    if ok(r.code) {
        let lines = away::new_lines(&r.body);
        if !lines.is_empty() || r.body != empty {
            let condition = match r.etag {
                Some(e) => Condition::Unchanged(e),
                None => Condition::Always,
            };
            let w = request(
                link,
                login,
                &url,
                Body::Put {
                    text: &empty,
                    kind: "text/markdown; charset=utf-8",
                    condition,
                },
            )?;
            // 412: Das Handy hat gerade etwas angehängt. Nächstes Mal.
            if ok(w.code) {
                if !lines.is_empty() {
                    append_spool(&lines)?;
                }
                report.fetched = lines.len();
            } else if w.code != 412 {
                return Err(http_error(link, w.code, &url));
            }
        }
    } else if r.code == 404 {
        let w = request(
            link,
            login,
            &url,
            Body::Put {
                text: &empty,
                kind: "text/markdown; charset=utf-8",
                condition: Condition::Missing,
            },
        )?;
        if !ok(w.code) && w.code != 412 {
            return Err(http_error(link, w.code, &url));
        }
    } else {
        return Err(http_error(link, r.code, &url));
    }

    // 2. Die Seite hochladen, wenn sie neu ist.
    let page = dir.join(away::PAGE_NAME);
    if let Ok(html) = fs::read_to_string(&page)
        && fs::read_to_string(uploaded_marker()).ok().as_deref() != Some(html.as_str())
    {
        let url = link.page_url();
        let w = request(
            link,
            login,
            &url,
            Body::Put {
                text: &html,
                kind: "text/html; charset=utf-8",
                condition: Condition::Always,
            },
        )?;
        if !ok(w.code) {
            return Err(http_error(link, w.code, &url));
        }
        let _ = fs::write(uploaded_marker(), &html);
        report.uploaded = true;
    }
    Ok(report)
}

/// Zeilen vom Handy in den lokalen Eingang, bis Focus sie übernimmt.
fn append_spool(lines: &[String]) -> Result<(), String> {
    let _lock = Lock::wait(spool_lock()).ok_or_else(|| {
        tr!(
            "Der lokale Eingang ist gesperrt.",
            "The local inbox is locked."
        )
    })?;
    let mut text = lines.join("\n");
    text.push('\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(spool())
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| e.to_string())
}

/// Vor dem Abholen: Was der letzte Abgleich geholt hat, kommt unter „Neu“ in
/// die lokale Datei für Neues. Ist der Eingang gerade gesperrt, beim nächsten Mal.
pub fn take_spool(inbox: &Path) -> Result<(), String> {
    let Some(_lock) = Lock::take(spool_lock(), Duration::from_secs(30)) else {
        return Ok(());
    };
    let lines = match fs::read_to_string(spool()) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    if lines.trim().is_empty() {
        let _ = fs::remove_file(spool());
        return Ok(());
    }
    let mut text = fs::read_to_string(inbox).unwrap_or_else(|_| away::render_inbox(&[]));
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&lines);
    let tmp = inbox.with_extension("neu");
    fs::write(&tmp, &text)
        .and_then(|()| fs::rename(&tmp, inbox))
        .map_err(|e| e.to_string())?;
    let _ = fs::remove_file(spool());
    Ok(())
}

/// Abgleich im Hintergrund anstoßen. Mit `FOCUS_ABGLEICH=sofort` (für Tests)
/// gleich hier und jetzt.
pub fn sync_later() {
    if std::env::var("FOCUS_ABGLEICH").is_ok_and(|v| v == "sofort") {
        run_quietly();
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut cmd = Command::new(exe);
    cmd.arg("_abgleich")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Eigene Prozessgruppe: Strg-C im Terminal trifft den Abgleich nicht.
        cmd.process_group(0);
    }
    let _ = cmd.spawn();
}

/// Der Abgleich im Hintergrund: ohne Ausgabe, das Ergebnis steht in der Statusdatei.
pub fn run_quietly() {
    let Some(link) = away::link() else {
        return;
    };
    match sync(&link, &Login::configured()) {
        Ok(r) if r.skipped => {}
        Ok(_) => clear_error(),
        Err(e) => set_error(&e),
    }
}

pub fn clear_error() {
    let _ = fs::remove_file(status_file());
}

pub fn set_error(e: &str) {
    let _ = fs::create_dir_all(cache_dir());
    let _ = fs::write(status_file(), e);
}

/// Was beim letzten Abgleich schiefging, falls etwas schiefging.
pub fn last_error() -> Option<String> {
    fs::read_to_string(status_file())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Beim Einrichten eines neuen Links: alte Spuren des vorigen weg.
pub fn reset() {
    let _ = fs::remove_file(status_file());
    let _ = fs::remove_file(uploaded_marker());
}

/// Beim Abschalten: die lokalen Kopien weg. Was auf dem Server liegt, bleibt.
pub fn forget() {
    let _ = fs::remove_dir_all(cache_dir());
}

/// Die beiden Adressen fürs Handy, je eine Zeile.
pub fn places(link: &Link) -> String {
    tr!(
        " Ansehen:  {}\n Neues:    {}",
        " View:     {}\n New:      {}",
        link.page_url(),
        link.inbox_url()
    )
}

/// Speichert Link und Zugangsdaten. Die Einstellungen sind danach nur für dich lesbar.
pub fn save(link: &Link, login: &Login) -> Result<(), String> {
    config::set_str(config::AWAY_KEY, Some(&link.configured))?;
    config::set_str(USER_KEY, login.user.as_deref())?;
    config::set_secret(PASSWORD_KEY, login.password.as_deref())
}

/// Entfernt Link und Zugangsdaten aus den Einstellungen.
pub fn unsave() -> Result<(), String> {
    config::set_str(USER_KEY, None)?;
    config::set_str(PASSWORD_KEY, None)
}

/// Fragt beim Einrichten nach den Zugangsdaten. Ohne Terminal: keine.
pub fn ask_login(link: &Link) -> Result<Login, String> {
    if !crate::term::is_interactive() {
        return Ok(Login::default());
    }
    let io = crate::term::io_err;
    if link.share {
        let password = crate::term::read_secret(trs!(
            " Passwort der Freigabe (Enter: keins): ",
            " Password of the share (Enter: none): "
        ))
        .map_err(io)?;
        return Ok(Login {
            user: None,
            password: password.filter(|p| !p.is_empty()),
        });
    }
    let user = crate::term::read_line(trs!(" Benutzer: ", " User: "))
        .map_err(io)?
        .filter(|u| !u.is_empty());
    let password = crate::term::read_secret(trs!(
        " Passwort (am besten ein App-Passwort): ",
        " Password (an app password is best): "
    ))
    .map_err(io)?;
    Ok(Login {
        user,
        password: password.filter(|p| !p.is_empty()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ein_freigabelink_wird_zur_webdav_adresse() {
        let l = Link::parse("https://cloud.example.org/s/AbC123").unwrap();
        assert!(l.share);
        assert_eq!(
            l.base,
            "https://cloud.example.org/public.php/dav/files/AbC123/"
        );
        assert_eq!(l.inbox, away::file_name());
        assert_eq!(l.shown(), "https://cloud.example.org/s/AbC123");
        assert_eq!(
            l.page_url(),
            "https://cloud.example.org/public.php/dav/files/AbC123/Focus.html"
        );

        let l = Link::parse("https://example.org/nextcloud/index.php/s/AbC123/?path=%2F").unwrap();
        assert_eq!(
            l.base,
            "https://example.org/nextcloud/public.php/dav/files/AbC123/"
        );

        let l = Link::parse("https://cloud.example.org/s/AbC123/Liste.txt").unwrap();
        assert_eq!(l.inbox, "Liste.txt");
        assert_eq!(l.configured, "https://cloud.example.org/s/AbC123/Liste.txt");
        // Gespeichert und wieder gelesen: dasselbe.
        assert_eq!(Link::parse(&l.configured), Some(l));
    }

    #[test]
    fn ein_webdav_ordner_bleibt_wie_er_ist() {
        let l = Link::parse("https://dav.example.org/remote.php/dav/files/seb/Focus/").unwrap();
        assert!(!l.share);
        assert_eq!(
            l.base,
            "https://dav.example.org/remote.php/dav/files/seb/Focus/"
        );
        assert!(Link::parse("/Users/seb/Focus").is_none());
    }

    #[test]
    fn zugangsdaten_fuer_curl() {
        let share = Link::parse("https://c.example.org/s/T1").unwrap();
        let dav = Link::parse("https://c.example.org/dav/").unwrap();
        let login = Login {
            user: Some("seb".into()),
            password: Some("geheim".into()),
        };
        assert_eq!(
            login.credentials(&share).as_deref(),
            Some("anonymous:geheim")
        );
        assert_eq!(login.credentials(&dav).as_deref(), Some("seb:geheim"));
        assert_eq!(Login::default().credentials(&share), None);
        assert_eq!(quote(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    #[test]
    fn das_letzte_etag_zaehlt() {
        let h = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nETag: \"abc\"\r\nX: y\r\n";
        assert_eq!(etag_in(h).as_deref(), Some("\"abc\""));
        assert_eq!(etag_in("HTTP/1.1 200 OK\r\n"), None);
        assert_eq!(host("https://cloud.example.org/s/x"), "cloud.example.org");
    }
}
