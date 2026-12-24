//! Exact versioned prefix; never interpret existing user shell or remove a loose marker.
use super::{files::Observed, Binding};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};

const SHEBANG: &str = "#!/bin/sh\n";
const BEGIN: &str = "# >>> codeweave git sync v1 >>>\n";
const OWNER: &str = "# codeweave-git-owner ";
const END: &str = "# <<< codeweave git sync v1 <<<\n";
const MARKER: &str = "codeweave git sync";
const MAX_TOKEN: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Managed {
    pub(super) binding: Binding,
    pub(super) created: bool,
}
fn encode<T: Serialize>(x: &T) -> Result<String> {
    let v = URL_SAFE_NO_PAD.encode(serde_json::to_vec(x)?);
    ensure!(v.len() <= MAX_TOKEN, "hook binding exceeds budget");
    Ok(v)
}
fn decode<T: for<'a> Deserialize<'a> + Serialize>(v: &str) -> Result<T> {
    ensure!(
        v.len() <= MAX_TOKEN && !v.is_empty(),
        "invalid hook binding size"
    );
    let bytes = URL_SAFE_NO_PAD
        .decode(v)
        .context("invalid hook binding encoding")?;
    let x = serde_json::from_slice::<T>(&bytes).context("invalid hook binding record")?;
    ensure!(encode(&x)? == v, "noncanonical hook binding");
    Ok(x)
}
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}
fn prefix(m: &Managed) -> Result<String> {
    m.binding.validate()?;
    let b = &m.binding;
    let token = encode(b)?;
    let owner = encode(m)?;
    let exe = quote(&b.exe);
    // Fixed absolute env utility and executable; no ambient GIT_*, SPANNERCG_*,
    // shell startup options, argument expansion, secret or PATH lookup of Codeweave.
    let command = [
        "/usr/bin/env".to_owned(),
        "-i".to_owned(),
        quote(&format!("HOME={}", b.home)),
        quote("PATH=/usr/bin:/bin"),
        "LC_ALL=C".to_owned(),
        exe.clone(),
        "--db".to_owned(),
        quote(&b.db),
        "--repo".to_owned(),
        quote(&b.repo),
        "git-hook-refresh".to_owned(),
        "--binding".to_owned(),
        quote(&token),
    ]
    .join(" ");
    Ok(format!(
        "{BEGIN}{OWNER}{owner}\n( if [ -x {exe} ]; then\n  ( {command} ) >/dev/null 2>&1 || printf '%s\\n' 'Codeweave refresh failed; run sync explicitly.' >&2\nelse\n  printf '%s\\n' 'Codeweave refresh failed; run sync explicitly.' >&2\nfi ) || :\n{END}"
    ))
}
pub(super) fn decode_binding(v: &str) -> Result<Binding> {
    let b: Binding = decode(v)?;
    b.validate()?;
    Ok(b)
}
fn reserved(text: &str) -> bool {
    text.contains(MARKER) || text.contains(OWNER) || text.contains("spannercg sync hook")
}
/// Returns the exact user suffix borrowed from the original hook, never a trimmed
/// or partially stripped body. Existing unknown markers are not our authority.
pub(super) fn inspect(old: &Observed) -> Result<Option<(Managed, &str)>> {
    if !reserved(&old.bytes) {
        return Ok(None);
    }
    let body = old
        .bytes
        .strip_prefix(SHEBANG)
        .and_then(|b| b.strip_prefix(BEGIN))
        .and_then(|b| b.strip_prefix(OWNER))
        .context("unrecognized or misplaced managed Git hook marker")?;
    let (token, _) = body
        .split_once('\n')
        .context("truncated managed Git hook marker")?;
    let entry = decode::<Managed>(token)?;
    let exact = prefix(&entry)?;
    let suffix = old
        .bytes
        .strip_prefix(SHEBANG)
        .and_then(|b| b.strip_prefix(&exact))
        .context("modified managed Git hook block; unmodified")?;
    ensure!(
        old.executable() && !reserved(suffix),
        "disabled or duplicate managed hook; unmodified"
    );
    Ok(Some((entry, suffix)))
}
pub(super) fn install(old: Option<&Observed>, binding: &Binding) -> Result<Option<String>> {
    let (suffix, created) = match old {
        None => ("", true),
        Some(old) => {
            if let Some((m, _)) = inspect(old)? {
                ensure!(
                    m.binding == *binding,
                    "managed hook differs; remove the exact old entry before installing"
                );
                return Ok(None);
            }
            ensure!(
                old.executable() && !old.bytes.contains('\0'),
                "existing hook is not a supported executable shell script"
            );
            (
                old.bytes
                    .strip_prefix(SHEBANG)
                    .context("only an existing #!/bin/sh hook can be shared")?,
                false,
            )
        }
    };
    let m = Managed {
        binding: binding.clone(),
        created,
    };
    Ok(Some(format!("{SHEBANG}{}{suffix}", prefix(&m)?)))
}
/// Outer None = no edit. Inner None = remove created hook, otherwise restore bytes.
pub(super) fn removal(
    old: Option<&Observed>,
    check: impl FnOnce(&Binding) -> Result<()>,
) -> Result<Option<Option<String>>> {
    let Some(old) = old else { return Ok(None) };
    let Some((m, suffix)) = inspect(old)? else {
        return Ok(None);
    };
    check(&m.binding)?;
    if m.created && suffix.is_empty() {
        Ok(Some(None))
    } else {
        Ok(Some(Some(format!("{SHEBANG}{suffix}"))))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_shell_literal_quoting() {
        let v = "/tmp/a'b;$(printf BAD) & data";
        let result = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("printf '%s' {}", quote(v))])
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(String::from_utf8(result.stdout).unwrap(), v);
    }
}
