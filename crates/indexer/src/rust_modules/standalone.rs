//! Conditional source navigation rooted at the checkout's literal src/lib.rs.
//! Not a guessed Cargo package, dependency, installed crate, or active target.
use super::*;
use cap_std::fs::Dir;
#[derive(Default)]
pub(super) struct Tree {
    pub root: Option<String>,
    pub children: BTreeSet<String>,
}
enum Leaf {
    Absent,
    File,
    Other,
}
fn leaf(dir: &Dir, path: &str) -> Leaf {
    match dir.symlink_metadata(path) {
        Ok(m) if m.is_file() => Leaf::File,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Leaf::Absent,
        _ => Leaf::Other,
    }
}
impl Tree {
    pub fn read(
        dir: &Dir,
        units: &BTreeMap<String, Unit>,
        projects: &Projects,
    ) -> anyhow::Result<Self> {
        let mut result = Self::default();
        let root = "src/lib.rs";
        if !units.contains_key(root)
            || !projects.hashes.is_empty()
            || !matches!(leaf(dir, root), Leaf::File)
            || !matches!(leaf(dir, "src/main.rs"), Leaf::Absent)
        {
            return Ok(result);
        }
        result.root = Some(root.into());
        let mut todo = vec![(root.to_owned(), "src".to_owned(), 0usize)];
        let mut budget = 16384;
        while let Some((path, base, depth)) = todo.pop() {
            let u = &units[&path];
            if u.opaque || u.standalone_opaque || depth >= 64 {
                continue;
            }
            for (name, items) in &u.entries {
                if !matches!(
                    items.as_slice(),
                    [Entry {
                        item: Item::Module,
                        ..
                    }]
                ) {
                    continue;
                }
                if budget == 0 {
                    return Ok(Self::default());
                }
                budget -= 1;
                let b = format!("{base}/{name}");
                // An ignored or opaque competitor blocks both module alternatives;
                // never pick the other merely because it was in the indexed subset.
                let f = format!("{b}.rs");
                let nested = format!("{b}/mod.rs");
                let nested_state = match dir.symlink_metadata(&b) {
                    Ok(m) if m.is_dir() => leaf(dir, &nested),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Leaf::Absent,
                    _ => Leaf::Other,
                };
                let p = match (leaf(dir, &f), nested_state) {
                    (Leaf::File, Leaf::Absent) => f,
                    (Leaf::Absent, Leaf::File) => nested,
                    _ => continue,
                };
                if units.contains_key(&p) && result.children.insert(p.clone()) {
                    todo.push((p, b, depth + 1))
                }
            }
        }
        Ok(result)
    }
    pub fn signature(&self) -> Option<String> {
        self.root.as_ref()?;
        Some(serde_json::to_string(&self.children).expect("strings serialize"))
    }
}
