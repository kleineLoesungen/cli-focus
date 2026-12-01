//! On the go via a link instead of a sync folder: a Nextcloud share link
//! (`https://cloud…/s/TOKEN`) or a WebDAV folder with user and password.
//!
//! Focus works with local copies next to the settings: it writes the page and
//! the file for new tasks as it would for a folder, just there.
//! After every call a second Focus process syncs in the background, so
//! nobody waits for the network:
//!
//! 1. Fetch the file for new tasks from the server. If there are lines under
//!    “New”, Focus empties them on the server – only if nobody changed it since
//!    fetching (`If-Match`) – and puts the lines into the local inbox.
//! 2. Upload `Focus.html` if it changed since last time.
//!
//! On the next call Focus picks up the lines from the inbox just like from the
//! file for new tasks. Whatever went wrong while syncing is written to a status
//! file and shows up as a hint on the next call.
//!
//! Focus calls `curl` for the requests. Address and credentials are passed to
//! curl via stdin, so they don't show up in the process list.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::{away, config, tr, trs};

pub const USER_KEY: &str = "unterwegs-benutzer";
pub const PASSWORD_KEY: &str = "unterwegs-passwort";

/// A link as stored in the settings, resolved for WebDAV.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// As entered, with file name: that's how it is stored in the settings.
    pub configured: String,
    /// The WebDAV folder, with a trailing `/`.
    pub base: String,
    /// The name of the file for new tasks.
    pub inbox: String,
    /// A Nextcloud share link (otherwise a WebDAV folder).
    pub share: bool,
}

pub fn is_url(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    s.starts_with("https://") || s.starts_with("http://")
}

impl Link {
    /// From the typed or stored link. Without a file name at the end it gets the
    /// usual name of the file for new tasks.
    pub fn parse(input: &str) -> Option<Link> {
        let input = input.trim();
        if !is_url(input) {
            return None;
        }
        // Fragment and query don't belong to the location.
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

    /// What the phone opens: the page and the file for new tasks.
    pub fn page_url(&self) -> String {
        format!("{}{}", self.base, away::PAGE_NAME)
    }

    pub fn inbox_url(&self) -> String {
        format!("{}{}", self.base, self.inbox)
    }

    /// For display: the link without the file name.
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

/// `https://cloud.example.org/s/TOKEN` or `…/index.php/s/TOKEN` → server and token.
fn share_parts(url: &str) -> Option<(String, String)> {
    let (server, token) = url
        .rsplit_once("/index.php/s/")
        .or_else(|| url.rsplit_once("/s/"))?;
    let token = token.split('/').next().unwrap_or("");
    let ok = !token.is_empty() && token.chars().all(|c| c.is_ascii_alphanumeric());
    (ok && server.contains("://")).then(|| (server.to_string(), token.to_string()))
}

/// Where Focus keeps the local copies: next to the settings.
pub fn cache_dir() -> PathBuf {
    config::path()
        .parent()
        .unwrap_or(Path::new("."))
        .join("unterwegs")
}

/// The local copy of the file for new tasks. Focus creates the folder.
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

/// Credentials from the settings.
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

    /// For curl: a share link logs in as “anonymous” with the password of the
    /// share.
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

/// Only write if the file is still as it was when fetched, or doesn't exist yet.
enum Condition {
    Always,
    Unchanged(String),
    Missing,
}

/// A string for curl's config: in quotes, with `\` and `"` escaped.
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

/// The last ETag from the headers (after a “100 Continue” there are two blocks).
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

/// An error for a status code, in plain words.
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

/// Checks during setup whether the link works, and creates the file for new tasks.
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

/// What a sync brought.
#[derive(Default, Debug)]
pub struct Report {
    /// This many lines came from the phone into the inbox.
    pub fetched: usize,
    pub uploaded: bool,
    /// Another sync was already running.
    pub skipped: bool,
}

/// Lock, so two syncs never run at the same time. A lock older than two
/// minutes comes from an aborted sync.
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

    /// Waits briefly: the inbox is only locked for moments.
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

/// Syncs now: fetch new tasks, upload the page.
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

    // 1. Fetch new tasks from the phone.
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
            // 412: the phone just appended something. Next time.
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

    // 2. Upload the page if it's new.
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

/// Lines from the phone into the local inbox, until Focus picks them up.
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

/// Before fetching: what the last sync fetched goes under “New” in the local
/// file for new tasks. If the inbox is locked right now, next time.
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

/// Start a background sync. With `FOCUS_ABGLEICH=sofort` (for tests)
/// right here and now.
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
        // Own process group: Ctrl-C in the terminal doesn't hit the sync.
        cmd.process_group(0);
    }
    let _ = cmd.spawn();
}

/// The background sync: no output, the result goes to the status file.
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

/// What went wrong in the last sync, if anything.
pub fn last_error() -> Option<String> {
    fs::read_to_string(status_file())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// When setting up a new link: remove traces of the previous one.
pub fn reset() {
    let _ = fs::remove_file(status_file());
    let _ = fs::remove_file(uploaded_marker());
}

/// When turning it off: remove the local copies. What is on the server stays.
pub fn forget() {
    let _ = fs::remove_dir_all(cache_dir());
}

/// The two addresses for the phone, one line each.
pub fn places(link: &Link) -> String {
    tr!(
        " Ansehen:  {}\n Neues:    {}",
        " View:     {}\n New:      {}",
        link.page_url(),
        link.inbox_url()
    )
}

/// Stores link and credentials. The settings are then readable only by you.
pub fn save(link: &Link, login: &Login) -> Result<(), String> {
    config::set_str(config::AWAY_KEY, Some(&link.configured))?;
    config::set_str(USER_KEY, login.user.as_deref())?;
    config::set_secret(PASSWORD_KEY, login.password.as_deref())
}

/// Removes link and credentials from the settings.
pub fn unsave() -> Result<(), String> {
    config::set_str(USER_KEY, None)?;
    config::set_str(PASSWORD_KEY, None)
}

/// Asks for credentials during setup. Without a terminal: none.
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
    fn a_share_link_becomes_a_webdav_address() {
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
        // Stored and read back: the same.
        assert_eq!(Link::parse(&l.configured), Some(l));
    }

    #[test]
    fn a_webdav_folder_stays_as_it_is() {
        let l = Link::parse("https://dav.example.org/remote.php/dav/files/seb/Focus/").unwrap();
        assert!(!l.share);
        assert_eq!(
            l.base,
            "https://dav.example.org/remote.php/dav/files/seb/Focus/"
        );
        assert!(Link::parse("/Users/seb/Focus").is_none());
    }

    #[test]
    fn credentials_for_curl() {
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
    fn the_last_etag_counts() {
        let h = "HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nETag: \"abc\"\r\nX: y\r\n";
        assert_eq!(etag_in(h).as_deref(), Some("\"abc\""));
        assert_eq!(etag_in("HTTP/1.1 200 OK\r\n"), None);
        assert_eq!(host("https://cloud.example.org/s/x"), "cloud.example.org");
    }
}
