# 4. Phone access through files, not a service

Status: accepted (2026-11)

## Context

People want to look at their tasks on the phone and jot down new ones on the
go, often with different Apple accounts on phone and computer. A sync
service or an app would mean accounts, hosting and a second code base.

## Decision

`focus mobile` writes a static page (`Focus.html`) and a file for new tasks
(`Focus-new.md`) into a folder the phone can see (iCloud, Dropbox, …), or
syncs them with a Nextcloud share link or WebDAV folder via `curl` in a
background process. Focus picks up new lines from that file on its next run.

## Consequences

- No server of our own, nothing to keep running, works with what people
  already use.
- The phone can only add tasks, not change them; changes happen on the
  computer.
- Credentials for WebDAV are stored in the settings file with mode 0600 and
  passed to `curl` via stdin, never on the command line.
