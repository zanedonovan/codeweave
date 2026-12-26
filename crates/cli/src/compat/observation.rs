//! Local library API, never exposed by the team service. The caller must pass the
//! checkout explicitly; archived content alone is not a license to read a disk path.
use super::checkout::Checkout;
use anyhow::Result;
use cg_core::{IndexedSource, ReadView};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckoutEvidence {
    NotInspected,
    Absent,
    Matched,
    Drifted,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceOrigin {
    NotIndexed,
    Withheld,
    Unavailable,
    Retained,
    VerifiedCheckout,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceObservation {
    pub revision: String,
    pub checkout: CheckoutEvidence,
    pub origin: SourceOrigin,
    pub text: Option<String>,
}

/// Observe exactly one known file in a pinned repository view. Without an explicit
/// checkout this is a retention-only read. An unsafe or unbound checkout is an error,
/// not permission to serve retained copies captured through another name.
pub fn observe_source(
    view: &ReadView<'_>,
    repo: &str,
    path: &str,
    root: Option<&Path>,
) -> Result<SourceObservation> {
    let dir = root.map(Checkout::open).transpose()?;
    observe_held(view, repo, path, dir.as_ref())
}

pub(super) fn observe_held(
    view: &ReadView<'_>,
    repo: &str,
    path: &str,
    dir: Option<&Checkout>,
) -> Result<SourceObservation> {
    if let Some(dir) = dir {
        view.checkout_repo(Some(repo), &dir.binding()?)?;
    }
    let revision = view.snapshot_revision(repo)?;
    let mut result = SourceObservation {
        revision,
        checkout: CheckoutEvidence::NotInspected,
        origin: SourceOrigin::Unavailable,
        text: None,
    };
    match view.indexed_source(repo, path)? {
        IndexedSource::NotIndexed => result.origin = SourceOrigin::NotIndexed,
        IndexedSource::Withheld => result.origin = SourceOrigin::Withheld,
        IndexedSource::Available { sha256, retained } => {
            if let Some(dir) = dir {
                #[cfg(unix)]
                match sample(dir, path, |file| Checkout::matched_bytes(file, &sha256))? {
                    Some(Some(text)) => {
                        result.checkout = CheckoutEvidence::Matched;
                        result.origin = SourceOrigin::VerifiedCheckout;
                        result.text = Some(text);
                        return Ok(result);
                    }
                    Some(None) => result.checkout = CheckoutEvidence::Drifted,
                    None => result.checkout = CheckoutEvidence::Absent,
                }
                #[cfg(not(unix))]
                {
                    let _ = (dir, sha256);
                    anyhow::bail!("verified checkout reads unavailable")
                }
            }
            if retained.is_some() {
                result.origin = SourceOrigin::Retained;
            }
            result.text = retained;
        }
    }
    Ok(result)
}

/// Explicit context's smaller budget; never serves retained text or opens an
/// unselected file. The pinned core read supplies the exact expected digest.
#[cfg(unix)]
pub(super) fn sample_context(
    checkout: &Checkout,
    path: &str,
    expected: &str,
) -> Result<cg_core::task_context::CheckoutSample> {
    use cg_core::task_context::{CheckoutSample, FILE_BOUND};
    let sampled = sample_with(checkout, path, Checkout::open_context_candidate, |file| {
        if file.metadata()?.len() > FILE_BOUND as u64 {
            return Ok(CheckoutSample::TooLarge);
        }
        Ok(match Checkout::matched_bytes_bounded(file, expected, FILE_BOUND as u64)? {
            Some(text) => CheckoutSample::Matched(text),
            None => CheckoutSample::Drifted,
        })
    })?;
    Ok(sampled.unwrap_or(CheckoutSample::Absent))
}

/// Sample one file, not the entire checkout. A later edit can invalidate a result
/// immediately; never advertise this observation as a lasting freshness certificate.
#[cfg(unix)]
fn sample<T>(
    checkout: &Checkout,
    path: &str,
    read: impl FnOnce(&std::fs::File) -> Result<T>,
) -> Result<Option<T>> {
    sample_with(checkout, path, Checkout::open_existing, read)
}
#[cfg(unix)]
fn sample_with<T>(
    checkout: &Checkout,
    path: &str,
    open: fn(&Checkout, &str) -> Result<std::fs::File>,
    read: impl FnOnce(&std::fs::File) -> Result<T>,
) -> Result<Option<T>> {
    use anyhow::ensure;
    use std::os::unix::fs::MetadataExt;
    let root = checkout.duplicate()?.metadata()?;
    let check_root = || -> Result<()> {
        let now = checkout.root.symlink_metadata()?;
        ensure!(
            now.is_dir() && now.dev() == root.dev() && now.ino() == root.ino(),
            "checkout identity changed during observation"
        );
        Ok(())
    };
    check_root()?;
    let f = match open(checkout, path) {
        Ok(f) => f,
        Err(e) if e.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) => {
            check_root()?;
            return Ok(None);
        }
        Err(e) => return Err(e),
    };
    let stamp = |m: std::fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.nlink(),
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        )
    };
    let before = f.metadata()?;
    ensure!(
        before.nlink() == 1,
        "multiply linked checkout source refused"
    );
    let expected = stamp(before);
    let value = read(&f)?;
    ensure!(
        stamp(f.metadata()?) == expected
            && stamp(open(checkout, path)?.metadata()?) == expected,
        "checkout source changed during observation"
    );
    check_root()?;
    Ok(Some(value))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn context_oversize_is_metadata_only_without_widening_general_observation() -> Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path().join("repo");
        std::fs::create_dir(&root)?;
        let name = root.join("large.ts");
        let file = std::fs::File::create(&name)?;
        file.set_len(4 * 1024 * 1024 + 1)?;
        drop(file);
        let selected = Checkout::open(&root)?;
        assert!(matches!(
            sample_context(&selected, "large.ts", &"0".repeat(64))?,
            cg_core::task_context::CheckoutSample::TooLarge
        ));
        assert!(sample::<()>(&selected, "large.ts", |_| panic!("unexpected body read")).is_err());
        Ok(())
    }
    #[test]
    fn held_source_changes_never_certify_the_new_visible_name() -> Result<()> {
        use std::{fs, io::Read};
        let d = tempfile::tempdir()?;
        let root = d.path().join("repo");
        fs::create_dir(&root)?;
        let name = root.join("a.ts");
        fs::write(&name, "AAAA")?;
        let selected = Checkout::open(&root)?;
        let read = |mut f: &fs::File| -> Result<String> {
            let mut text = String::new();
            f.read_to_string(&mut text)?;
            Ok(text)
        };
        assert_eq!(sample(&selected, "a.ts", read)?.as_deref(), Some("AAAA"));
        let err = sample(&selected, "a.ts", |f| {
            let v = read(f)?;
            fs::write(root.join("new"), "BBBB")?;
            fs::rename(root.join("new"), &name)?;
            Ok(v)
        })
        .unwrap_err();
        assert!(err.to_string().contains("changed during"));
        let err = sample(&selected, "a.ts", |f| {
            let v = read(f)?;
            fs::write(&name, "CCC")?;
            Ok(v)
        })
        .unwrap_err();
        assert!(err.to_string().contains("changed during"));
        let err = sample(&selected, "a.ts", |f| {
            let v = read(f)?;
            fs::rename(&root, d.path().join("old"))?;
            fs::create_dir(&root)?;
            fs::write(&name, "DDD")?;
            Ok(v)
        })
        .unwrap_err();
        assert!(err.to_string().contains("checkout identity changed"));
        Ok(())
    }
}
