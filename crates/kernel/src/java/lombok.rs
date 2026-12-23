//! Evidence from one compilation unit only. Explicit provider spelling is not
//! a claim that javac enabled a processor, or that its artifact is genuine.
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

fn known(path: &str) -> bool {
    matches!(
        path,
        "lombok.Getter"
            | "lombok.Setter"
            | "lombok.Data"
            | "lombok.Value"
            | "lombok.Builder"
            | "lombok.ToString"
            | "lombok.EqualsAndHashCode"
            | "lombok.experimental.SuperBuilder"
            | "lombok.experimental.Accessors"
            | "lombok.extern.slf4j.Slf4j"
            | "lombok.extern.slf4j.XSlf4j"
            | "lombok.extern.log4j.Log4j"
            | "lombok.extern.log4j.Log4j2"
            | "lombok.extern.java.Log"
            | "lombok.extern.apachecommons.CommonsLog"
            | "lombok.extern.jbosslog.JBossLog"
            | "lombok.extern.flogger.Flogger"
            | "lombok.CustomLog"
    )
}
#[derive(Default)]
pub(super) struct Bindings {
    imports: BTreeMap<String, Option<String>>,
    shadows: BTreeSet<String>,
}
impl Bindings {
    pub fn from_source(root: Node, s: &str) -> Self {
        let mut out = Self::default();
        let mut c = root.walk();
        loop {
            let n = c.node();
            match n.kind() {
                "import_declaration" => {
                    let mut cs = n.walk();
                    let ns = n
                        .named_children(&mut cs)
                        .filter(|n| !n.is_extra())
                        .collect::<Vec<_>>();
                    // A wildcard is not an explicit provider, and static
                    // imports can compete for a simple type name but never
                    // authenticate one here.
                    if let [name] = ns.as_slice() {
                        let full = &s[name.byte_range()];
                        if let Some((_, simple)) = full.rsplit_once('.') {
                            let path = (known(full)
                                && !(0..n.child_count())
                                    .filter_map(|i| n.child(i))
                                    .any(|x| x.kind() == "static"))
                            .then(|| full.to_owned());
                            out.imports
                                .entry(simple.to_owned())
                                .and_modify(|v| {
                                    if *v != path {
                                        *v = None
                                    }
                                })
                                .or_insert(path);
                        }
                    }
                }
                "class_declaration"
                | "interface_declaration"
                | "record_declaration"
                | "enum_declaration"
                | "annotation_type_declaration"
                | "type_parameter" => {
                    if let Some(name) = n.child_by_field_name("name").or_else(|| n.named_child(0)) {
                        out.shadows.insert(s[name.byte_range()].to_owned());
                    }
                }
                _ => {}
            }
            if c.goto_first_child() {
                continue;
            }
            while !c.goto_next_sibling() {
                if !c.goto_parent() {
                    return out;
                }
            }
        }
    }
    pub fn provider<'s>(&'s self, name: &'s str, mut owner: Node) -> Option<&'s str> {
        if name.contains('.') {
            return (known(name) && !self.shadows.contains("lombok")).then_some(name);
        }
        if self.shadows.contains(name) {
            return None;
        }
        loop {
            if owner.child_by_field_name("superclass").is_some()
                || owner.child_by_field_name("interfaces").is_some()
            {
                return None;
            }
            let Some(p) = owner.parent() else { break };
            owner = p;
        }
        self.imports.get(name)?.as_deref()
    }
}
