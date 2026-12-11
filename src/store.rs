//! The task file: read it, tidy it up, write it.
//!
//! The file is Markdown, so it can be read and changed with any text editor.
//! The section decides the state of a task (`## Heute`, `## Warte auf`, …),
//! the bracket at the end of the line carries number and dates.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use jiff::civil::Date;

use crate::list::{self, List};
use crate::{config, date, tags, tr, trs};

/// This many open tasks on today and topics above the line, as long as the
/// settings don't say otherwise.
pub const DEFAULT_LIMIT: usize = 3;
/// No more can be set: otherwise choosing wouldn't be necessary any more.
pub const MAX_LIMIT: usize = 9;

/// At most this many open tasks are on today (`heute = 3`).
pub fn today_limit() -> usize {
    limit(config::TODAY_KEY)
}

/// At most this many topics are above the line (`wichtig = 3`).
pub fn important_limit() -> usize {
    limit(config::IMPORTANT_KEY)
}

/// `wochenende = nein` means: Saturday and Sunday don't count. Without an entry
/// they count, as before.
pub fn weekend_counts() -> bool {
    if cfg!(test) {
        return true;
    }
    config::get_str(config::WEEKEND_KEY).is_none_or(|v| {
        !matches!(
            v.trim().to_lowercase().as_str(),
            "nein" | "no" | "false" | "0" | "aus" | "off"
        )
    })
}

fn limit(key: &str) -> usize {
    if cfg!(test) {
        return DEFAULT_LIMIT;
    }
    config::get_str(key)
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| (1..=MAX_LIMIT).contains(n))
        .unwrap_or(DEFAULT_LIMIT)
}
/// Urgent is what's due within this many days (or already overdue).
pub const URGENT_DAYS: i64 = 2;
/// After this many days without activity `focus aufräumen` asks.
pub const STALE_OPEN_DAYS: i64 = 14;
pub const STALE_WAITING_DAYS: i64 = 7;
/// Unimportant tasks without a due date move to the archive after this many days.
pub const ARCHIVE_DAYS: i64 = 30;
/// This long done and dropped tasks stay in the archive; then Focus deletes them.
pub const KEEP_DAYS: i64 = 14;

fn header() -> &'static str {
    trs!(
        "# Focus\n\n\
Deine Aufgaben. Du darfst diese Datei mit jedem Texteditor ändern;\n\
Focus bringt sie beim nächsten Aufruf wieder in Ordnung.\n\n",
        "# Focus\n\n\
Your tasks. You can edit this file with any text editor;\n\
Focus tidies it up the next time it runs.\n\n"
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Today,
    Open,
    Waiting,
    Done,
    Archived,
}

#[derive(Clone, Debug)]
pub struct Task {
    /// Number for the commands; only open tasks have one (otherwise 0).
    pub nr: u32,
    /// The text as entered, with `#topic` and `@person`.
    pub text: String,
    pub status: Status,
    pub due: Option<Date>,
    /// Since when nothing has happened to the task.
    pub since: Date,
    pub waiting_for: Option<String>,
    pub done_on: Option<Date>,
    /// Only for done tasks: was on today's list today.
    pub on_today: bool,
    pub archived_on: Option<Date>,
    /// Repeat: every so many weeks, on the weekday of the due date.
    pub every: Option<u32>,
    /// Notes and links, one line each. In the file indented below the task.
    pub notes: Vec<String>,
}

impl Task {
    pub fn new(text: impl Into<String>, due: Option<Date>, today: Date) -> Self {
        Task {
            nr: 0,
            // `#ohne` means “no topic” and doesn't belong in the text.
            text: tags::without_no_topic(&text.into()),
            status: Status::Open,
            due,
            since: today,
            waiting_for: None,
            done_on: None,
            on_today: false,
            archived_on: None,
            every: None,
            notes: Vec::new(),
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self.status, Status::Today | Status::Open | Status::Waiting)
    }

    /// For how many days done or dropped (otherwise `None`).
    pub fn inactive_age(&self, today: Date) -> Option<i64> {
        match self.status {
            Status::Done => self.done_on.map(|d| crate::date::diff(today, d)),
            Status::Archived => self.archived_on.map(|d| crate::date::diff(today, d)),
            _ => None,
        }
    }

    /// Is in the archive and can be brought back with `focus zurück`.
    pub fn is_restorable(&self, today: Date) -> bool {
        self.inactive_age(today).is_some_and(|a| a <= KEEP_DAYS)
    }

    /// The first `#topic` in the text.
    pub fn topic_tag(&self) -> Option<String> {
        self.text
            .split_whitespace()
            .find(|w| tags::is_tag(w, '#'))
            .map(|w| tags::clean(w).to_string())
    }

    /// After the text in lists: ↗ for a link, ✎ for other notes.
    pub fn marker(&self) -> &'static str {
        if self.notes.iter().any(|n| !links(n).is_empty()) {
            "↗"
        } else if self.notes.is_empty() {
            ""
        } else {
            "✎"
        }
    }

    /// All `@people` in the text, without duplicates.
    pub fn persons(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for w in self
            .text
            .split_whitespace()
            .filter(|w| tags::is_tag(w, '@'))
        {
            let p = tags::clean(w).to_string();
            if !out.iter().any(|o| tags::key(o) == tags::key(&p)) {
                out.push(p);
            }
        }
        out
    }

    pub fn mentions(&self, person_key: &str) -> bool {
        self.persons().iter().any(|p| tags::key(p) == person_key)
    }

    /// The text for display: without `#topic` (that has its own column).
    pub fn display(&self) -> String {
        let words: Vec<&str> = self
            .text
            .split_whitespace()
            .filter(|w| !tags::is_tag(w, '#'))
            .collect();
        if words.is_empty() {
            self.text.clone()
        } else {
            words.join(" ")
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Preamble,
    Topics,
    Today,
    Waiting,
    Inbox,
    Open,
    Done,
    Archive,
    Lists,
    Notes,
    Unknown,
}

pub struct Store {
    pub path: PathBuf,
    /// Topics above the line (no order among them). At most `important_limit()`.
    pub important: Vec<String>,
    /// Topics below the line.
    pub other: Vec<String>,
    pub today: Date,
    /// Does the weekend count when Focus computes “due in … days”?
    /// (`wochenende = nein` in the settings: weekdays only.)
    pub weekend: bool,
    /// Today's list is still Focus' suggestion.
    pub suggested: bool,
    pub tasks: Vec<Task>,
    /// Lines Focus doesn't understand. They are kept under “Notes”.
    pub notes: Vec<String>,
    /// Notes for topics, by `tags::key` of the topic.
    pub topic_notes: HashMap<String, Vec<String>>,
    /// `focus liste`: collections of tasks for one occasion.
    pub lists: Vec<List>,
    /// Hints that came up while loading (e.g. moved to the archive).
    pub messages: Vec<String>,
    original: String,
}

/// What `FOCUS_DATEI` says, otherwise the location from the settings, otherwise
/// `~/Documents/Focus.md`.
pub fn file_path() -> PathBuf {
    if let Some(p) = play_file() {
        return p;
    }
    config::get(config::DATA_KEY).unwrap_or_else(default_path)
}

/// The practice file from `FOCUS_DATEI`, if one is set.
pub fn play_file() -> Option<PathBuf> {
    std::env::var_os("FOCUS_DATEI")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

pub fn default_path() -> PathBuf {
    let docs = config::home().join("Documents");
    let new = docs.join("Focus.md");
    // From the time Focus was called “fokus”: the file keeps its name, so nothing
    // gets lost and an old program still finds it.
    let old = docs.join("Fokus.md");
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
}

impl Store {
    pub fn load(path: PathBuf, today: Date) -> Result<Store, String> {
        let text = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
            Err(e) => {
                return Err(tr!(
                    "Ich kann {} nicht lesen: {e}",
                    "I can't read {}: {e}",
                    path.display()
                ));
            }
        };
        Ok(Store::parse(&text, path, today))
    }

    pub fn parse(text: &str, path: PathBuf, today: Date) -> Store {
        let mut store = Store {
            path,
            important: Vec::new(),
            other: Vec::new(),
            today,
            suggested: false,
            tasks: Vec::new(),
            notes: Vec::new(),
            topic_notes: HashMap::new(),
            weekend: weekend_counts(),
            lists: Vec::new(),
            messages: Vec::new(),
            original: text.to_string(),
        };
        let mut section = Section::Preamble;
        let mut below_line = false;
        let mut list_date: Option<Date> = None;
        let mut topics: Vec<(String, bool)> = Vec::new();
        // Who an indented line belongs to: the task or the topic above.
        let mut last_task: Option<usize> = None;
        let mut last_topic: Option<String> = None;

        for line in text.lines() {
            let trimmed = line.trim();
            let indented = line.starts_with(char::is_whitespace) && !trimmed.is_empty();
            if indented && !is_checkbox(trimmed) {
                match section {
                    Section::Topics if last_topic.is_some() => {
                        let k = last_topic.clone().unwrap_or_default();
                        store
                            .topic_notes
                            .entry(k)
                            .or_default()
                            .push(trimmed.to_string());
                        continue;
                    }
                    Section::Preamble | Section::Topics | Section::Notes => {}
                    _ => {
                        if let Some(i) = last_task {
                            store.tasks[i].notes.push(trimmed.to_string());
                            continue;
                        }
                    }
                }
            }
            if let Some(heading) = trimmed.strip_prefix("## ") {
                last_task = None;
                last_topic = None;
                section = section_of(heading);
                if section == Section::Today {
                    list_date = heading.split('·').find_map(date::from_file);
                    let h = heading.to_lowercase();
                    store.suggested = h.contains("vorschlag") || h.contains("suggest");
                }
                continue;
            }
            match section {
                Section::Preamble => {}
                Section::Topics => {
                    if trimmed.is_empty() {
                        continue;
                    }
                    if trimmed.len() >= 3
                        && trimmed.chars().all(|c| matches!(c, '-' | '─' | '*' | '_'))
                    {
                        below_line = true;
                        last_topic = None;
                        continue;
                    }
                    let name = strip_marker(trimmed);
                    if !tags::key(name).is_empty() {
                        last_topic = Some(tags::key(name));
                        topics.push((name.to_string(), below_line));
                    }
                }
                Section::Notes => store.notes.push(line.to_string()),
                Section::Lists => {
                    if trimmed.is_empty() {
                        continue;
                    }
                    match List::from_line(trimmed) {
                        Some(l) => store.lists.push(l),
                        None => store.notes.push(line.to_string()),
                    }
                }
                _ => {
                    if trimmed.is_empty() {
                        continue;
                    }
                    match parse_task(trimmed, section, list_date.unwrap_or(today), today) {
                        Some(t) => {
                            store.tasks.push(t);
                            last_task = Some(store.tasks.len() - 1);
                        }
                        None => {
                            last_task = None;
                            store.notes.push(line.to_string());
                        }
                    }
                }
            }
        }

        let important_limit = important_limit();
        for (name, below) in topics {
            let k = tags::key(&name);
            if tags::is_no_topic_key(&k) || store.all_topics().any(|n| tags::key(n) == k) {
                continue;
            }
            if !below && store.important.len() < important_limit {
                store.important.push(name);
            } else {
                store.other.push(name);
            }
        }

        store.normalize(list_date);
        store
    }

    /// Everything that gets straightened out while loading: new day, archive, numbers, topics.
    fn normalize(&mut self, list_date: Option<Date>) {
        let today = self.today;

        // Anyone “waiting” needs someone to wait for.
        for t in &mut self.tasks {
            if t.status == Status::Waiting && t.waiting_for.is_none() {
                match t.persons().into_iter().next() {
                    Some(p) => t.waiting_for = Some(p),
                    None => t.status = Status::Open,
                }
            }
            if t.status == Status::Done && t.done_on != Some(today) {
                t.on_today = false;
            }
        }

        // After 14 days in the archive something is gone for good.
        self.tasks
            .retain(|t| t.inactive_age(today).is_none_or(|a| a <= KEEP_DAYS));

        // Missed repeat: once the next date is reached, it moves there.
        for t in &mut self.tasks {
            if t.is_active()
                && let Some(n) = t.every
            {
                let step = crate::date::days(7 * n as u64);
                let mut due = t.due.unwrap_or(today);
                while due + step <= today {
                    due += step;
                }
                t.due = Some(due);
            }
        }

        // A new day: leftovers go back, then a fresh suggestion.
        let new_day = list_date != Some(today);
        let mut leftovers = Vec::new();
        if new_day {
            for (i, t) in self.tasks.iter_mut().enumerate() {
                match t.status {
                    Status::Today => {
                        t.status = Status::Open;
                        leftovers.push(i);
                    }
                    Status::Done => t.on_today = false,
                    _ => {}
                }
            }
        }

        // Unimportant, without a due date and untouched for a long time: into the archive.
        let mut archived = 0;
        for i in 0..self.tasks.len() {
            let t = &self.tasks[i];
            if t.status == Status::Open
                && t.due.is_none()
                && !self.is_important(t)
                && crate::date::diff(today, t.since) >= ARCHIVE_DAYS
            {
                let t = &mut self.tasks[i];
                t.status = Status::Archived;
                t.archived_on = Some(today);
                archived += 1;
            }
        }
        if archived == 1 {
            self.messages.push(tr!(
                " 1 unwichtige Aufgabe lag über {ARCHIVE_DAYS} Tage herum. Sie steht jetzt im Archiv: focus archiv",
                " 1 unimportant task sat untouched for over {ARCHIVE_DAYS} days. It's in the archive now: focus archive"
            ));
        } else if archived > 1 {
            self.messages.push(tr!(
                " {archived} unwichtige Aufgaben lagen über {ARCHIVE_DAYS} Tage herum. Sie stehen jetzt im Archiv: focus archiv",
                " {archived} unimportant tasks sat untouched for over {ARCHIVE_DAYS} days. They're in the archive now: focus archive"
            ));
        }

        // Topics that occur in tasks but aren't in the list.
        let tags_in_use: Vec<String> = self
            .tasks
            .iter()
            .filter(|t| t.is_active())
            .filter_map(Task::topic_tag)
            .collect();
        for tag in &tags_in_use {
            let k = tags::key(tag);
            if !self.all_topics().any(|n| tags::key(n) == k) {
                self.other.push(tags::display(tag));
            }
        }
        // Below the line only what still has tasks stays.
        let keys: HashSet<String> = tags_in_use.iter().map(|t| tags::key(t)).collect();
        let notes = &self.topic_notes;
        self.other.retain(|n| {
            let k = tags::key(n);
            keys.contains(&k) || notes.get(&k).is_some_and(|v| !v.is_empty())
        });

        // Before new numbers are given out, so no list keeps a number that is free again.
        for name in list::tidy(self) {
            self.messages.push(tr!(
                " Die Liste {name} ist abgelaufen und gelöscht. Die Aufgaben bleiben.",
                " The list {name} has expired and is deleted. The tasks stay."
            ));
        }
        self.assign_numbers();
        if new_day {
            self.propose(&leftovers);
        }
    }

    /// Focus' suggestion for today: urgent and important, then what was left over
    /// yesterday, then important without a rush. Focus never suggests unimportant tasks.
    pub fn suggestion(&self, leftovers: &[usize]) -> Vec<usize> {
        let open: Vec<usize> = (0..self.tasks.len())
            .filter(|&i| self.tasks[i].status == Status::Open)
            .collect();
        let mut urgent: Vec<usize> = open
            .iter()
            .copied()
            .filter(|&i| self.is_important(&self.tasks[i]) && self.is_urgent(&self.tasks[i]))
            .collect();
        urgent.sort_by_key(|&i| self.tasks[i].due);
        let mut calm: Vec<usize> = open
            .iter()
            .copied()
            .filter(|&i| self.is_important(&self.tasks[i]) && !self.is_urgent(&self.tasks[i]))
            .collect();
        calm.sort_by_key(|&i| (self.topic_rank(&self.tasks[i]), self.tasks[i].since));

        let mut picks: Vec<usize> = Vec::new();
        let limit = today_limit();
        for i in urgent
            .into_iter()
            .chain(leftovers.iter().copied())
            .chain(calm)
        {
            if picks.len() >= limit {
                break;
            }
            if self.tasks[i].status == Status::Open && !picks.contains(&i) {
                picks.push(i);
            }
        }
        picks
    }

    fn propose(&mut self, leftovers: &[usize]) {
        let picks = self.suggestion(leftovers);
        // The order of the list is the order in the vector: suggestions to the front.
        let mut tasks = Vec::with_capacity(self.tasks.len());
        for &i in &picks {
            let mut t = self.tasks[i].clone();
            t.status = Status::Today;
            tasks.push(t);
        }
        for (i, t) in self.tasks.iter().enumerate() {
            if !picks.contains(&i) {
                tasks.push(t.clone());
            }
        }
        self.tasks = tasks;
        self.suggested = !picks.is_empty();
    }

    /// Every open task gets a number. What is in the archive keeps its number as
    /// long as it's there: that way `focus zurück 3` stays unambiguous, and anyone
    /// typing `focus fertig 2` from an older view doesn't hit a different task.
    fn assign_numbers(&mut self) {
        let today = self.today;
        let mut used = HashSet::new();
        for t in &mut self.tasks {
            if t.is_active() && t.nr > 0 && !used.insert(t.nr) {
                t.nr = 0;
            }
        }
        for t in &mut self.tasks {
            if !t.is_active() && (!t.is_restorable(today) || t.nr == 0 || !used.insert(t.nr)) {
                t.nr = 0;
            }
        }
        let mut next = 1;
        for t in &mut self.tasks {
            if (t.is_active() || t.is_restorable(today)) && t.nr == 0 {
                while used.contains(&next) {
                    next += 1;
                }
                t.nr = next;
                used.insert(next);
            }
        }
    }

    pub fn add_task(&mut self, task: Task) -> usize {
        self.tasks.push(task);
        self.assign_numbers();
        self.tasks.len() - 1
    }

    /// Creates a topic if it's new. `Some(true)`: landed above the line.
    pub fn ensure_topic(&mut self, tag: &str) -> Option<bool> {
        let k = tags::key(tag);
        if k.is_empty() || tags::is_no_topic_key(&k) || self.all_topics().any(|n| tags::key(n) == k)
        {
            return None;
        }
        let name = tags::display(tag);
        if self.important.len() < important_limit() {
            self.important.push(name);
            Some(true)
        } else {
            self.other.push(name);
            Some(false)
        }
    }

    pub fn all_topics(&self) -> impl Iterator<Item = &String> {
        self.important.iter().chain(self.other.iter())
    }

    /// A done or dropped task that is still in the archive.
    pub fn find_restorable(&self, nr: u32) -> Option<usize> {
        if nr == 0 {
            return None;
        }
        self.tasks
            .iter()
            .position(|t| !t.is_active() && t.nr == nr && t.is_restorable(self.today))
    }

    pub fn find(&self, nr: u32) -> Option<usize> {
        if nr == 0 {
            return None;
        }
        self.tasks.iter().position(|t| t.is_active() && t.nr == nr)
    }

    /// The topic of a task for display: `#arbeit`.
    pub fn topic_label(&self, t: &Task) -> Option<String> {
        self.topic_name(t).map(|n| tags::topic_label(&n))
    }

    pub fn topic_name(&self, t: &Task) -> Option<String> {
        let tag = t.topic_tag()?;
        let k = tags::key(&tag);
        Some(
            self.all_topics()
                .find(|n| tags::key(n) == k)
                .cloned()
                .unwrap_or_else(|| tags::display(&tag)),
        )
    }

    /// Rank of the topic: 0 above the line (there's no order there),
    /// 1 below, 2 no topic.
    pub fn topic_rank(&self, t: &Task) -> usize {
        match t.topic_tag() {
            Some(_) if self.is_important(t) => 0,
            Some(_) => 1,
            None => 2,
        }
    }

    /// All topics in alphabetical order. That way the numbers in
    /// `focus themen ordnen` stay the same, whichever are important right now.
    pub fn numbered_topics(&self) -> Vec<String> {
        let mut all: Vec<String> = self.all_topics().cloned().collect();
        all.sort_by_key(|n| tags::key(n));
        all
    }

    /// Open tasks (also with others) in a topic.
    pub fn open_in_topic(&self, name: &str) -> usize {
        let k = tags::key(name);
        self.tasks
            .iter()
            .filter(|t| t.is_active() && t.topic_tag().map(|g| tags::key(&g)).as_ref() == Some(&k))
            .count()
    }

    pub fn is_important(&self, t: &Task) -> bool {
        match t.topic_tag() {
            Some(tag) => {
                let k = tags::key(&tag);
                self.important.iter().any(|n| tags::key(n) == k)
            }
            None => false,
        }
    }

    pub fn is_urgent(&self, t: &Task) -> bool {
        t.due
            .is_some_and(|d| date::days_until(self.today, d, self.weekend) <= URGENT_DAYS)
    }

    /// Due date passed and not on today. Repeats move on by themselves.
    pub fn is_overdue(&self, t: &Task) -> bool {
        matches!(t.status, Status::Open | Status::Waiting)
            && t.every.is_none()
            && t.due.is_some_and(|d| d < self.today)
    }

    pub fn is_stale(&self, t: &Task) -> bool {
        let age = crate::date::diff(self.today, t.since);
        match t.status {
            Status::Open => age >= STALE_OPEN_DAYS,
            Status::Waiting => age >= STALE_WAITING_DAYS,
            _ => false,
        }
    }

    /// Open tasks on today, in their order.
    pub fn today_open(&self) -> Vec<usize> {
        (0..self.tasks.len())
            .filter(|&i| self.tasks[i].status == Status::Today)
            .collect()
    }

    pub fn done_today(&self) -> Vec<usize> {
        (0..self.tasks.len())
            .filter(|&i| {
                let t = &self.tasks[i];
                t.status == Status::Done && t.on_today && t.done_on == Some(self.today)
            })
            .collect()
    }

    /// Moves a task to the end, so it comes last in its section.
    pub fn move_to_end(&mut self, i: usize) -> usize {
        let t = self.tasks.remove(i);
        self.tasks.push(t);
        self.tasks.len() - 1
    }

    pub fn render(&self) -> String {
        let mut s = String::from(header());
        s.push_str(trs!("## Themen\n", "## Topics\n"));
        for n in &self.important {
            s.push_str(&format!("- {n}\n"));
            s.push_str(&self.topic_note_lines(n, "  "));
        }
        s.push_str("---\n");
        for n in &self.other {
            s.push_str(&format!("- {n}\n"));
            s.push_str(&self.topic_note_lines(n, "  "));
        }

        s.push_str(&format!(
            "\n## {} · {}{}\n",
            trs!("Heute", "Today"),
            date::to_file(self.today),
            if self.suggested {
                trs!(" · Vorschlag", " · suggestion")
            } else {
                ""
            }
        ));
        for &i in &self.done_today() {
            s.push_str(&line(&self.tasks[i]));
        }
        for &i in &self.today_open() {
            s.push_str(&line(&self.tasks[i]));
        }

        s.push_str(trs!("\n## Warte auf\n", "\n## Waiting for\n"));
        for t in self.tasks.iter().filter(|t| t.status == Status::Waiting) {
            s.push_str(&line(t));
        }
        s.push_str(trs!("\n## Eingang\n", "\n## Inbox\n"));
        for t in self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Open && t.topic_tag().is_none())
        {
            s.push_str(&line(t));
        }
        s.push_str(trs!("\n## Offen\n", "\n## Open\n"));
        for t in self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Open && t.topic_tag().is_some())
        {
            s.push_str(&line(t));
        }

        let mut done: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Done && !(t.on_today && t.done_on == Some(self.today)))
            .collect();
        if !done.is_empty() {
            done.sort_by_key(|t| std::cmp::Reverse(t.done_on));
            s.push_str(trs!("\n## Erledigt\n", "\n## Done\n"));
            for t in done {
                s.push_str(&line(t));
            }
        }
        let mut archived: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|t| t.status == Status::Archived)
            .collect();
        if !archived.is_empty() {
            archived.sort_by_key(|t| std::cmp::Reverse(t.archived_on));
            s.push_str(trs!("\n## Archiv\n", "\n## Archive\n"));
            for t in archived {
                s.push_str(&line(t));
            }
        }

        if !self.lists.is_empty() {
            s.push_str(trs!("\n## Listen\n", "\n## Lists\n"));
            for l in &self.lists {
                s.push_str(&l.to_line());
            }
        }

        let first = self.notes.iter().position(|l| !l.trim().is_empty());
        let last = self.notes.iter().rposition(|l| !l.trim().is_empty());
        if let (Some(a), Some(b)) = (first, last) {
            s.push_str(trs!("\n## Notizen\n", "\n## Notes\n"));
            for l in &self.notes[a..=b] {
                s.push_str(l);
                s.push('\n');
            }
        }
        s
    }

    fn topic_note_lines(&self, name: &str, indent: &str) -> String {
        self.topic_notes
            .get(&tags::key(name))
            .map(|v| v.iter().map(|n| format!("{indent}{n}\n")).collect())
            .unwrap_or_default()
    }

    /// The notes of a topic (empty if there are none).
    pub fn notes_of_topic(&self, name: &str) -> &[String] {
        self.topic_notes
            .get(&tags::key(name))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Writes the file, but only if something changed.
    pub fn save(&mut self) -> Result<(), String> {
        // A task deleted for good in this run leaves its lists now, not only next time.
        list::tidy(self);
        self.assign_numbers();
        let text = self.render();
        if text == self.original {
            return Ok(());
        }
        write_atomic(&self.path, &text).map_err(|e| {
            tr!(
                "Ich kann {} nicht schreiben: {e}",
                "I can't write {}: {e}",
                self.path.display()
            )
        })?;
        self.original = text;
        Ok(())
    }
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("md.neu");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

fn section_of(heading: &str) -> Section {
    let h = heading.trim().to_lowercase();
    let starts = |p: &str| h.starts_with(p);
    // Both languages, so switching breaks nothing.
    if starts("themen") || starts("topics") {
        Section::Topics
    } else if starts("heute") || starts("today") {
        Section::Today
    } else if starts("warte") || starts("waiting") {
        Section::Waiting
    } else if starts("eingang") || starts("inbox") {
        Section::Inbox
    } else if starts("offen") || starts("open") {
        Section::Open
    } else if starts("erledigt") || starts("done") {
        Section::Done
    } else if starts("archiv") {
        Section::Archive
    } else if starts("liste") || starts("lists") {
        Section::Lists
    } else if starts("notiz") || starts("notes") {
        Section::Notes
    } else {
        Section::Unknown
    }
}

/// `1. Arbeit`, `- Haus`, `* Haus` → the name.
fn strip_marker(s: &str) -> &str {
    let s = s.trim();
    if let Some(r) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")) {
        return r.trim();
    }
    let digits = s.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let r = &s[digits..];
        if let Some(r) = r.strip_prefix('.').or_else(|| r.strip_prefix(')')) {
            return r.trim();
        }
    }
    s
}

enum Meta {
    Nr(u32),
    Due(Date),
    Since(Date),
    WaitingFor(String),
    DoneOn(Date),
    ArchivedOn(Date),
    Every(u32),
}

fn parse_meta(inner: &str) -> Option<Vec<Meta>> {
    let mut out = Vec::new();
    for part in inner.split('·') {
        let p = part.trim();
        // Both languages: “Nr. 4 · fällig … · seit …” and “No. 4 · due … · since …”.
        let prefix = |words: &[&str]| words.iter().find_map(|w| p.strip_prefix(w));
        let m = if let Some(r) = prefix(&["Nr.", "No.", "Nr", "No"]) {
            Meta::Nr(r.trim().parse().ok()?)
        } else if let Some(r) = prefix(&["fällig", "due"]) {
            Meta::Due(date::from_file(r)?)
        } else if let Some(r) = prefix(&["seit", "since"]) {
            Meta::Since(date::from_file(r)?)
        } else if let Some(r) = prefix(&["wartet auf", "waiting for"]) {
            let name = r.trim().trim_start_matches('@').trim();
            if name.is_empty() {
                return None;
            }
            Meta::WaitingFor(name.to_string())
        } else if let Some(r) = prefix(&["erledigt", "done"]) {
            Meta::DoneOn(date::from_file(r)?)
        } else if let Some(r) = prefix(&["archiviert", "archived"]) {
            Meta::ArchivedOn(date::from_file(r)?)
        } else if p.eq_ignore_ascii_case("jede Woche") || p.eq_ignore_ascii_case("every week") {
            Meta::Every(1)
        } else if let Some(r) = prefix(&["alle", "every"])
            && let Some(n) = r
                .trim()
                .strip_suffix("Wochen")
                .or_else(|| r.trim().strip_suffix("weeks"))
        {
            Meta::Every(n.trim().parse().ok().filter(|&n| n > 0)?)
        } else {
            return None;
        };
        out.push(m);
    }
    Some(out)
}

/// Splits `Text  [Nr. 4 · seit 20.11.2026]` into text and data. A bracket that
/// doesn't look like Focus data belongs to the text.
fn split_meta(s: &str) -> (&str, Vec<Meta>) {
    if s.ends_with(']')
        && let Some(i) = s.rfind('[')
        && let Some(meta) = parse_meta(&s[i + 1..s.len() - 1])
    {
        return (s[..i].trim(), meta);
    }
    (s.trim(), Vec::new())
}

fn parse_task(line: &str, section: Section, list_date: Date, today: Date) -> Option<Task> {
    let (checked, rest) = if let Some(r) = line.strip_prefix("- [ ]") {
        (false, r)
    } else if let Some(r) = line
        .strip_prefix("- [x]")
        .or_else(|| line.strip_prefix("- [X]"))
    {
        (true, r)
    } else {
        (
            false,
            line.strip_prefix("- ")
                .or_else(|| line.strip_prefix("* "))?,
        )
    };
    let (text, meta) = split_meta(rest.trim());
    if tags::without_no_topic(text).is_empty() {
        return None;
    }
    let mut t = Task::new(text, None, today);
    for m in meta {
        match m {
            Meta::Nr(n) => t.nr = n,
            Meta::Due(d) => t.due = Some(d),
            Meta::Since(d) => t.since = d,
            Meta::WaitingFor(p) => t.waiting_for = Some(p),
            Meta::DoneOn(d) => t.done_on = Some(d),
            Meta::ArchivedOn(d) => t.archived_on = Some(d),
            Meta::Every(n) => t.every = Some(n),
        }
    }
    t.status = match section {
        Section::Done => Status::Done,
        Section::Archive => Status::Archived,
        _ if checked => {
            t.on_today = section == Section::Today;
            Status::Done
        }
        Section::Today => Status::Today,
        Section::Waiting => Status::Waiting,
        _ => Status::Open,
    };
    if t.status == Status::Done && t.done_on.is_none() {
        t.done_on = Some(if section == Section::Today {
            list_date
        } else {
            today
        });
    }
    if t.status == Status::Archived && t.archived_on.is_none() {
        t.archived_on = Some(today);
    }
    if t.status != Status::Waiting {
        t.waiting_for = None;
    }
    Some(t)
}

fn line(t: &Task) -> String {
    let mut meta = Vec::new();
    if !t.is_active() && t.nr > 0 {
        // Stays reserved as long as it is in the archive, see `assign_numbers`.
        meta.push(tr!("Nr. {}", "No. {}", t.nr));
    }
    let due = |d| tr!("fällig {}", "due {}", date::to_file(d));
    match t.status {
        Status::Done => {
            if let Some(d) = t.due {
                meta.push(due(d));
            }
            if let Some(d) = t.done_on {
                meta.push(tr!("erledigt {}", "done {}", date::to_file(d)));
            }
        }
        Status::Archived => {
            if let Some(d) = t.due {
                meta.push(due(d));
            }
            if let Some(d) = t.archived_on {
                meta.push(tr!("archiviert {}", "archived {}", date::to_file(d)));
            }
        }
        _ => {
            meta.push(tr!("Nr. {}", "No. {}", t.nr));
            if let Some(d) = t.due {
                meta.push(due(d));
            }
            if let Some(p) = &t.waiting_for {
                meta.push(tr!("wartet auf @{p}", "waiting for @{p}"));
            }
            meta.push(tr!("seit {}", "since {}", date::to_file(t.since)));
        }
    }
    match t.every {
        Some(1) => meta.push(tr!("jede Woche", "every week")),
        Some(n) => meta.push(tr!("alle {n} Wochen", "every {n} weeks")),
        None => {}
    }
    let check = if t.status == Status::Done { "x" } else { " " };
    let mut out = format!("- [{check}] {}  [{}]\n", t.text, meta.join(" · "));
    for n in &t.notes {
        out.push_str(&format!("  {n}\n"));
    }
    out
}

/// An indented line with a checkbox stays a task, not a note.
fn is_checkbox(line: &str) -> bool {
    ["- [ ]", "- [x]", "- [X]", "* [ ]"]
        .iter()
        .any(|p| line.starts_with(p))
}

/// The links in a line (`https://…`, `http://…`).
pub fn links(line: &str) -> Vec<String> {
    line.split_whitespace()
        .filter_map(|w| {
            let start = w.find("https://").or_else(|| w.find("http://"))?;
            let url = w[start..].trim_end_matches([',', '.', ')', ';', '>']);
            (url.len() > "https://".len()).then(|| url.to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i16, m: i8, d: i8) -> Date {
        jiff::civil::date(y, m, d)
    }

    fn today() -> Date {
        day(2026, 11, 26)
    }

    fn parse_text(text: &str) -> Store {
        Store::parse(text, PathBuf::from("test.md"), today())
    }

    const BEISPIEL: &str = "\
## Themen
1. Arbeit
2. Projekt
3. Gesundheit
---
- Haus

## Heute · 26.11.2026
- [x] Angebot schicken #arbeit  [erledigt 26.11.2026]
- [ ] Präsentation vorbereiten #arbeit  [Nr. 2 · fällig 27.11.2026 · seit 20.11.2026]

## Warte auf
- [ ] Fotos schicken @anna  [Nr. 5 · wartet auf @anna · seit 21.11.2026]

## Eingang
- [ ] Mama zurückrufen  [Nr. 7 · seit 25.11.2026]

## Offen
- [ ] Keller ausmisten #haus  [Nr. 3 · seit 10.11.2026]
";

    #[test]
    fn an_own_file_stays_the_same_when_read_and_written() {
        let s = parse_text(BEISPIEL);
        let wieder = parse_text(&s.render());
        assert_eq!(s.render(), wieder.render());
        assert_eq!(s.tasks.len(), 5);
        assert!(!s.suggested);
        assert!(
            s.render()
                .contains("[Nr. 2 · fällig 27.11.2026 · seit 20.11.2026]")
        );
    }

    #[test]
    fn section_decides_the_state() {
        let s = parse_text(BEISPIEL);
        let status = |nr| s.tasks[s.find(nr).unwrap()].status;
        assert_eq!(status(2), Status::Today);
        assert_eq!(status(5), Status::Waiting);
        assert_eq!(status(7), Status::Open);
        assert_eq!(s.done_today().len(), 1);
    }

    #[test]
    fn only_topics_above_the_line_are_important() {
        let s = parse_text(BEISPIEL);
        let t = |nr| &s.tasks[s.find(nr).unwrap()];
        assert!(s.is_important(t(2)));
        assert!(!s.is_important(t(3)));
        assert!(!s.is_important(t(7)));
        assert!(s.is_urgent(t(2)));
    }

    #[test]
    fn more_than_three_topics_above_the_line_move_down() {
        let s = parse_text("## Themen\n1. A\n2. B\n3. C\n4. D\n---\n- E\n");
        assert_eq!(s.important, vec!["A", "B", "C"]);
        // D and E have no tasks and are therefore dropped completely.
        assert!(s.other.is_empty());
    }

    #[test]
    fn hand_written_lines_get_number_and_date() {
        let s = parse_text("## Offen\n- Steuererklärung #finanzen\n- [ ] Fahrrad reparieren\n");
        assert_eq!(s.tasks.iter().filter(|t| t.nr > 0).count(), 2);
        assert_eq!(s.other, vec!["Finanzen"]);
        assert!(
            s.render()
                .contains("- [ ] Fahrrad reparieren  [Nr. 2 · seit 26.11.2026]")
        );
    }

    #[test]
    fn duplicate_numbers_are_reassigned() {
        let s = parse_text(
            "## Offen\n- [ ] A  [Nr. 1 · seit 26.11.2026]\n- [ ] B  [Nr. 1 · seit 26.11.2026]\n",
        );
        let mut nrs: Vec<u32> = s.tasks.iter().map(|t| t.nr).collect();
        nrs.sort();
        assert_eq!(nrs, vec![1, 2]);
    }

    #[test]
    fn square_brackets_in_the_text_stay_text() {
        let s = parse_text(
            "## Offen\n- [ ] Notiz [wichtig]  [Nr. 1 · seit 26.11.2026]\n- [ ] Liste [a]\n",
        );
        assert_eq!(s.tasks[0].text, "Notiz [wichtig]");
        assert_eq!(s.tasks[1].text, "Liste [a]");
    }

    #[test]
    fn a_new_day_suggests_urgent_and_important_first() {
        let gestern = BEISPIEL.replace("## Heute · 26.11.2026", "## Heute · 25.11.2026");
        let mut text = gestern.replace(
            "## Offen\n",
            "## Offen\n- [ ] Bericht #arbeit  [Nr. 9 · fällig 26.11.2026 · seit 01.11.2026]\n- [ ] Laufen #gesundheit  [Nr. 10 · seit 01.11.2026]\n",
        );
        text.push_str(
            "- [ ] Unwichtig dringend #haus  [Nr. 11 · fällig 26.11.2026 · seit 25.11.2026]\n",
        );
        let s = parse_text(&text);
        assert!(s.suggested);
        let today: Vec<&str> = s
            .today_open()
            .iter()
            .map(|&i| s.tasks[i].text.as_str())
            .collect();
        assert_eq!(
            today,
            vec![
                "Bericht #arbeit",
                "Präsentation vorbereiten #arbeit",
                "Laufen #gesundheit"
            ]
        );
        // Yesterday's done task doesn't count today any more.
        assert!(s.done_today().is_empty());
        // Done tasks keep their number as long as they're in the archive.
        assert!(s.render().contains(
            "## Erledigt\n- [x] Angebot schicken #arbeit  [Nr. 1 · erledigt 26.11.2026]"
        ));
    }

    #[test]
    fn unimportant_without_date_moves_to_archive_after_30_days() {
        let s = parse_text(
            "## Offen\n\
             - [ ] Alt  [Nr. 1 · seit 20.10.2026]\n\
             - [ ] Alt mit Termin  [Nr. 2 · fällig 20.12.2026 · seit 20.10.2026]\n\
             - [ ] Neu  [Nr. 3 · seit 20.11.2026]\n",
        );
        let archiv: Vec<&str> = s
            .tasks
            .iter()
            .filter(|t| t.status == Status::Archived)
            .map(|t| t.text.as_str())
            .collect();
        assert_eq!(archiv, vec!["Alt"]);
        assert_eq!(s.messages.len(), 1);
    }

    #[test]
    fn unknown_lines_are_not_lost() {
        let s = parse_text("## Offen\nirgendein Gedanke\n\n## Notizen\nIdee für später\n");
        let out = s.render();
        assert!(out.contains("## Notizen\nirgendein Gedanke\nIdee für später\n"));
    }

    #[test]
    fn the_archive_is_gone_after_14_days() {
        let s = parse_text(
            "## Erledigt\n\
             - [x] Frisch  [Nr. 4 · erledigt 13.11.2026]\n\
             - [x] Alt  [Nr. 5 · erledigt 11.11.2026]\n\
             ## Archiv\n\
             - [ ] Gestrichen  [archiviert 20.11.2026]\n",
        );
        let texte: Vec<&str> = s.tasks.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texte, vec!["Frisch", "Gestrichen"]);
        // What is in the archive has a number for restoring.
        assert!(s.find_restorable(4).is_some());
        assert!(s.tasks[1].nr > 0);
        assert!(s.find(4).is_none());
    }

    #[test]
    fn a_missed_repeat_moves_on() {
        // 2026-11-26 is a Thursday; it was due on Monday, Nov 9.
        let s = parse_text(
            "## Offen\n- [ ] Wochenplan  [Nr. 1 · fällig 09.11.2026 · seit 01.11.2026 · jede Woche]\n",
        );
        assert_eq!(s.tasks[0].due, Some(day(2026, 11, 23)));
        let s = parse_text(
            "## Offen\n- [ ] Gießen  [Nr. 1 · fällig 09.11.2026 · seit 01.11.2026 · alle 2 Wochen]\n",
        );
        assert_eq!(s.tasks[0].due, Some(day(2026, 11, 23)));
        assert!(s.render().contains("alle 2 Wochen]"));
        let s = parse_text(
            "## Offen\n- [ ] Miete  [Nr. 1 · fällig 16.11.2026 · seit 01.11.2026 · alle 4 Wochen]\n",
        );
        assert_eq!(s.tasks[0].due, Some(day(2026, 11, 16)));
        assert!(!s.is_overdue(&s.tasks[0]));
    }

    #[test]
    fn waiting_without_person_is_open_again() {
        let s = parse_text(
            "## Warte auf\n- [ ] Rückmeldung  [Nr. 1 · seit 26.11.2026]\n- [ ] Fotos @anna\n",
        );
        assert_eq!(s.tasks[0].status, Status::Open);
        assert_eq!(s.tasks[1].status, Status::Waiting);
        assert_eq!(s.tasks[1].waiting_for.as_deref(), Some("anna"));
    }
}
