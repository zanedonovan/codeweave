//! A source-location observation is not a callable symbol. This collection
//! deliberately never enters native definition, owner or dispatch tables.
use super::*;

pub(super) const KIND: &str = "native_registration_site";
pub(super) const MAX_SITES_PER_OWNER: usize = 256;
pub(super) struct Site {
    pub family: Family,
    parent: String,
    row: Row,
}

impl Site {
    pub(super) fn new(
        g: &GraphFile,
        parent: &Row,
        family: Family,
        name: &str,
        position: (u32, u32),
        syntax: &'static str,
    ) -> Self {
        let (platform, reason) = match family {
            Family::Expo => ("kotlin", "no_explicit_expo_module_definition_import"),
            Family::Legacy => ("objc", "no_explicit_react_bridge_header"),
        };
        let row = Row {
            id: format!(
                "mobile-site:{}:{platform}:{}:{}",
                g.path, position.0, position.1
            ),
            name: name.to_owned(),
            kind: KIND.to_owned(),
            qualified_name: format!(
                "{}::syntax::{name}@{}:{}",
                parent.qualified_name, position.0, position.1
            ),
            file_path: g.path.clone(),
            language: g.language.clone(),
            start_line: position.0,
            end_line: position.0,
            start_column: position.1,
            end_column: position.1 + name.encode_utf16().count() as u32,
            metadata: serde_json::json!({"synthesizedBy":"native-registration-syntax","syntax":syntax,
                "registrationVerified":false,"isExported":false,"callable":false,"sourceEvidenceGap":reason}),
            ..Default::default()
        };
        Self {
            family,
            parent: parent.id.clone(),
            row,
        }
    }

    pub(super) fn publish(&self, g: &mut GraphFile, out: &mut Vec<Edge>) {
        g.nodes.push(self.row.clone());
        out.push(edge(
            &self.parent,
            &self.row.id,
            "contains",
            (self.row.start_line, self.row.start_column),
            "native-registration-syntax",
            &self.row.name,
        ));
    }
}

// For unexpanded Objective-C macros, require a real implementation and
// identifier anchors in the raw pinned CST *and* the bounded literal selector
// syntax checked by the token walker. No preprocessor or macro is executed.
pub(super) fn objc_anchor(
    tree: &cg_kernel::ts::Tree,
    s: &str,
    class: &str,
    implementation: usize,
    mac: usize,
    selector: usize,
    name: &str,
) -> bool {
    let root = tree.root_node();
    let exact = |n: cg_kernel::ts::Node<'_>, at: usize, word: &str| {
        let end = at.checked_add(word.len())?;
        let leaf = n.descendant_for_byte_range(at, end)?;
        (leaf.start_byte() == at && leaf.end_byte() == end && t(leaf, s) == word)
            .then_some((leaf.kind(), leaf.parent().map(|p| p.kind())))
    };
    if exact(root, mac, "RCT_EXPORT_METHOD") != Some(("identifier", Some("macro_type_specifier"))) {
        return false;
    }
    let Some(mut region) = root.descendant_for_byte_range(mac, mac + "RCT_EXPORT_METHOD".len())
    else {
        return false;
    };
    for _ in 0..96 {
        if region.kind() == "class_implementation" {
            return region.start_byte() == implementation
                && find(region, "identifier").is_some_and(|id| t(id, s) == class)
                && exact(region, selector, name)
                    .is_some_and(|(k, _)| matches!(k, "identifier" | "type_identifier"));
        }
        let Some(p) = region.parent() else {
            return false;
        };
        region = p;
    }
    false
}

/// Compute all tentative Objective-C anchor columns in one monotone UTF-8
/// scan. Files with >256 candidate directives abstain instead of repeatedly
/// scanning arbitrarily long lines for UTF-16 columns.
pub(super) fn objc_locations(
    src: &str,
    ts: &[super::legacy::Tok<'_>],
) -> Option<BTreeMap<usize, (u32, u32)>> {
    let mut anchors = BTreeSet::new();
    let mut candidates = 0;
    for w in ts.windows(3) {
        if w[0].s == "@" && w[1].s == "implementation" {
            anchors.insert(w[0].at);
        }
        if w[0].s == "RCT_EXPORT_METHOD" && w[1].s == "(" {
            candidates += 1;
            if candidates > MAX_SITES_PER_OWNER {
                return None;
            }
            anchors.insert(w[2].at);
        }
        // Irrelevant implementation-only files also have a bounded budget.
        if anchors.len() > 2 * MAX_SITES_PER_OWNER {
            return None;
        }
    }
    let (mut last, mut row, mut col) = (0, 1, 0);
    let mut result = BTreeMap::new();
    for at in anchors {
        for ch in src.get(last..at)?.chars() {
            if ch == '\n' {
                row += 1;
                col = 0;
            } else {
                col += ch.len_utf16() as u32;
            }
        }
        result.insert(at, (row, col));
        last = at;
    }
    Some(result)
}
