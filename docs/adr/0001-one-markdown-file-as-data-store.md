# 1. One Markdown file as the data store

Status: accepted (2026-11)

## Context

Focus keeps a short list of tasks for one person. People want to read and
fix their tasks without Focus, back them up the way they back up everything
else, and not depend on an account or a server.

## Decision

All data lives in one Markdown file (`Documents/Focus.md` by default). Focus
reads it on every call and writes it back when something changes. Lines are
plain Markdown (`- [ ] text #topic @person [No. 4 · due … · since …]`), the
metadata in brackets is optional and filled in by Focus. Hand-written lines
and indented notes are accepted. Settings that Focus needs before it can find
the file live in `~/.config/focus/einstellungen`.

## Consequences

- No database, no migrations, no sync service; the file works with any editor
  and any sync folder.
- Every call parses the whole file. Fine for hundreds of tasks, not meant for
  thousands. Done and dropped tasks are removed after 14 days to keep it small.
- The parser must be forgiving and keep what it doesn't understand.
- Two processes writing at the same time could overwrite each other;
  `focus web` therefore runs one command at a time.
