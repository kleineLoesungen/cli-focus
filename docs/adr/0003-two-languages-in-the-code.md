# 3. English and German side by side in the code

Status: accepted (2026-11)

## Context

Focus started in German and got English as a second language; new
installations start in English. Commands, dates, the task file and every
message exist in both languages, and the task file must be readable in
either language.

## Decision

User-facing texts are written next to each other with the macros
`tr!("Deutsch {x}", "English {x}")` and `trs!` (static strings) from
`src/i18n.rs`. Both branches must use the same arguments. Commands are parsed
in both languages and mapped to one canonical (German) name. The language
comes from `FOCUS_SPRACHE`/`FOCUS_LANG`, then the setting `sprache`, then the
language of an existing task file, then English.

## Consequences

- A change to a message is one place in the code, and a missing translation
  is visible in review.
- No translation files or extra crate.
- The canonical command names and settings keys stay German (`heute`,
  `einstellungen`) for compatibility with existing files and setups.
- Adding a third language would mean replacing the macros with a lookup.
