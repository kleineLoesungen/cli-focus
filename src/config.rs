//! The settings: where the task file is and where the file for new tasks from
//! on the go is (the page `Focus.html` sits next to it).
//!
//! A small text file, `~/.config/focus/einstellungen`, one line per value:
//!
//! ```text
//! datei = ~/Dokumente/Focus.md
//! unterwegs = ~/Library/Mobile Documents/com~apple~CloudDocs/Focus/Focus-neu.md
//! ```
//!
//! Instead of a folder, the mobile location can be a link, then with login
//! details (the file is then readable only by you):
//!
//! ```text
//! unterwegs = https://cloud.example.org/s/AbC123/Focus-neu.md
//! unterwegs-passwort = …
//! ```
//!
//! They aren't in the task file itself: Focus needs to know the location before
//! it can read the file. Lines Focus doesn't know stay as they are.

use crate::{tr, trs};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub const DATA_KEY: &str = "datei";
pub const AWAY_KEY: &str = "unterwegs";
/// `leeren = ja`: clear the visible area before every output, with a header line.
pub const CLEAR_KEY: &str = "leeren";
pub const TODAY_KEY: &str = "heute";
pub const IMPORTANT_KEY: &str = "wichtig";
pub const WEEKEND_KEY: &str = "wochenende";

fn header() -> &'static str {
    trs!(
        "# Focus-Einstellungen. Ändern geht am einfachsten mit „focus einrichten“.\n",
        "# Focus settings. The easiest way to change them is “focus setup”.\n"
    )
}
/// Both header lines, so switching the language doesn't add a second one.
const HEADERS: [&str; 2] = [
    "# Focus-Einstellungen. Ändern geht am einfachsten mit „focus einrichten“.",
    "# Focus settings. The easiest way to change them is “focus setup”.",
];

/// `FOCUS_EINSTELLUNGEN`, else `$XDG_CONFIG_HOME/focus/einstellungen`, else `~/.config/…`.
pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("FOCUS_EINSTELLUNGEN") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"));
    let new = base.join("focus").join("einstellungen");
    // From the time Focus was called “fokus”: the settings stay where they are.
    let old = base.join("fokus").join("einstellungen");
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// A value from the settings, with `~` expanded. Empty counts as not set.
pub fn get(key: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(path()).ok()?;
    value_in(&text, key).map(|v| expand(&v))
}

/// A value as text, as written.
pub fn get_str(key: &str) -> Option<String> {
    let text = fs::read_to_string(path()).ok()?;
    value_in(&text, key)
}

pub fn set_str(key: &str, value: Option<&str>) -> Result<(), String> {
    set_text(key, value)
}

/// Like `set_str`, for a password: afterwards only your user can read the
/// settings.
pub fn set_secret(key: &str, value: Option<&str>) -> Result<(), String> {
    set_text(key, value)?;
    #[cfg(unix)]
    if value.is_some() {
        use std::os::unix::fs::PermissionsExt;
        let file = path();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).map_err(|e| {
            tr!(
                "Ich kann die Rechte von {} nicht ändern: {e}",
                "I can't change the permissions of {}: {e}",
                file.display()
            )
        })?;
    }
    Ok(())
}

/// A yes/no value. Missing means no.
pub fn flag(key: &str) -> bool {
    fs::read_to_string(path())
        .ok()
        .and_then(|t| value_in(&t, key))
        .is_some_and(|v| matches!(v.to_lowercase().as_str(), "ja" | "yes" | "true" | "1"))
}

pub fn set_flag(key: &str, on: bool) -> Result<(), String> {
    set_text(key, Some(if on { "ja" } else { "nein" }))
}

/// Sets a value (`None` removes it) and leaves everything else as it is.
pub fn set(key: &str, value: Option<&Path>) -> Result<(), String> {
    let value = value.map(shorten);
    set_text(key, value.as_deref())
}

fn set_text(key: &str, value: Option<&str>) -> Result<(), String> {
    let file = path();
    let existing = match fs::read_to_string(&file) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(tr!(
                "Ich kann {} nicht lesen: {e}",
                "I can't read {}: {e}",
                file.display()
            ));
        }
    };
    let updated = with_value(&existing, key, value);
    if updated == existing {
        return Ok(());
    }
    if updated.is_empty() {
        return match fs::remove_file(&file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(tr!(
                "Ich kann {} nicht löschen: {e}",
                "I can't delete {}: {e}",
                file.display()
            )),
            _ => Ok(()),
        };
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| {
            tr!(
                "Ich kann {} nicht anlegen: {e}",
                "I can't create {}: {e}",
                dir.display()
            )
        })?;
    }
    fs::write(&file, updated).map_err(|e| {
        tr!(
            "Ich kann {} nicht schreiben: {e}",
            "I can't write {}: {e}",
            file.display()
        )
    })
}

fn value_in(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (!line.trim_start().starts_with('#') && k.trim().eq_ignore_ascii_case(key))
            .then(|| v.trim().to_string())
            .filter(|v| !v.is_empty())
    })
}

fn with_value(existing: &str, key: &str, value: Option<&str>) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut done = false;
    for line in existing.lines() {
        let is_key = !line.trim_start().starts_with('#')
            && line
                .split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key));
        if !is_key {
            lines.push(line.to_string());
        } else if !done && let Some(v) = value {
            lines.push(format!("{key} = {v}"));
            done = true;
        }
    }
    if !done && let Some(v) = value {
        lines.push(format!("{key} = {v}"));
    }
    // If only our own header line is left, the file is empty.
    if lines
        .iter()
        .all(|l| l.trim().is_empty() || HEADERS.contains(&l.as_str()))
    {
        return String::new();
    }
    if existing.trim().is_empty() {
        lines.insert(0, header().trim_end().to_string());
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// `~/x` becomes `$HOME/x`.
pub fn expand(s: &str) -> PathBuf {
    if s == "~" {
        return home();
    }
    match s.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None => PathBuf::from(s),
    }
}

/// The other way round: paths under `$HOME` with `~`, so the file stays readable.
pub fn shorten(p: &Path) -> String {
    match p.strip_prefix(home()) {
        Ok(rest) if !rest.as_os_str().is_empty() => format!("~/{}", rest.display()),
        _ => p.display().to_string(),
    }
}

/// What someone types as a location or drags from Finder into the terminal:
/// quotes removed, `\ ` becomes a space, `~` expanded, relative to the
/// current folder.
pub fn typed_path(input: &str) -> Option<PathBuf> {
    let mut s = input.trim().to_string();
    for q in ['\'', '"'] {
        if s.len() >= 2 && s.starts_with(q) && s.ends_with(q) {
            s = s[1..s.len() - 1].to_string();
        }
    }
    let s = s.replace("\\ ", " ");
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let p = expand(s);
    if p.is_absolute() {
        Some(p)
    } else {
        std::env::current_dir().ok().map(|d| d.join(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_replaced_and_the_rest_stays() {
        let old = "# meine Notiz\ndatei = ~/a.md\nfarbe = blau\n";
        let updated = with_value(old, "datei", Some("~/b.md"));
        assert_eq!(updated, "# meine Notiz\ndatei = ~/b.md\nfarbe = blau\n");
        assert_eq!(value_in(&updated, "datei").as_deref(), Some("~/b.md"));
        let removed = with_value(&updated, "datei", None);
        assert_eq!(removed, "# meine Notiz\nfarbe = blau\n");
    }

    #[test]
    fn a_new_file_gets_a_header() {
        let updated = with_value("", "unterwegs", Some("/x/F.md"));
        assert!(updated.starts_with("# Focus-Einstellungen"));
        assert!(updated.ends_with("unterwegs = /x/F.md\n"));
        assert_eq!(with_value(&updated, "unterwegs", None), "");
    }

    #[test]
    fn commented_out_lines_dont_count() {
        assert_eq!(value_in("# datei = /x\n", "datei"), None);
        assert_eq!(value_in("datei =   \n", "datei"), None);
    }

    #[test]
    fn paths_dragged_from_finder_are_understood() {
        assert_eq!(
            typed_path("/Users/s/Focus\\ unterwegs "),
            Some(PathBuf::from("/Users/s/Focus unterwegs"))
        );
        assert_eq!(
            typed_path("'/Users/s/Mein Ordner'"),
            Some(PathBuf::from("/Users/s/Mein Ordner"))
        );
        assert_eq!(typed_path("   "), None);
    }
}
