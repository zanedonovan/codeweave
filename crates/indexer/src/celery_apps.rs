//! Resolve only one explicit Python import to a source-created Celery application.
//! No module is imported/executed and unknown app factories are not guessed.
use cg_core::GraphFile;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Apps {
    pub constructed: BTreeMap<String, BTreeSet<String>>,
    pub candidates: BTreeMap<String, Vec<(String, String, String)>>, // task id, origin module, exported binding
}
impl Apps {
    pub fn apply(self, files: &mut [GraphFile], covered: &BTreeSet<&str>) {
        let occupied: BTreeSet<_> = files
            .iter()
            .filter(|f| f.language == "python")
            .map(|f| f.path.clone())
            .collect();
        let executable = |f: &GraphFile, module: &str| {
            crate::resolution::module_paths(f, module)
                .into_iter()
                .filter(|p| p.ends_with(".py") && occupied.contains(p))
                .collect::<BTreeSet<_>>()
        };
        let mut valid = BTreeMap::new();
        for f in files.iter().filter(|f| !covered.contains(f.path.as_str())) {
            if let Some(names) = self.constructed.get(&f.path) {
                // If this checkout can supply its own "celery", package
                // identity is not established by the dependency's spelling.
                if executable(f, "celery").is_empty() {
                    valid.insert(f.path.clone(), names);
                }
            }
        }
        for f in files
            .iter_mut()
            .filter(|f| !covered.contains(f.path.as_str()))
        {
            let Some(items) = self.candidates.get(&f.path) else {
                continue;
            };
            let mut ids = BTreeSet::new();
            for (id, module, name) in items {
                let modules = executable(f, module);
                if modules.len() != 1 {
                    continue;
                }
                if modules
                    .first()
                    .and_then(|p| valid.get(p))
                    .is_some_and(|s| s.contains(name))
                {
                    ids.insert(id.as_str());
                }
            }
            for n in &mut f.nodes {
                if ids.contains(n.id.as_str()) {
                    n.metadata["celeryTask"] = true.into();
                    n.metadata["celeryAppEvidence"] = "source-imported-constructor".into();
                }
            }
        }
    }
}
