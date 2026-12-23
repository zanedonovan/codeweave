//! Static MyBatis <include> bindings. The databaseId is a source condition,
//! not the database of a deployed application.
use cg_core::Node;
use std::collections::{BTreeMap, BTreeSet};

type Key = (String, String); // project scope, fully qualified statement or fragment
#[derive(Default)]
pub(super) struct Catalog {
    fragments: BTreeMap<Key, Family>,
    statements: BTreeMap<Key, Family>,
    dynamic_namespace_scopes: BTreeSet<String>,
    opaque: BTreeSet<(String, String, bool)>, // scope, namespace, fragment vs statement
}
pub(super) struct Site {
    pub id: String,
    pub path: String,
}
#[derive(Default)]
struct Family {
    definitions: BTreeMap<Option<String>, Site>,
    ambiguous: bool,
}
fn selector(node: &Node) -> Option<Option<&str>> {
    match node.metadata.get("mybatisDatabaseId") {
        None => Some(None),
        Some(value) => value.as_str().map(Some),
    }
}
fn is_fragment(node: &Node) -> bool {
    node.signature.as_deref() == Some("<sql>")
}
impl Family {
    fn insert(&mut self, node: &Node) {
        let Some(db) = selector(node) else {
            self.ambiguous = true;
            return;
        };
        let site = Site {
            id: node.id.clone(),
            path: node.file_path.clone(),
        };
        if self
            .definitions
            .insert(db.map(str::to_owned), site)
            .is_some()
        {
            self.ambiguous = true;
        }
    }
    fn select(&self, db: Option<&str>) -> Option<&Site> {
        if self.ambiguous {
            return None;
        }
        match db {
            Some(db) => self
                .definitions
                .get(&Some(db.to_owned()))
                .or_else(|| self.definitions.get(&None)),
            // A plain source can be active under any provider. A sole named alternative
            // isn't guaranteed to exist; multiple variants can disagree.
            None if self.definitions.len() == 1 => self.definitions.get(&None),
            None => None,
        }
    }
}
// XMLMapperBuilder's declaration IDs may redundantly include their OWN namespace.
// These occupy the same MyBatis key; the original indexed node identity stays unchanged.
fn key(scope: &str, namespace: &str, id: &str) -> Option<Key> {
    let full = if !id.contains('.') {
        format!("{namespace}.{id}")
    } else if id
        .strip_prefix(namespace)
        .is_some_and(|tail| tail.starts_with('.'))
    {
        id.to_owned()
    } else {
        return None;
    };
    Some((scope.to_owned(), full))
}
impl Catalog {
    pub fn record(&mut self, scope: &str, namespace: &str, node: &Node) {
        let Some(id) = node
            .qualified_name
            .strip_prefix(namespace)
            .and_then(|s| s.strip_prefix("::"))
        else {
            return;
        };
        let fragment = is_fragment(node);
        if namespace.contains(['$', '&']) {
            self.dynamic_namespace_scopes.insert(scope.to_owned());
            return;
        }
        // A property-substituted or entity-encoded identifier may occupy any literal key.
        if id.contains(['$', '&']) {
            self.opaque
                .insert((scope.into(), namespace.into(), fragment));
            return;
        }
        let families = if fragment {
            &mut self.fragments
        } else {
            &mut self.statements
        };
        if let Some(key) = key(scope, namespace, id) {
            families.entry(key).or_default().insert(node);
        }
    }
    pub fn target(
        &self,
        scope: &str,
        source_namespace: &str,
        target_namespace: &str,
        id: &str,
        owner: &Node,
    ) -> Option<&Site> {
        if self.dynamic_namespace_scopes.contains(scope) {
            return None;
        }
        let fragment = is_fragment(owner);
        if self
            .opaque
            .contains(&(scope.into(), source_namespace.into(), fragment))
            || self
                .opaque
                .contains(&(scope.into(), target_namespace.into(), true))
        {
            return None;
        }
        let owner_families = if fragment {
            &self.fragments
        } else {
            &self.statements
        };
        let family = owner_families.get(&key(scope, source_namespace, &owner.name)?)?;
        if family.ambiguous {
            return None;
        }
        self.fragments
            .get(&(scope.into(), format!("{target_namespace}.{id}")))?
            .select(selector(owner)?)
    }
}
