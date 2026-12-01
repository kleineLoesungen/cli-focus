//! Terminal: colors, width, reading a key or a line.

use std::io::{self, IsTerminal, Write};
use std::sync::OnceLock;

use crate::{tr, trs};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

static COLOR: OnceLock<bool> = OnceLock::new();

/// Colors only in a terminal (or for `focus web`), and never when `NO_COLOR` is set.
pub fn color() -> bool {
    *COLOR.get_or_init(|| {
        std::env::var_os("NO_COLOR").is_none()
            && (io::stdout().is_terminal() || std::env::var_os("FOCUS_FARBE").is_some())
    })
}

fn paint(code: &str, s: &str) -> String {
    if color() && !s.is_empty() {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

pub fn bold(s: &str) -> String {
    paint("1", s)
}
pub fn dim(s: &str) -> String {
    paint("2", s)
}
pub fn red(s: &str) -> String {
    paint("31", s)
}
pub fn yellow(s: &str) -> String {
    paint("33", s)
}
pub fn green(s: &str) -> String {
    paint("32", s)
}
pub fn cyan(s: &str) -> String {
    paint("36", s)
}

/// The program that opens files and links with their default application.
pub fn opener() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

/// Is Focus running for `focus web`?
pub fn web() -> bool {
    std::env::var_os("FOCUS_WEB").is_some()
}

/// Width of lists: at most 90 in the terminal, so the eye can follow the line;
/// in the browser as wide as the tab, so less needs to be cut.
pub fn list_width() -> usize {
    if web() { width() } else { width().min(90) }
}

/// Truncates like `truncate`, but never cuts into a `#topic` or `@person`:
/// better drop the whole word than leave a wrong name.
pub fn truncate_words(s: &str, max: usize) -> String {
    let cut = truncate(s, max);
    let Some(body) = cut.strip_suffix('…') else {
        return cut;
    };
    let rest_starts_word = s[body.len()..].starts_with(char::is_whitespace);
    match body.rfind(char::is_whitespace) {
        Some(p) if !rest_starts_word && body[p + 1..].starts_with(['#', '@']) => {
            format!("{}…", body[..p].trim_end())
        }
        None if body.starts_with(['#', '@']) => "…".to_string(),
        _ => cut,
    }
}

/// Width for the views. Without a terminal (redirected to a file) 80.
pub fn width() -> usize {
    let w = if io::stdout().is_terminal() {
        crossterm::terminal::size().ok().map(|(w, _)| w as usize)
    } else {
        None
    };
    w.or_else(|| std::env::var("COLUMNS").ok()?.parse().ok())
        .unwrap_or(80)
        .clamp(40, if web() { 140 } else { 100 })
}

/// Clears the visible area and moves the cursor to the top left. The
/// scrollback stays: scrolling up shows what was there before. Terminal only.
pub fn clear_screen() {
    if io::stdout().is_terminal() {
        print!("\x1b[H\x1b[2J");
    }
}

pub fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stdout().is_terminal()
}

pub fn text_width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Truncates to `max` columns, with “…” at the end.
pub fn truncate(s: &str, max: usize) -> String {
    if text_width(s) <= max {
        return s.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw > max - 1 {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    out
}

pub fn pad_right(s: &str, w: usize) -> String {
    let tw = text_width(s);
    if tw >= w {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(w - tw))
    }
}

pub fn pad_left(s: &str, w: usize) -> String {
    let tw = text_width(s);
    if tw >= w {
        s.to_string()
    } else {
        format!("{}{s}", " ".repeat(w - tw))
    }
}

/// Exactly `w` columns: truncated or padded.
pub fn fit(s: &str, w: usize) -> String {
    pad_right(&truncate(s, w), w)
}

pub fn center(s: &str, w: usize) -> String {
    let tw = text_width(s);
    if tw >= w {
        return truncate(s, w);
    }
    let left = (w - tw) / 2;
    format!("{}{s}{}", " ".repeat(left), " ".repeat(w - tw - left))
}

/// One key, lowercase. Enter is `'\n'`, Esc and Ctrl-C are `'\x1b'`.
pub fn read_key() -> io::Result<char> {
    io::stdout().flush()?;
    crossterm::terminal::enable_raw_mode()?;
    let key = loop {
        match event::read() {
            Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => {
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                    break Ok('\x1b');
                }
                match k.code {
                    KeyCode::Char(c) => break Ok(c.to_lowercase().next().unwrap_or(c)),
                    KeyCode::Enter => break Ok('\n'),
                    KeyCode::Esc => break Ok('\x1b'),
                    _ => {}
                }
            }
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    crossterm::terminal::disable_raw_mode()?;
    key
}

/// One line, trimmed. `None` when input is closed.
pub fn read_line(prompt: &str) -> io::Result<Option<String>> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut s = String::new();
    if io::stdin().read_line(&mut s)? == 0 {
        return Ok(None);
    }
    Ok(Some(s.trim().to_string()))
}

/// One line without echoing what is typed: for passwords. `None` on Esc
/// or Ctrl-C.
pub fn read_secret(prompt: &str) -> io::Result<Option<String>> {
    print!("{prompt}");
    io::stdout().flush()?;
    crossterm::terminal::enable_raw_mode()?;
    let mut s = String::new();
    let result = loop {
        match event::read() {
            Ok(Event::Key(k)) if k.kind == KeyEventKind::Press => {
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                    break Ok(None);
                }
                match k.code {
                    KeyCode::Enter => break Ok(Some(s.clone())),
                    KeyCode::Esc => break Ok(None),
                    KeyCode::Backspace => {
                        s.pop();
                    }
                    KeyCode::Char(c) => s.push(c),
                    _ => {}
                }
            }
            Ok(_) => {}
            Err(e) => break Err(e),
        }
    };
    crossterm::terminal::disable_raw_mode()?;
    println!();
    result
}

/// Yes or no, Enter means no. For anything that is hard to undo.
pub fn ask_no(prompt: &str) -> io::Result<bool> {
    print!("{prompt}");
    loop {
        match read_key()? {
            'j' | 'y' => {
                println!("{}", yes_word());
                return Ok(true);
            }
            'n' | '\n' | '\x1b' => {
                println!("{}", no_word());
                return Ok(false);
            }
            _ => {}
        }
    }
}

/// Yes or no, Enter means yes.
pub fn ask_yes(prompt: &str) -> io::Result<bool> {
    print!("{prompt}");
    loop {
        match read_key()? {
            'j' | 'y' | '\n' => {
                println!("{}", yes_word());
                return Ok(true);
            }
            'n' | '\x1b' => {
                println!("{}", no_word());
                return Ok(false);
            }
            _ => {}
        }
    }
}

fn yes_word() -> &'static str {
    trs!("ja", "yes")
}

fn no_word() -> &'static str {
    trs!("nein", "no")
}

pub fn io_err(e: io::Error) -> String {
    tr!(
        "Das Terminal hat nicht mitgespielt: {e}",
        "The terminal didn't play along: {e}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncating_respects_umlauts() {
        assert_eq!(truncate("Präsentation", 6), "Präse…");
        assert_eq!(fit("Haus", 6), "Haus  ");
        assert_eq!(pad_left("3", 3), "  3");
        assert_eq!(center("ab", 6), "  ab  ");
        assert_eq!(
            truncate_words("Retro zu Inference @michael.l", 25),
            "Retro zu Inference…"
        );
        assert_eq!(
            truncate_words("Retro zu Inference Projekt", 22),
            "Retro zu Inference Pr…"
        );
        assert_eq!(truncate_words("kurz @tom", 20), "kurz @tom");
    }
}
