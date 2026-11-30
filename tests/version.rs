//! Die Version in `Cargo.toml` muss neuer sein als jedes Release-Tag – außer der
//! Commit trägt genau das Tag dieser Version. Sonst bricht das Release beim Taggen ab
//! („doesn't have anything for dist to Release“), weil Tag und Version nicht
//! zusammenpassen. Ohne Git oder ohne Tags wird nichts geprüft.

use std::process::Command;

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

#[test]
fn version_ist_neuer_als_das_letzte_release() {
    let version = env!("CARGO_PKG_VERSION");
    let current = parse(version).expect("Version in Cargo.toml");
    let Some(tags) = git(&["tag", "--list", "v*"]) else {
        return;
    };
    // Der Commit trägt genau das Tag dieser Version: das Release selbst.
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
            "Version {version} in Cargo.toml ist nicht neuer als das Release {tag}. \
             Vor dem Release die Version in Cargo.toml hochzählen und erst dann taggen."
        );
    }
}

#[test]
fn versionen_werden_als_zahlen_verglichen() {
    assert!(parse("v0.10.0") > parse("v0.9.9"));
    assert_eq!(parse("0.3.3"), Some((0, 3, 3)));
    assert_eq!(parse("v1.0.0-rc1"), None);
}
