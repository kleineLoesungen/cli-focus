//! The version in `Cargo.toml` must be newer than every release tag – unless the
//! commit carries exactly the tag of this version. Otherwise the release stops
//! when tagging ("doesn't have anything for dist to Release"), because tag and
//! version don't match. Without git or without tags nothing is checked.
//!
//! The other places that name the version (OpenAPI, product page, changelog)
//! must name the same one.

use std::fs;
use std::path::Path;
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse(v: &str) -> Option<(u64, u64, u64)> {
    let mut p = v.trim().trim_start_matches('v').split('.');
    let n = (
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
    );
    p.next().is_none().then_some(n)
}

fn read(file: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file))
        .unwrap_or_else(|e| panic!("{file}: {e}"))
}

#[test]
fn version_is_newer_than_the_last_release() {
    let current = parse(VERSION).expect("version in Cargo.toml");
    let Some(tags) = git(&["tag", "--list", "v*"]) else {
        return;
    };
    // The commit carries exactly the tag of this version: the release itself.
    let here = git(&["tag", "--points-at", "HEAD", "--list", "v*"]).unwrap_or_default();
    if here.lines().any(|t| parse(t) == Some(current)) {
        return;
    }
    if let Some((tag, newest)) = tags
        .lines()
        .filter_map(|t| parse(t).map(|v| (t.to_string(), v)))
        .max_by_key(|(_, v)| *v)
    {
        assert!(
            current > newest,
            "Version {VERSION} in Cargo.toml is not newer than the release {tag}. \
             Raise the version in Cargo.toml before tagging."
        );
    }
}

#[test]
fn versions_are_compared_as_numbers() {
    assert!(parse("v0.10.0") > parse("v0.9.9"));
    assert_eq!(parse("0.3.3"), Some((0, 3, 3)));
    assert_eq!(parse("v1.0.0-rc1"), None);
}

#[test]
fn openapi_names_the_same_version() {
    let spec = read("openapi.yaml");
    assert!(
        spec.lines()
            .any(|l| l.trim() == format!("version: {VERSION}")),
        "openapi.yaml: set info.version to {VERSION}"
    );
}

#[test]
fn product_page_names_the_same_version() {
    assert!(
        read("docs/index.html").contains(&format!("<span id=\"version\">{VERSION}</span>")),
        "docs/index.html: set the version in the footer to {VERSION}"
    );
}

#[test]
fn changelog_has_an_entry_for_this_version() {
    assert!(
        read("CHANGELOG.md").contains(&format!("## [{VERSION}]")),
        "CHANGELOG.md: add an entry for {VERSION}"
    );
}
