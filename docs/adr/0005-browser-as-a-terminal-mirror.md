# 5. `focus web` mirrors the terminal

Status: accepted (2026-11)

## Context

Some people work in the browser all day. A real web interface would grow its
own buttons, state and logic and would have to be kept in step with every
new feature.

## Decision

`focus web` serves one page on `127.0.0.1` that sends what you type to Focus
and shows the terminal output as HTML. Each command runs as its own `focus`
process. The page adds only what a terminal also has: clickable numbers and
links, Tab completion, history. Interactive steps that need a key per task
are shown as lists instead. The HTTP interface is described in
`openapi.yaml`.

## Consequences

- New features work in the browser without extra code.
- No buttons or forms beyond the command line; this is deliberate.
- The server must protect itself against other websites: Host and Origin
  checks, a custom header for POST, and a Content-Security-Policy.
