# Focus

*English · [Deutsch](README.de.md)*

**Less list, more done.** A small terminal helper for macOS and Linux that
answers one question every morning: *What's on for today?*

**Website:** [kleineloesungen.github.io/cli-focus](https://kleineloesungen.github.io/cli-focus/) – a short tour with
real output. It's in English and German, follows your browser's language, and
the switch at the top changes it.

## The idea

* You write tasks down as they come to you: one sentence, done.
* Focus works out on its own what is **urgent** (due within two days or
  overdue) and what is **important** (its topic is above the line, see below).
* **Today** holds at most **three** open tasks, and at most **three** topics
  are **important**. No more, so that choosing stays necessary. (You can change
  both numbers in `focus setup`, from 1 to 9.)

You don't set priorities and you don't estimate hours.

## Quick start

```bash
brew install kleineLoesungen/tap/focus   # or see "Install, update, remove"
focus setup                              # language, file location, shortcut f
focus + prepare slides #work friday      # write something down
focus                                    # what's on for today
```

All commands: `focus help`. This manual in the terminal: `focus manual`.

---

## Typical situations

### In the morning: what's on for today?

```
focus
```
```
 Thursday, November 26                                         1 of 3 done
 ──────────────────────────────────────────────────────────────────────────

 TODAY
     ✓ send offer to client                                         #work
   2 ▶ prepare presentation                         due tomorrow    #work
   4 · buy running shoes                                            #health

 URGENT, BUT NOT IMPORTANT   → do it quickly or delegate
   6 · file travel expenses                         due tomorrow    #home

 4 more open · 2 waiting on others
 2 have been sitting for a while → focus review
```

The number is the task's **number**, ▶ shows what to start with. In the
morning Focus puts the list together itself (urgent and important first); you
can swap any time.

```
focus today 5             task 5 on today
focus today 5 instead 2   swap when today is full
focus later 2             take it off today again
focus done 2              check it off – that frees up a spot
```

Before a task goes onto today, Focus checks whether something more important
is open. The order is: important and urgent, important, urgent, neither. If
there's anything higher up, Focus says how many and shows up to three, and
asks whether this task still matches your focus:

```
 Task 4 is neither important nor urgent.
 There are 3 more important tasks (1 important and urgent, 1 important, 1 urgent):
     1  file taxes · #work · due tomorrow (Friday, Nov 27)
     2  website copy · #work
     3  travel expenses · no topic · due tomorrow (Friday, Nov 27)
 Does task 4 still match your focus for today? [y/N]
```

Enter means no. Tasks from the same command (`focus today 1 2 4`) don't count
as more important. Without a terminal to ask in, for example in the browser,
Focus does it anyway and adds a note with the numbers.

### Something comes to mind

```
focus + prepare presentation #work tomorrow
```
```
 ✓ Task 1: prepare presentation · #work · due tomorrow (Friday, Nov 27)
```

`#topic` and `@person` are optional, and so is the date. It goes **at the
end** (`today`, `tomorrow`, `friday`, `next friday`, `2026-12-03`, `in 2 weeks`,
`next week`). If something is due **today**, it goes straight onto today's
list, as long as there's room.

Things that come up regularly get a **repeat** at the end:

```
focus + write weekly plan #work every monday
focus + water the plants every 2 weeks on friday
```

When you check one off, Focus creates the next one right away. If you miss a
date, it moves on to the next one instead of piling up. Change it with
`focus edit 4 every 4 weeks monday`, end it with `no repeat` or
`focus drop 4`.

With characters like `'` or `?` in the text: just type `focus +` and Focus asks.

### Keeping more about it: notes and links

```
focus note 5 https://figma.com/file/abc
focus note 5 contact is Max, budget is in the offer
focus 5
```
```
 5  website relaunch
     #work · due Dec 12 · since today

   5.1  https://figma.com/file/abc
   5.2  contact is Max, budget is in the offer
```

A note is one line of text or a link. `focus note 5.2 …` replaces the second
one, `focus note 5.2 delete` deletes it. `focus note 5` on its own goes through
the notes: a digit picks one, then [e] edit or [d] delete, [n] adds a new one.
After `focus note 5.` the Tab key shows the notes with their text, so you don't
have to remember the numbers. `focus open 5` opens the link in the browser (if
there are several, Focus asks which).

Topics have notes too: `focus note #work Wiki: https://…`. They then appear at
the bottom of `focus #work`.

In the lists you only see a mark after the text, ↗ for a link, ✎ for other
notes. In the file the notes are indented below their task or topic, and the
same goes for the page for your phone. They stay when you edit the task, put it on
today or archive it, and come along with a repeat.

### Something changed

```
focus edit 4 #home @tom friday        topic, person, date
focus edit 4 basement and attic       new text, the rest stays
focus edit 4 no date                  also: no topic (#none), no @anna, no repeat
```

### Planning in peace

If you don't want to look through five views in the morning before you know
what today is about:

```
focus plan
```
```
 Plan for today                                              Today: 0 of 3
 ──────────────────────────────────────────────────────────────────────────
 1 overdue · 2 due soon · 4 important, no rush · 1 to follow up

 IMPORTANT AND URGENT
  Today
     1  file taxes · #work · 2 days overdue · for 9 days
  Tomorrow
     5  check offer · #work · due tomorrow · for 3 days

 IMPORTANT, NO RUSH
  Next 7 days
     3  draft concept · #work · due Friday · for 2 days
  No date
     4  sketch strategy · #work · for 5 days
 …

 Put on today: focus today <no>
```

The top line sums up where things stand. Below are the candidates in the order
from above: important and urgent, important with no rush, urgent, and finally
what's with others and due or sitting for a while. Within each group they are
sorted by due date: today (or already past), tomorrow, the day after, the next
7 days, no date. Whatever is due later, Focus leaves out and only counts.
Whatever is neither important nor urgent, `focus plan` doesn't suggest. The
browser shows the same.

### Getting started right now

```
focus now
```

The screen shows only the task with ▶ and a 25-minute clock.
`d` done, `p` pause, `l` later, `q` back.

### The overview of everything

```
focus all
```
```
                         URGENT                         NOT URGENT
           ┌────────────────────────────────┬────────────────────────────────┐
 IMPORTANT │  2 ▶ prepare present… tomorrow │  5   website copy       Dec 12 │
           │                                │  3   plan vacation             │
           │                                │  4 ▶ buy running shoes         │
           │                         DO · 1 │                       PLAN · 3 │
           ├────────────────────────────────┼────────────────────────────────┤
     MINOR │  6   file travel exp… tomorrow │  7   clear out basem…  18 days │
           │                                │ 10   call mom back             │
           │          QUICK OR DELEGATE · 1 │                      DROP? · 2 │
           └────────────────────────────────┴────────────────────────────────┘
 7 open, ▶ 2 of them on today · 2 with others: focus people
```

Every open task is there, the count per quadrant at the bottom right, the
total below. What's with others is in `focus waiting`.

**Plan** is the most valuable corner: it never pushes, and that's why it's
the easiest to lose. Whatever sits under **Drop?** for 30 days without a date,
Focus moves to the archive on its own.

### What's due when?

```
focus agenda
```
```
 Due dates                                               5 with a due date
 ──────────────────────────────────────────────────────────────────────────

 OVERDUE
   1 ▶ file taxes                                  2 days overdue  #work

 TOMORROW   Monday, Nov 30
   7 · prepare presentation                                        #work
   6 · file travel expenses

 WEDNESDAY   Dec 2
   9 · send photos                                    with @anna

 LATER
   8 · order jerseys                                       Dec 12  #club

 ▶ is on today · 3 without a due date: focus all
 pick for today: focus plan
```

Everything with a due date by day: overdue first, the next seven days one by
one, then the rest. What's with others is included, ↻ marks what repeats.

### Checked off by accident?

```
focus archive
```
```
 DONE
   2 ✓ water the plants                                           today  #home

 DROPPED
   3 × file travel expenses                                   yesterday

 Bring back: focus restore <no> · after 14 days Focus deletes for good
```

`focus restore 2` brings the task back, onto today if it was there. Done and
dropped tasks keep their number while they're in the archive, and are **gone
for good after 14 days**. Sooner if you like: `focus archive delete 2` deletes
task 2 for good, `focus archive delete all` everything, in the terminal and in
the browser alike. Their notes go with them, and `focus restore` can't bring them back.

### Where am I stuck in a topic?

```
focus #work
```
```
 #work   important
   2 ▶ prepare presentation                      due tomorrow
   5 · website copy                                due Dec 12

 WITH OTHERS
   8 · review contract                              with @tom  for 12 days

 Done in the last 7 days: send offer to client
```

`focus #none` shows what doesn't have a topic yet. Give it one with
`focus edit 3 #home`; `focus edit 3 #none` takes it away again. `#none` (and
the German `#ohne`) means "no topic" everywhere, so Focus never creates a topic
called "None".

### Am I making progress on what matters to me?

```
focus topics
```
```
 YOUR TOPICS      open    last 7 days
    #family          2    ○ ○ ○ ○ ○ ○ ○
    #health          1    ○ ○ ○ ○ ○ ○ ○
    #work            3    ○ ○ ○ ○ ○ ○ ●
 ─── important ──────────────────────────────
    #home            2    ○ ○ ○ ○ ○ ○ ○
    #none            1    no topic
```

One dot per day, today is on the right. At most three topics are above the
line (or as many as you set in `focus setup`); the first ones you create land
there on their own. They have no order: important is important.

You change which ones are important with `focus topics order`. It shows every
topic with its number, its open tasks and whether it's important right now:

```
 Order topics                                           3 of 3 important
 ──────────────────────────────────────────────────────────────────────────

    1  #family        2 open   important
    2  #health        1 open   important
    3  #home          2 open
    4  #work          3 open   important

 Pick the important ones: focus topics order 1 2 4
 Swap one:        focus topics order 3 instead 4
```

The numbers go by the alphabet and don't change when you reorder. In the
terminal Focus asks right away; in the browser you type the command.

```
focus topics order 1 2 3           exactly these are important, all others not
focus topics order 3 instead 4     #home becomes important, #work no longer
focus topics rename wrok work      everywhere; if "work" exists, they merge
```

### You're meeting Anna

```
focus @anna
```
```
 @anna
   3 · plan vacation @anna                                      #family

 WAITING FOR @anna
   9 · send weekend photos                                      for 5 days
```

`focus people` lists everyone you have something open with.

### A meeting is coming up: a list

For Tuesday's team meeting you gather what you want to bring up:

```
focus list standup until tuesday
```
```
 ✓ List standup made, until Tuesday Dec 1

 TO ADD   oldest first
   2 · send offer to Miller                             due today  #work
   8 · review contract                     due tomorrow · with @tom  for 12 days
  14 · budget for next year                                        #work

 Numbers for the list (Enter: later): 2 8 14
```

Every open task, the oldest on top. Type the numbers right away, or later with
`focus list standup 2 8 14`. `focus list standup` shows the list, sorted into
open, waiting for, done and dropped. `focus list standup without 8` takes a task
off again. The day after the meeting the list disappears by itself; the tasks
stay. `focus list` shows all lists, `focus list standup delete` deletes one
early. The name is one word.

### What am I still waiting for?

```
focus delegate 8 @tom     task 8 is now with @tom
focus waiting
```
```
 WAITING FOR   → follow up: focus review
   8 · review contract                     due tomorrow · with @tom  for 12 days
   9 · send holiday photos                               with @anna  for 5 days
```

What's been waiting longest is on top, with its due date if it has one. When
something comes back done:
`focus done 8`.

### Where was that again?

```
focus search offer
```
```
 FOUND: OFFER
   4 · check offer ✎                                    due Friday  #work
```

Focus searches text, topic, people and notes. Several words must all appear,
case doesn't matter, and `pruefen` also finds `prüfen`. Matches in the archive
appear faded below.

Notes on topics are found too, and they come first. That makes them a small
cheat sheet per topic: logins, addresses, steps you look up again and again.
The topic name counts as part of the note:

```
focus note #work VPN: vpn.company.com, profile "Office"
focus search work vpn
```
```
 TOPIC NOTES
   #work.1  VPN: vpn.company.com, profile "Office"
```

`focus #work` shows all notes of a topic, `focus open #work.1` opens a link
in one.

### On the go: look things up and write them down

```
focus mobile ~/Dropbox/Focus
```

From now on Focus writes two files to that folder every time it runs:
`Focus.html` to look at and `Focus-new.md` for whatever comes to mind on the
go. Which service brings the folder to your phone is up to you: iCloud Drive,
Google Drive, Dropbox, OneDrive, Nextcloud, Syncthing – Focus only writes
files. An Android phone can't reach iCloud Drive; for iPhone and Android
together, pick another service. Prefer `.txt` for new things?
`focus mobile ~/Dropbox/Focus/Focus-new.txt`.

**Looking things up.** `Focus.html` shows the current state in the style of
`focus web`: what's on today, what's due soon, what you're waiting for and
everything open by topic, with notes and links you can tap. Dates are written
out instead of "tomorrow", because you might read it later. Light or dark,
whatever your phone is set to. The page needs no script, so even the preview
in the Files app shows it; on the iPhone, for example, with a shortcut that
gets the file and shows it in Quick Look, on Android in the browser.

**Writing things down.** `Focus-new.md` only holds a short hint and the
section "New":

```
# Focus · new

One line per task under “New”, like with “focus +” …

## New
- order jerseys #club friday
idea for the training path
```

One line per task, like with `focus +`. The next time it runs, Focus picks up
the lines, creates them as tasks and empties the section; until then the page
lists them under "Not picked up yet". Because "New" is at the end, appending a
line to the file is enough. iPhone Shortcuts and Android automation apps can
do that, so you can even use your voice without opening the file. Checking off
and changing happens on the computer.

Your `Focus.md` stays where it is: both files are just copies. `focus mobile`
shows where they are, `focus mobile off` turns them off.

**No sync folder: a link.** Instead of a folder, `focus mobile` also takes a
Nextcloud share link or a WebDAV folder:

```
focus mobile https://cloud.example.org/s/AbC123
```

In Nextcloud (version 29 or later), share a folder by link, with editing and
preferably with a password. Focus asks for the password, checks the link and
names the two addresses for your phone. A shortcut gets the page with "Get
contents of URL". It adds new things by getting the file for new things,
appending the line and writing it back with PUT; for a share link with the user
`anonymous`, the share's password and the header
`X-Requested-With: XMLHttpRequest`. For another WebDAV server, give the
folder's address; Focus then asks for a user and password, ideally an app
password.

Focus syncs in the background after every call, so you never wait for the
network. What you write down on your phone is fetched by one sync and taken
over by the next call; `focus mobile sync` does both right away. If a sync
fails, for example without a network, Focus tells you on the next call. The
password is kept in the settings, which are then readable only by you. For the
link, Focus needs `curl`, which macOS and almost every Linux already have.

### Once a week: review

```
focus review
```

Focus goes through what is **overdue** (from the day after the due date) and
what has been sitting for two weeks (or for one week with someone else). One
key per task:

```
 file taxes · no topic · due since yesterday · since yesterday
 [t] today  [n] new date  [w] this week  [o] give a topic
 [k] keep  [d] done  [x] drop
```

For delegated tasks there's also `[f] follow up` (puts "Follow up with Tom: …"
on today) and `[m] back to me`.

At the end comes the archive, if there's anything in it: Focus lists what's
done and dropped and asks `Delete for good? [a] all · [o] one by one · Enter
keeps all`. `[a]` deletes them all, `[o]` goes through them one by one:
`[d]` deletes, Enter keeps it, `q` stops. The question also comes if you
stopped earlier with `q`. Without a
terminal, for example in the browser, `focus review` shows the archive with the
commands to delete from it.

---

## All commands

| Command | |
|---|---|
| `focus` | what's on for today |
| `focus + text #topic @person date` | write it down |
| `focus today 4` · `later 4` · `done 4` | today's list |
| `focus edit 4 …` | change text, topic, person, date |
| `focus 4` · `note 4 …` · `note 4.2 …` · `open 4` | a task with its notes · add a note · change one · open a link |
| `focus drop 4` | get rid of it (14 days in the archive) |
| `focus archive` · `focus restore 4` | see what's done · bring it back |
| `focus archive delete 4` · `archive delete all` | delete one · everything, for good |
| `focus now` | just one task, with a clock |
| `focus all` | the four quadrants |
| `focus agenda` | everything with a due date, by day |
| `focus plan` | candidates for today, by due date |
| `focus #work` · `focus topics` | one topic · all topics |
| `focus #none` | tasks without a topic |
| `focus topics order` · `order 3 instead 4` | pick the important topics · swap one |
| `focus topics rename a b` | rename or merge a topic |
| `focus @anna` · `focus people` | one person · everyone |
| `focus delegate 4 @tom` · `focus waiting` | hand it off · what's with others |
| `focus search word …` | find tasks and notes on topics, also in the archive |
| `focus review` | go through what got stuck |
| `focus list name until date` · `list name 3 7` · `list name without 7` | gather tasks for a meeting · add · take off |
| `focus file` | open the task file in a text editor |
| `focus file move place` | move the task file somewhere else |
| `focus mobile folder` · `mobile link` · `mobile sync` · `mobile off` | page for your phone to look at, file for new things |
| `focus web` | Focus in a browser tab |
| `focus setup` | language, places, shortcut `f`, Tab key |
| `focus help` | the short overview |
| `focus manual` · `manual mobile` | this manual, or just the matching section |

The German commands always work too (`focus heute 4`, `focus fertig 4`,
`morgen`, `jeden montag`), even when Focus speaks English.

Instead of `focus` you can type `f` (see setup). The **Tab key** completes
commands, numbers with their text, `#topics`, `@people`, dates and repeats –
pressing Tab twice shows the list, grouped:

```
focus done ⇥⇥
Today
7   travel expenses  · today
1   prepare presentation  · tomorrow
#work · important
2   website copy  · Dec 12
No topic
5   call mom back
With others
6   send photos  · with @anna
```

Where the next word is up to you, such as the name of a new list after
`focus list`, Tab shows a hint instead: `new list: focus list <name> until <date>`.

When you write down or edit a task, Tab shows dates with the day next to them
and walks you through longer ones step by step:

```
focus + report ⇥⇥
Dates
today           Thu Nov 26
tomorrow        Fri Nov 27
…
in              in 3 days · in 2 weeks · in 1 month
Repeats
every           every monday · every 2 weeks friday

focus + report every 2 weeks ⇥⇥
monday          from Mon Nov 30
…
```

---

## Your data

Everything is in one text file, at first `Documents/Focus.md`. You can read
and edit it with any editor (`focus file`); a new line `- fix bike #home` is
enough, Focus fills in the rest. Indented lines below a task are notes for
that task. Lists are at the end under `## Lists`, one line per list. Done and
dropped tasks are deleted after 14 days. No account, no
cloud – unless your Mac backs up the Documents folder to iCloud, or you put the
file into a sync folder yourself or turn on `focus mobile`.

Move it elsewhere with `focus file move ~/Planning` (a folder gets `Focus.md`,
a `.md` file keeps its name). Focus moves the file and remembers the place. If
there's already a task file there, Focus asks whether to use it and overwrites
nothing. The places are stored in `~/.config/focus/einstellungen`;
`focus setup` asks about them too.

The file is written in the language Focus speaks, and read in both: switching
languages changes the headings, nothing gets lost.

## Settings

`focus setup` writes them to `~/.config/focus/einstellungen` (or
`$XDG_CONFIG_HOME/focus/einstellungen`), one line per value. You can edit the
file by hand; lines Focus doesn't know stay.

| Key | Meaning | Example |
|---|---|---|
| `datei` | the task file | `~/Documents/Focus.md` |
| `unterwegs` | folder or link for your phone (`focus mobile`) | `~/Dropbox/Focus` |
| `unterwegs-benutzer`, `unterwegs-passwort` | login for a WebDAV link (file is then readable only by you) | – |
| `sprache` | `en` or `de` | `en` |
| `heute` | at most this many open tasks on today (1–9) | `3` |
| `wichtig` | at most this many important topics (1–9) | `3` |
| `wochenende` | Saturday and Sunday count for "due in … days" | `ja` |
| `leeren` | clear the window before each command | `nein` |

Environment variables, mostly for trying things out:

| Variable | Meaning |
|---|---|
| `FOCUS_DATEI` | use this task file instead |
| `FOCUS_EINSTELLUNGEN` | use this settings file instead |
| `FOCUS_SPRACHE` / `FOCUS_LANG` | `en` or `de` for this call |
| `FOCUS_UNTERWEGS` | folder for the phone files for this call (empty or `aus`: none) |
| `FOCUS_BROWSER` | program that opens links |
| `FOCUS_HEUTE` | pretend today is this date (`2026-11-26`) |
| `NO_COLOR` | no colors |

## In the browser: `focus web`

If you work in the browser a lot anyway: `focus web` opens Focus as a tab,
looking just like the terminal. Today's list is always on top, below it the
answer to your last command, and at the very bottom you type as usual
(`+ report #work friday`, a leading `focus` is fine). Also:

- **Click:** a task number shows the task with its notes, `#topic` everything
  in the topic, `@person` everything with that person. A link opens in a new
  tab.
- **Tab key** completes like in the shell, **↑** brings back earlier commands.
- When you come back to the tab, the list is up to date, even after changes in
  the terminal.
- **Adjust the overview:** "▾ Overview" at the top left collapses the list,
  dragging the line below it changes its height (double-click collapses too).
- **Light or dark:** the button at the top right switches between auto (like
  the system), light and dark. The browser remembers both.
- A quiet rain of digits and Focus characters falls in the background. Typing
  `regen` turns it off and on again. If you've set "Reduce motion" on your Mac,
  you won't get it.

The tab works as long as `focus web` runs in the terminal (Ctrl+C stops it).
Focus only listens on `127.0.0.1:4711`, so it's only reachable from your
computer; use another port with `focus web 4712`. Things that ask questions in
the terminal (going through notes, ordering topics, review) don't work in the
browser; there Focus tells you how to do it with a command.

## What Focus deliberately can't do

No priority levels, no subtasks (a list only gathers for one meeting and goes
afterwards), no address book, no notifications, no
sharing with others (the page for your phone is for you). And no fourth important
topic. Each of those would be something that needs looking after.

---

## Install, update, remove

Focus runs on macOS (Apple Silicon and Intel) and Linux.

**With Homebrew** (macOS and Linux):

```bash
brew install kleineLoesungen/tap/focus
```

**Without Homebrew** a script downloads the right program from GitHub to
`~/.cargo/bin`:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/kleineLoesungen/cli-focus/releases/latest/download/focus-installer.sh | sh
```

**From source:** with [Rust](https://rustup.rs), in the project folder
`cargo install --path .`.

Then once:

```bash
focus setup
```

`focus setup` first asks for the language (English or German; new
installations start in English, existing ones with a German task file stay
German), then where your tasks should live, whether Focus should write
anything for your phone, how many tasks today and how many important topics there may be (1 to 9,
3 if you don't say), whether Saturday and Sunday count for "due in … days"
(without them, on Friday a task for Monday is already urgent), whether `f` should work as a shortcut, whether every new terminal window
shows today's list, whether the Tab key should complete (zsh) and whether
Focus should clear the window before each command. For that it writes a marked
block into your `.zshrc` and the settings into `~/.config/focus/einstellungen`.
In zsh, `focus` and `f` are set up there with `noglob`, so links with `?` or
`*` don't trip up zsh ("no matches found").

**A window just for Focus:** with `leeren = ja` in the settings, Focus clears
the visible area before each command. The command is shown on top in grey
(`› focus + report tomorrow`), the answer below. The history stays; scrolling
up or `⌘↑` shows the old output. If you redirect the output
(`focus | grep …`), nothing is cleared.

You can drag a folder from Finder into the terminal instead of typing the
path.

**On Linux**, `focus setup` writes to `.bashrc` for bash. Tab completion is
only available for zsh. Focus opens links and `focus file` with `xdg-open`;
when uninstalling, your tasks go to the desktop trash if you want
(`~/.local/share/Trash`).

**Update:** `brew upgrade focus`, the script again, or `cargo install --path .`
– depending on how you installed. Your tasks stay.

**From "fokus" to "focus":** the program and file used to be called `fokus`
and `Fokus.md`. Focus simply keeps using an existing `Documents/Fokus.md` and
the settings from `~/.config/fokus/`, and stays in German if that file is
German. Afterwards run `focus setup` once, so the block in `.zshrc` and the
shortcut `f` point to the new program, and remove the old one:
`cargo uninstall fokus`.

**Remove:** `focus uninstall`. It first shows what it will do and asks. Your
tasks stay unless you explicitly say yes – then they go to the trash. It
deletes the settings too, but not the files for your phone.

To try things out with a practice file: `export FOCUS_DATEI=/tmp/practice.md`.
While that's set, Focus leaves your files for your phone alone (unless you also set
`FOCUS_UNTERWEGS`). `FOCUS_SPRACHE=de` or `en` sets the language for one call.

## Development

```bash
cargo test                                   # unit tests and tests/cli.rs
cargo clippy --all-targets -- -D warnings
cargo fmt
```

| Path | |
|---|---|
| `src/main.rs` | command line: which command does what |
| `src/store.rs` | reading and writing the task file, rules for urgent and important |
| `src/ops.rs` | changes to tasks and topics |
| `src/view.rs` | all views as text |
| `src/i18n.rs` | languages: `tr!("Deutsch", "English")`, command names |
| `src/away.rs`, `src/link.rs` | files for your phone, sync via share link or WebDAV |
| `src/web.rs`, `src/web.html` | `focus web`; HTTP interface in `openapi.yaml` |
| `tests/` | end-to-end tests of the binary |
| `docs/index.html` | product page; decisions in `docs/adr/` |

Dependencies: [jiff](https://crates.io/crates/jiff) for dates and the local
time zone, [crossterm](https://crates.io/crates/crossterm) for the terminal,
[unicode-width](https://crates.io/crates/unicode-width) for column widths.

Changes are listed in [CHANGELOG.md](CHANGELOG.md); versions follow
Semantic Versioning. A new version comes out with a tag: raise `version` in
`Cargo.toml` and `openapi.yaml`, add the changelog entry and merge, then
`git tag v0.3.4 && git push origin v0.3.4`. Tag and version must match,
otherwise the release stops. GitHub then builds the programs for macOS and
Linux, attaches them and an SBOM (CycloneDX) to a release and updates the
Homebrew formula.

## License

GPL-3.0, see [LICENSE](LICENSE).
