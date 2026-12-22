//! A literal sbt setting is version evidence; this code never invokes sbt.
use anyhow::Result;
use cap_std::fs::Dir;
#[cfg(unix)]
fn setting(s: &str) -> Option<&str> {
    let mut tokens = s.split_ascii_whitespace();
    if tokens.next() != Some("scalaVersion") || tokens.next() != Some(":=") {
        return None;
    }
    let v = tokens.next()?.strip_prefix('"')?.strip_suffix('"')?;
    if tokens.next().is_some() {
        return None;
    }
    let mut parts = v.split('.');
    if parts.next() != Some("3") {
        return None;
    }
    for part in [parts.next()?, parts.next()?] {
        if part.len() > 3
            || part.is_empty()
            || (part.len() > 1 && part.starts_with('0'))
            || !part.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
    }
    parts.next().is_none().then_some(v)
}
#[cfg(unix)]
pub(super) fn version(dir: &Dir) -> Result<Option<String>> {
    use cap_std::fs::{MetadataExt, OpenOptions, OpenOptionsExt};
    use std::io::{ErrorKind, Read};
    const MAX: u64 = 256;
    let before = match dir.symlink_metadata("build.sbt") {
        Ok(v) => v,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    if !before.is_file() || before.len() > MAX {
        return Ok(None);
    }
    // A second build definition or a build plugin can replace scalaVersion. Do not
    // make claims on complex projects or filesystem entries outside this root.
    for (i, e) in dir.entries()?.enumerate() {
        if i >= 4096 {
            return Ok(None);
        }
        let name = e?.file_name();
        let Some(n) = name.to_str() else {
            return Ok(None);
        };
        if n != "build.sbt"
            && (n.ends_with(".sbt")
                || matches!(
                    n,
                    "project"
                        | "build.sc"
                        | "build.mill"
                        | "build.gradle"
                        | "build.gradle.kts"
                        | "pom.xml"
                        | "project.scala"
                        | ".bsp"
                ))
        {
            return Ok(None);
        }
    }
    let mut opts = OpenOptions::new();
    opts.read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    let f = dir.open_with("build.sbt", &opts)?;
    let m = f.metadata()?;
    if !m.is_file() || m.dev() != before.dev() || m.ino() != before.ino() || m.len() != before.len()
    {
        return Ok(None);
    }
    let mut buf = vec![];
    f.take(MAX + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 != m.len() {
        return Ok(None);
    }
    Ok(std::str::from_utf8(&buf)
        .ok()
        .and_then(setting)
        .map(str::to_owned))
}
#[cfg(not(unix))]
pub(super) fn version(_: &Dir) -> Result<Option<String>> {
    Ok(None)
}
