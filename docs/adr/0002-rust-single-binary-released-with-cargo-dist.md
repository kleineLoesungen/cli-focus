# 2. Rust, one binary, released with cargo-dist

Status: accepted (2026-11)

## Context

Focus runs on every terminal start and after every command, so it has to
start instantly. It should install with one command on macOS and Linux and
not need a runtime.

## Decision

Focus is written in Rust as one binary with very few dependencies (`jiff`,
`crossterm`, `unicode-width`; `jiff` replaced the unmaintained `chrono` in
0.3.4). Networking for the mobile file uses the system's `curl`
instead of an HTTP crate. Releases are built by cargo-dist from a version tag:
binaries for macOS and Linux, an install script, a Homebrew formula in
`kleineLoesungen/homebrew-tap`, and a CycloneDX SBOM.

## Consequences

- Fast start, small download, nothing to install besides the binary.
- `release.yml` is generated: change `dist-workspace.toml` and run
  `dist generate` instead of editing the workflow.
- The version in `Cargo.toml` must match the tag; `tests/version.rs` checks
  that it is newer than the last release.
- Windows is not supported for now.
