//! Strict local source-only acquisition for explicit derived repair. Unlike
//! normal full sync, this narrower scope does not open arbitrary auxiliary or
//! policy inputs. Reuse the already full-publication-certified ordinary resolver.
use super::{
    cache_key, changes, corpus, publication_scan, resolution, selective, IndexReport, Store,
    DERIVATION,
};
use anyhow::{ensure, Context, Result};
use cg_core::{DerivedRepairInput, DerivedRepairPublication, GraphFile, Snapshot};
use rustix::fs::{openat, Mode, OFlags};
use std::{
    collections::BTreeMap,
    fs::{File, Metadata},
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const MAX_ENTRIES: usize = 65_536;
const MAX_DIRS: usize = 4096;
const MAX_FILES: usize = 4096;
const MAX_NAMES: usize = 4 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Stamp {
    dev: u64,
    ino: u64,
    change: (i64, i64),
    write: (i64, i64),
    length: u64,
    links: u64,
    directory: bool,
}
impl Stamp {
    fn metadata(m: &Metadata, directory: bool) -> Result<Self> {
        ensure!(
            if directory {
                m.is_dir()
            } else {
                m.is_file() && m.nlink() == 1 && m.len() <= corpus::SOURCE_LIMIT
            },
            "unsafe repair source or directory"
        );
        Ok(Self {
            dev: m.dev(),
            ino: m.ino(),
            change: (m.ctime(), m.ctime_nsec()),
            write: (m.mtime(), m.mtime_nsec()),
            length: m.len(),
            links: m.nlink(),
            directory,
        })
    }
    fn held(f: &File, directory: bool) -> Result<Self> {
        Self::metadata(&f.metadata()?, directory)
    }
}
fn root_stamp(root: &File, name: &Path) -> Result<Stamp> {
    let held = Stamp::held(root, true)?;
    let visible = Stamp::metadata(&std::fs::symlink_metadata(name)?, true)?;
    ensure!(
        held == visible && name.canonicalize()? == name,
        "repair checkout identity changed"
    );
    Ok(held)
}
fn child(parent: &File, name: &str, directory: bool) -> Result<File> {
    let mut flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    if directory {
        flags |= OFlags::DIRECTORY;
    }
    Ok(openat(parent, name, flags, Mode::empty())?.into())
}
fn checked_child(parent: &File, name: &str, expected: &Stamp) -> Result<File> {
    let held = child(parent, name, expected.directory)?;
    ensure!(
        Stamp::held(&held, expected.directory)? == *expected,
        "repair source or ancestor identity changed"
    );
    Ok(held)
}
#[derive(Default, Debug, PartialEq, Eq)]
struct Census {
    dirs: BTreeMap<String, Stamp>,
    files: BTreeMap<String, (String, Stamp)>,
    visited: usize,
    name_bytes: usize,
    source_bytes: u64,
}
impl Census {
    fn walk(&mut self, dir: &File, path: &str, depth: usize) -> Result<()> {
        ensure!(
            depth <= MAX_DEPTH && self.dirs.len() < MAX_DIRS,
            "repair directory budget exceeded"
        );
        let before = Stamp::held(dir, true)?;
        ensure!(
            !self
                .dirs
                .values()
                .any(|d| d.dev == before.dev && d.ino == before.ino),
            "aliased repair directory"
        );
        self.dirs.insert(path.to_owned(), before.clone());
        let cap = cap_std::fs::Dir::from_std_file(dir.try_clone()?);
        // Do not collect an unbounded directory listing. The same strict
        // unconditional hard-directory policy is shared with normal scanning.
        for entry in cap.read_dir(".")? {
            let entry = entry?;
            self.visited += 1;
            let name = entry.file_name();
            let name = name.to_str().context("unsupported repair path")?;
            let rel = if path.is_empty() {
                name.to_owned()
            } else {
                format!("{path}/{name}")
            };
            self.name_bytes += rel.len();
            ensure!(
                self.visited <= MAX_ENTRIES && self.name_bytes <= MAX_NAMES && rel.len() <= 4096,
                "repair directory entry budget exceeded"
            );
            let ty = entry.file_type()?;
            ensure!(
                !ty.is_symlink() && (ty.is_dir() || ty.is_file()),
                "unsafe repair checkout entry"
            );
            if ty.is_dir() {
                // Nested Git metadata is outside this absent-policy profile.
                ensure!(
                    name != ".git" || path.is_empty(),
                    "nested repository requires ordinary full sync"
                );
                if corpus::hard_repair_dir(Path::new(&rel)) {
                    continue;
                }
                ensure!(
                    !name.starts_with('.')
                        && name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')),
                    "unsupported repair directory name"
                );
                let fd = child(dir, name, true)?;
                let stamp = Stamp::held(&fd, true)?;
                self.walk(&fd, &rel, depth + 1)?;
                ensure!(
                    Stamp::held(&fd, true)? == stamp
                        && Stamp::held(&child(dir, name, true)?, true)? == stamp,
                    "repair directory changed during census"
                );
            } else {
                // All other leaves, including config, .h sniff, .git files,
                // package/aux manifests and unknown files, are refused before
                // reading their bodies. This first tranche is source-only.
                selective::repair_path(&rel)?;
                let language = corpus::analysis::source_language(&rel, "", &BTreeMap::new())
                    .filter(|s| matches!(*s, "typescript" | "javascript"))
                    .context("unsupported repair source language")?
                    .to_owned();
                let fd = child(dir, name, false)?;
                let stamp = Stamp::held(&fd, false)?;
                ensure!(
                    Stamp::held(&child(dir, name, false)?, false)? == stamp,
                    "repair source changed during census"
                );
                ensure!(self.files.len() < MAX_FILES, "repair file budget exceeded");
                self.source_bytes = self
                    .source_bytes
                    .checked_add(stamp.length)
                    .context("repair source byte overflow")?;
                ensure!(
                    self.source_bytes <= MAX_SOURCE_BYTES,
                    "repair source byte budget exceeded"
                );
                ensure!(
                    self.files.insert(rel, (language, stamp)).is_none(),
                    "duplicate repair source name"
                );
            }
        }
        ensure!(
            Stamp::held(dir, true)? == before,
            "repair directory changed during census"
        );
        Ok(())
    }
    fn capture(root: &File, name: &Path) -> Result<Self> {
        let start = root_stamp(root, name)?;
        let mut result = Self::default();
        result.walk(root, "", 0)?;
        ensure!(
            root_stamp(root, name)? == start && result.dirs.get("") == Some(&start),
            "repair root changed during census"
        );
        Ok(result)
    }
}

struct Checkout {
    root: File,
    name: PathBuf,
    initial: Census,
}
impl Checkout {
    fn open(root: File, name: &Path, subject: &DerivedRepairInput) -> Result<Self> {
        let initial = Census::capture(&root, name)?;
        ensure!(
            initial.files.len() == subject.files.len()
                && initial
                    .files
                    .iter()
                    .all(|(p, (l, _))| subject.files.get(p).is_some_and(|(lang, _)| lang == l)),
            "repair source manifest differs from checkout"
        );
        Ok(Self {
            root,
            name: name.to_owned(),
            initial,
        })
    }
    // Each walk starts at the retained root and checks the captured identity
    // of every traversed named ancestor. Only one descent's FDs are held.
    fn leaf(&self, path: &str) -> Result<File> {
        ensure!(
            self.initial.dirs.get("") == Some(&root_stamp(&self.root, &self.name)?),
            "repair root changed"
        );
        let (_, expected) = self
            .initial
            .files
            .get(path)
            .context("not an admitted repair source")?;
        let mut current = self.root.try_clone()?;
        let mut pieces = path.split('/').peekable();
        let mut rel = String::new();
        while let Some(piece) = pieces.next() {
            if pieces.peek().is_none() {
                return checked_child(&current, piece, expected);
            }
            if !rel.is_empty() {
                rel.push('/');
            }
            rel.push_str(piece);
            let stamp = self
                .initial
                .dirs
                .get(&rel)
                .context("repair ancestor not admitted")?;
            current = checked_child(&current, piece, stamp)?;
        }
        anyhow::bail!("empty repair source path")
    }
    fn read(&self, path: &str, hash: &str) -> Result<String> {
        let file = self.leaf(path)?;
        let (_, stamp) = &self.initial.files[path];
        let mut bytes = Vec::new();
        (&file).take(stamp.length + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 == stamp.length
                && Stamp::held(&file, false)? == *stamp
                && Stamp::held(&self.leaf(path)?, false)? == *stamp,
            "repair source changed while reading"
        );
        let text = changes::accepted_text(bytes).context("unsupported repair source bytes")?;
        ensure!(
            changes::digest(&text) == hash,
            "repair source content changed"
        );
        Ok(text)
    }
    fn verify(&self, subject: &DerivedRepairInput) -> Result<()> {
        // Actual second bounded metadata census and same source-hash reads.
        // Each read compares held and named original leaf/ancestor stamps.
        ensure!(
            Census::capture(&self.root, &self.name)? == self.initial,
            "repair source/ancestor census changed"
        );
        for (path, (_, hash)) in &subject.files {
            self.read(path, hash)?;
        }
        ensure!(
            Census::capture(&self.root, &self.name)? == self.initial,
            "repair checkout changed after sample"
        );
        Ok(())
    }
}

/// The preliminary no-create read-only admission uses the same held binding as
/// the eventual writer. The core validates canonical schema before semantics.
pub fn authorize_derived_repair(
    store: &Store,
    root: &Path,
    held: &File,
    repo: &str,
    revision: &str,
) -> Result<()> {
    root_stamp(held, root)?;
    store.check_derived_repair(
        repo,
        revision,
        &selective::checkout_identity(root, held)?,
        DERIVATION,
    )
}

/// Re-extract ALL admitted inputs; only the narrow ordinary derivation which
/// was certified equivalent to full publication can be used. No old graph or
/// cached/raw fact is consumed; the core compares fresh complete proof.
pub fn reconstruct_derived(
    store: &mut Store,
    root: &Path,
    held: File,
    repo: &str,
    revision: &str,
    verify_owner: impl Fn() -> Result<()>,
) -> Result<IndexReport> {
    ensure!(
        resolution::values_enabled(),
        "nondefault value-reference policy"
    );
    let binding = selective::checkout_identity(root, &held)?;
    store.repair_derived(repo, revision, &binding, DERIVATION, |subject| {
        verify_owner()?;
        let checkout = Checkout::open(held, root, subject)?;
        let mut raw = Vec::<(String, GraphFile)>::new();
        let mut units = BTreeMap::new();
        for (path, (lang, hash)) in &subject.files {
            let source = checkout.read(path, hash)?;
            let mut graph = cg_extract::extract(path, &source, lang)?;
            graph.content_hash = hash.clone();
            graph.source = None;
            let unit = selective::ordinary_unit(&graph, &source)?;
            units.insert(path.clone(), unit);
            raw.push((cache_key(path, lang, hash), graph));
        }
        let mut report = IndexReport {
            repo: repo.into(),
            extracted: raw.len(),
            ..Default::default()
        };
        let (files, health) = selective::derive(
            raw.iter().map(|(_, f)| f.clone()).collect(),
            &units,
            &mut report,
        )?
        .context("fresh ordinary source requires full sync")?;
        report.files = files.len();
        report.revision = selective::revision(&files);
        report.source_changes = changes::SourceChanges {
            base_revision: Some(subject.revision.clone()),
            files_checked: files.len(),
            ..Default::default()
        };
        report.publication_scan = Some(publication_scan::measure(&report, &files)?);
        let scan = report
            .publication_scan
            .clone()
            .context("missing actual scan receipt")?;
        let publication = DerivedRepairPublication {
            snapshot: Snapshot {
                repo: repo.into(),
                revision: report.revision.clone(),
                files,
            },
            raw,
            evidence: selective::evidence(health, Some(units), Vec::new())?,
            scan,
        };
        let subject = subject.clone();
        report.published = true; // Returned only after the actual SQLite commit.
        Ok((
            publication,
            move || {
                verify_owner()?;
                checkout.verify(&subject)?;
                verify_owner()
            },
            report,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};
    fn sampled(root: &Path) -> (Checkout, DerivedRepairInput) {
        let source = "export const value = 1;\n";
        let path = root.join("src");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("entry.ts"), source).unwrap();
        let subject = DerivedRepairInput {
            revision: "fixture".into(),
            files: BTreeMap::from([(
                "src/entry.ts".into(),
                ("typescript".into(), changes::digest(source)),
            )]),
        };
        let capture = Checkout::open(File::open(root).unwrap(), root, &subject).unwrap();
        (capture, subject)
    }
    #[test]
    fn sampled_same_size_write_and_renamed_leaf_are_refused_at_final_fence() {
        for replace in [false, true] {
            let t = tempfile::tempdir().unwrap();
            let root = t.path().canonicalize().unwrap();
            let (capture, subject) = sampled(&root);
            let hash = &subject.files["src/entry.ts"].1;
            assert_eq!(
                capture.read("src/entry.ts", hash).unwrap(),
                "export const value = 1;\n"
            );
            capture.verify(&subject).unwrap();
            let leaf = root.join("src/entry.ts");
            if replace {
                // Same bytes but a different named inode after the sample.
                let other = root.join("src/replacement.ts");
                fs::write(&other, "export const value = 1;\n").unwrap();
                fs::rename(other, &leaf).unwrap();
            } else {
                fs::write(&leaf, "export const value = 2;\n").unwrap();
            }
            assert!(capture.verify(&subject).is_err());
        }
    }
    #[test]
    fn repair_census_does_not_read_unsupported_or_linked_sources_or_follow_nested_roots() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("checkout");
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let (capture, subject) = sampled(&root);
        capture.verify(&subject).unwrap();
        let outside = t.path().join("outside");
        fs::write(&outside, "outside must not enter the graph").unwrap();
        let leaf = root.join("src/entry.ts");
        let alias = t.path().join("alias");
        fs::hard_link(&leaf, &alias).unwrap();
        assert!(Checkout::open(File::open(&root).unwrap(), &root, &subject).is_err());
        fs::remove_file(alias).unwrap();
        symlink(&outside, root.join("unexpected.h")).unwrap();
        assert!(Checkout::open(File::open(&root).unwrap(), &root, &subject).is_err());
        fs::remove_file(root.join("unexpected.h")).unwrap();
        fs::write(root.join("package.json"), "invalid private manifest marker").unwrap();
        assert!(Checkout::open(File::open(&root).unwrap(), &root, &subject).is_err());
        fs::remove_file(root.join("package.json")).unwrap();
        fs::create_dir(root.join("src/.git")).unwrap();
        assert!(Checkout::open(File::open(&root).unwrap(), &root, &subject).is_err());
        fs::remove_dir(root.join("src/.git")).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        symlink(&outside, root.join("node_modules/unread.h")).unwrap();
        Checkout::open(File::open(&root).unwrap(), &root, &subject)
            .unwrap()
            .verify(&subject)
            .unwrap();
    }
    #[test]
    fn replaced_ancestor_and_new_admitted_path_do_not_match_prior_subject() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        let (capture, subject) = sampled(&root);
        fs::write(root.join("extra.ts"), "export const extra = 1;").unwrap();
        assert!(capture.verify(&subject).is_err());
        fs::remove_file(root.join("extra.ts")).unwrap();
        let capture = Checkout::open(File::open(&root).unwrap(), &root, &subject).unwrap();
        fs::rename(root.join("src"), root.join("old-src")).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/entry.ts"), "export const value = 1;\n").unwrap();
        assert!(capture.verify(&subject).is_err());
    }
    #[test]
    fn sampled_file_change_at_actual_repair_transaction_rolls_back_old_and_fresh_graph() {
        use std::cell::Cell;
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("checkout");
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let api = root.join("api.ts");
        fs::write(&api, "export function target(): number { return 7; }\n").unwrap();
        fs::write(
            root.join("entry.ts"),
            "import { target } from './api';\nexport function run(): number { return target(); }\n",
        )
        .unwrap();
        let db = t.path().join("graph.sqlite");
        let mut store = Store::open(&db).unwrap();
        let first = crate::index_held(
            &mut store,
            &root,
            File::open(&root).unwrap(),
            "target",
            &crate::IndexOptions::default(),
        )
        .unwrap();
        let old = Store::open_read_only(&db).unwrap();
        let view = old.read_view().unwrap();
        let graph = |v: &cg_core::ReadView<'_>| {
            serde_json::to_value(v.local_graph("target").unwrap().edges()).unwrap()
        };
        let before = graph(&view);
        assert!(before
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["kind"] == "calls"));
        for replace in [false, true] {
            let calls = Cell::new(0);
            let err = reconstruct_derived(
                &mut store,
                &root,
                File::open(&root).unwrap(),
                "target",
                &first.revision,
                || {
                    let n = calls.get() + 1;
                    calls.set(n);
                    if n == 2 {
                        if replace {
                            let next = root.join("next.ts");
                            fs::write(&next, "export function target(): number { return 7; }\n")?;
                            fs::rename(next, &api)?;
                        } else {
                            fs::write(&api, "export function target(): number { return 8; }\n")?;
                        }
                    }
                    Ok(())
                },
            )
            .unwrap_err();
            assert_eq!(
                calls.get(),
                2,
                "must have reached actual post-write precommit fence: {err:#}"
            );
            assert!(err.to_string().contains("changed"), "{err:#}");
            assert_eq!(graph(&view), before);
            let fresh = Store::open_read_only(&db).unwrap();
            assert_eq!(graph(&fresh.read_view().unwrap()), before);
            assert_eq!(
                fresh.revision("target").unwrap().as_deref(),
                Some(first.revision.as_str())
            );
            fs::write(&api, "export function target(): number { return 7; }\n").unwrap();
        }
        let repaired = reconstruct_derived(
            &mut store,
            &root,
            File::open(&root).unwrap(),
            "target",
            &first.revision,
            || Ok(()),
        )
        .unwrap();
        assert!(repaired.published && repaired.extracted == 2 && repaired.reused == 0);
        assert_eq!(graph(&store.read_view().unwrap()), before);
        assert_eq!(graph(&view), before);
    }
}
