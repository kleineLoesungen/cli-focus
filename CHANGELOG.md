# Changelog

All notable changes to Focus are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before 1.0.0
anything may still change.

## [0.3.9] - 2026-12-18

### Fixed

- Tab after `focus list` shows how to make a new list, also in the browser,
  instead of nothing or the only existing name. After a new name it offers
  `until` and dates, without repeats.

## [0.3.8] - 2026-12-11

### Added

- `focus list`: gather tasks for a meeting. `focus list standup until monday`
  makes a list and shows every open task, the oldest first; in a terminal
  you type the numbers right away, elsewhere a hint shows the command.
  `focus list standup 3 7` adds, `focus list standup without 7` takes off,
  `focus list standup` shows it sorted into open, waiting for, done and
  dropped. The day after its date the list is deleted by itself; the tasks
  stay. In the file, lists are one line each under `## Lists`.

## [0.3.7] - 2026-12-02

### Changed

- Deleting from the archive is one command: `focus archive delete 4` for one
  task, `focus archive delete all` for everything, the same in the terminal
  and the browser.
- `focus review` offers the archive step even after stopping with `q`, and
  `[a]` deletes everything without a second question.
- Without a terminal, for example in the browser, `focus review` ends with the
  archive and the commands to delete from it.

### Removed

- `focus archive clear`: use `focus archive delete all`.

## [0.3.6] - 2026-12-02

### Added

- `focus search` also finds notes on topics and shows them first, with
  their name (`#work.1`) for `focus note` and `focus open`. The topic name
  counts as part of the note, so `focus search work vpn` finds the VPN note
  of #work. Topic notes work as a small cheat sheet per topic.

### Fixed

- In `focus web`, clicking a note name like `#work.2` shows the topic
  `#work` with its notes instead of an empty topic “Work.2”.

## [0.3.5] - 2026-12-01

### Added

- The product page has a terminal demo: a week with sample tasks, typed out
  command by command, in English and German. Every line is real output,
  recorded with `python3 scripts/record-demo.py`. It runs only while visible,
  can be paused and stepped through, and doesn't autoplay with reduced motion.

### Changed

- `focus waiting` shows the due date in front of the person, like
  "due tomorrow · with @tom", colored like other due dates. So do the
  waiting rows in `focus #topic` and in search results.

## [0.3.4] - 2026-12-01

### Changed

- Dates and the local time zone are handled by `jiff` instead of `chrono`,
  which is no longer maintained (RUSTSEC-2026-0543). Nothing changes in use.
- `focus topics` shows no numbers any more: important topics have no order.
  In the task file they are written as `- Topic` instead of `1. Topic`; older
  files with numbers are still read.
- `focus topics order` shows every topic with a fixed number (alphabetical),
  its open tasks and whether it's important – in the browser too.
- Topics are ordered by number only. Within the important topics, the morning
  suggestion, `focus all` and `focus plan` sort by due date and age.

### Added

- `focus topics order 4 instead 1` swaps one important topic for another.
- `focus web` sends security headers (Content-Security-Policy,
  `X-Content-Type-Options`, `Referrer-Policy`) and can't be framed.
- Every release comes with a CycloneDX SBOM.
- Checks on every pull request and weekly: Clippy without warnings, `cargo audit`
  for known vulnerabilities, Dependabot for updates.
- `openapi.yaml` describes the small HTTP interface of `focus web`.
- This changelog, architecture decision records in `docs/adr/`, a
  `CLAUDE.md`, and the kleineLoesungen coding standards for Claude Code.

## [0.3.3] - 2026-11-30

### Changed

- `focus plan` groups the candidates in each group by due date (today,
  tomorrow, the day after, the next 7 days, no date) and shows the same list in
  the terminal and in the browser.

### Fixed

- A test makes sure the version in `Cargo.toml` is newer than the last
  release tag, so a release can't fail on a version mismatch.

## [0.3.2] - 2026-11-29

### Added

- `focus agenda`: everything with a due date, by day.
- `focus plan`: what should be on today, in the order important and urgent,
  important, urgent, follow up.

### Fixed

- `focus all` shows every task instead of at most seven per quadrant, with a
  count per quadrant and a total.

## [0.3.1] - 2026-11-29

### Added

- `focus review` lists done and dropped tasks at the end and offers to delete
  them for good, one by one or all at once. `focus archive delete 4` and
  `focus archive clear` do the same directly.

## [0.3.0] - 2026-11-29

### Added

- Tab suggests due dates next to the weekday for `focus +` and
  `focus edit N`, step by step through repeats.
- `focus mobile` also takes a Nextcloud share link or a WebDAV folder and
  syncs in the background.
- The page for your phone (`Focus.html`) shows today, due soon, waiting for
  and everything open; new tasks go into a separate file.

### Changed

- "Due soon" on the phone page is grouped by topic.

## [0.2.2] - 2026-11-28

First release under the name `focus`.

### Added

- English as second language, English for new installations.
- Limits for tasks on today and important topics in `focus setup`; a question
  before something less important goes onto today.
- Setting whether the weekend counts for "due in … days".
- Notes and links for tasks and topics, `focus manual`, `#none` for tasks
  without a topic, `focus web`, search, archive with restore, repeats.
- Releases for macOS and Linux with Homebrew formula and install script.

[0.3.9]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.8...v0.3.9
[0.3.8]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.7...v0.3.8
[0.3.7]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.6...v0.3.7
[0.3.6]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.5...v0.3.6
[0.3.5]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/kleineLoesungen/cli-focus/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/kleineLoesungen/cli-focus/compare/v0.2.2...v0.3.0
[0.2.2]: https://github.com/kleineLoesungen/cli-focus/releases/tag/v0.2.2
