//! Exact source navigation within the admitted checkout. No ColdFusion mapping,
//! runtime class loader, DI registry, last-component matching or method-name join.
mod spelling;
mod mapping;
use super::{norm, Edge, GraphFile, Node, Reference};
use spelling::{file_key, ident};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn manages(f: &GraphFile, r: &Reference) -> bool {
    f.language == "cfml"
        && (matches!(r.reference_kind.as_str(), "extends" | "implements")
            || (r.reference_kind == "calls"
                && (r.reference_name.contains('.')
                    || r.candidates.iter().any(|c| c == "cfml-unbound-member"))))
}
pub(super) struct Files<'a> {
    entries: BTreeMap<String, Option<Component<'a>>>,
}
struct Component<'a> {
    path: &'a str,
    class: &'a Node,
    members: BTreeMap<String, Option<&'a Node>>,
    unique_members: BTreeMap<&'a str, &'a Node>,
}
impl<'a> Component<'a> {
    fn parse(f: &'a GraphFile) -> Option<Self> {
        let mut files = f.nodes.iter().filter(|n| n.kind == "file");
        let file = files.next()?;
        if files.next().is_some() || file.metadata["cfIncomplete"] == true {
            return None;
        }
        let mut decl = f
            .nodes
            .iter()
            .filter(|n| matches!(n.kind.as_str(), "class" | "interface"));
        let class = decl.next()?;
        if decl.next().is_some() || !contains(&f.edges, &file.id, &class.id) {
            return None;
        }
        let direct: BTreeSet<_> = f
            .edges
            .iter()
            .filter(|e| e.kind == "contains" && e.source == class.id)
            .map(|e| e.target.as_str())
            .collect();
        let mut members = BTreeMap::new();
        for n in f
            .nodes
            .iter()
            .filter(|n| n.kind == "method" && direct.contains(n.id.as_str()))
        {
            members
                .entry(n.name.to_ascii_lowercase())
                .and_modify(|v| *v = None)
                .or_insert(Some(n));
        }
        let unique_members = members
            .values()
            .filter_map(|n| *n)
            .map(|n| (n.id.as_str(), n))
            .collect();
        Some(Self {
            path: &f.path,
            class,
            members,
            unique_members,
        })
    }
}
fn contains(es: &[Edge], source: &str, target: &str) -> bool {
    es.iter()
        .any(|e| e.kind == "contains" && e.source == source && e.target == target)
}
impl<'a> Files<'a> {
    pub fn new(fs: &'a [GraphFile]) -> Self {
        Self::from_files(fs.iter())
    }
    fn from_files(fs: impl Iterator<Item = &'a GraphFile>) -> Self {
        let mut entries = BTreeMap::new();
        for f in fs.filter(|f| {
            f.path
                .rsplit_once('.')
                .is_some_and(|(_, x)| x.eq_ignore_ascii_case("cfc"))
        }) {
            entries
                .entry(f.path.to_ascii_lowercase())
                .and_modify(|entry| *entry = None)
                .or_insert_with(|| {
                    (f.language == "cfml")
                        .then(|| Component::parse(f))
                        .flatten()
                });
        }
        Self { entries }
    }
    pub fn target(
        &self,
        f: &GraphFile,
        r: &Reference,
        covered: &BTreeSet<&str>,
    ) -> Option<(String, &'static str)> {
        let src = self.entries.get(&f.path.to_ascii_lowercase())?.as_ref()?;
        let (ty, member, factory_arity, named_import) = match r.reference_kind.as_str() {
            "extends" | "implements" if r.from_node_id == src.class.id => {
                (r.reference_name.as_str(), None, None, false)
            }
            "calls" => {
                let [hint] = r.candidates.as_slice() else {
                    return None;
                };
                let (_, m) = r.reference_name.split_once('.')?;
                if !ident(m) {
                    return None;
                }
                if let Some(ty) = hint.strip_prefix("cfml-component:") {
                    (ty, Some(m), None, false)
                } else if let Some(ty) = hint.strip_prefix("cfml-imported-component:") {
                    let (prefix, alias) = ty.rsplit_once('.')?;
                    if !prefix.split('.').all(ident)
                        || !ident(alias)
                        || covered.contains(src.path)
                        || r.scip_symbol.is_some()
                        || r.source_file_path.as_deref().is_some_and(|p| p != src.path)
                        || self.entries.contains_key(&file_key(src.path, alias)?)
                    {
                        return None;
                    }
                    let caller = src.unique_members.get(r.from_node_id.as_str())?;
                    if (r.line, r.column) < (caller.start_line, caller.start_column)
                        || (r.line, r.column) >= (caller.end_line, caller.end_column)
                    {
                        return None;
                    }
                    let file = f.nodes.iter().find(|n| n.kind == "file")?;
                    let mut imports = f.nodes.iter().filter(|n| {
                        n.kind == "import"
                            && n.name
                                .rsplit_once('.')
                                .is_some_and(|(_, name)| name.eq_ignore_ascii_case(alias))
                    });
                    let import = imports.next()?;
                    if imports.next().is_some()
                        || import.name != ty
                        || import.qualified_name != ty
                        || (import.end_line, import.end_column)
                            > (src.class.start_line, src.class.start_column)
                        || !contains(&f.edges, &file.id, &import.id)
                    {
                        return None;
                    }
                    (ty, Some(m), None, true)
                } else {
                    let (arity, ty) = hint
                        .strip_prefix("cfml-literal-factory:")?
                        .split_once(':')?;
                    let arity = arity.parse::<u64>().ok().filter(|n| *n <= 32)?;
                    if !ty.contains('.')
                        || !ty.split('.').all(ident)
                        || covered.contains(src.path)
                        || r.source_file_path.as_deref().is_some_and(|p| p != src.path)
                    {
                        return None;
                    }
                    let caller = src.unique_members.get(r.from_node_id.as_str())?;
                    if !(caller.start_line..=caller.end_line).contains(&r.line) {
                        return None;
                    }
                    (ty, Some(m), Some(arity), false)
                }
            }
            _ => return None,
        };
        let key = file_key(&f.path, ty)?;
        if ty.contains('.') && !ty.contains('/') {
            let neighbor = Path::new(&f.path).parent()?.join(&key);
            let near = norm(&neighbor)?.to_ascii_lowercase();
            // The input alone does not choose webroot vs caller-relative lookup.
            if near != key && self.entries.contains_key(&near) {
                return None;
            }
        }
        let dst = self.entries.get(&key)?.as_ref()?;
        Self::target_component(src, dst, r, member, factory_arity, named_import, covered)
    }

    fn target_component(
        src: &Component<'_>, dst: &Component<'_>, r: &Reference,
        member: Option<&str>, factory_arity: Option<u64>, named_import: bool,
        covered: &BTreeSet<&str>,
    ) -> Option<(String, &'static str)> {
        if covered.contains(dst.path) {
            return None;
        }
        if let Some(m) = member {
            let target = dst.members.get(&m.to_ascii_lowercase())?.as_ref()?;
            if target.metadata["cfAccessUnproven"] == true {
                return None;
            }
            if target.metadata["visibility"] == "private" && src.path != dst.path {
                return None;
            }
            if target.metadata["visibility"] == "package"
                && Path::new(src.path).parent() != Path::new(dst.path).parent()
            {
                return None;
            }
            let basis = if let Some(arity) = factory_arity {
                if src.class.kind != "class"
                    || dst.class.kind != "class"
                    || target.metadata["cfFactoryArity"].as_u64() != Some(arity)
                {
                    return None;
                }
                "cfml-literal-factory"
            } else if named_import {
                if src.class.kind != "class" || dst.class.kind != "class" {
                    return None;
                }
                "cfml-named-import-receiver"
            } else {
                "cfml-declared-receiver"
            };
            Some((target.id.clone(), basis))
        } else {
            if src.path == dst.path {
                return None;
            }
            let want = if r.reference_kind == "implements" || src.class.kind == "interface" {
                "interface"
            } else {
                "class"
            };
            (dst.class.kind == want).then(|| (dst.class.id.clone(), "cfml-component-path"))
        }
    }
}

const MAX_MAPPED_SITES: usize = 2048;

pub(super) fn mapped_links(
    fs: &[GraphFile], covered: &BTreeSet<&str>, authority: &crate::corpus::CfmlAuthority,
) -> BTreeMap<String, Vec<Edge>> {
    let empty = BTreeMap::new();
    if !authority.ready() || covered.contains("Application.cfc") { return empty; }
    // All participating bodies already came through original admission; a
    // bounded source set means hashing and grammar work cannot grow unbounded.
    let sources: BTreeMap<_,_> = fs.iter().filter(|f| f.language == "cfml" && !covered.contains(f.path.as_str()) && f.diagnostics.is_empty())
        .filter_map(|f| authority.text(&f.path,&f.content_hash).map(|text|(f.path.as_str(), (f,text)))).collect();
    if sources.values().try_fold(0usize, |n,(f,_)|n.checked_add(f.references.len())).is_none_or(|n| n > MAX_MAPPED_SITES) {return empty;}
    let index = Files::from_files(sources.values().map(|(f,_)|*f));
    let Some((mapper,mapper_text)) = sources.get("Application.cfc") else {return empty;};
    let Some(mapper_component) = index.entries.get("application.cfc").and_then(Option::as_ref) else { return empty; };
    if mapper_component.path != mapper.path || mapper_component.class.kind != "class" || mapper_component.class.scip_symbol.is_some() { return empty; }
    let Some(map) = mapping::mapping(mapper_text) else { return empty; };
    // Certify complete direct source/provider scopes once per admitted file.
    let profiles: BTreeMap<_,_> = sources.iter().filter_map(|(&path,&(f,text))| {
        let src = index.entries.get(&path.to_ascii_lowercase())?.as_ref()?;
        if src.path != path || src.class.scip_symbol.is_some() {return None;}
        mapping::profile(f,text,src.class).map(|p|(path,p))
    }).collect();
    let mut result = BTreeMap::new();
    for (&path, &(f,_)) in &sources {
        let Some(src) = index.entries.get(&path.to_ascii_lowercase()).and_then(Option::as_ref) else { continue; };
        let Some(profile) = profiles.get(path) else {continue;};
        let mut selected = Vec::new();
        let mut counts = BTreeMap::new();
        for r in &f.references {
            *counts.entry((&r.from_node_id, &r.reference_kind, r.line, r.column)).or_insert(0usize) += 1;
        }
        for r in &f.references {
            if counts.get(&(&r.from_node_id,&r.reference_kind,r.line,r.column)) != Some(&1) || !manages(f,r) || r.scip_symbol.is_some() || r.source_file_path.as_deref().is_some_and(|p| p!=path)
                || index.target(f,r,covered).is_some() { continue; }
            let (ty, member, basis) = match r.reference_kind.as_str() {
                "extends" if r.from_node_id == src.class.id && r.candidates.is_empty() && profile.extends_site(r)
                    => (r.reference_name.as_str(), None, "cfml-mapped-component-path"),
                "calls" => {
                    let [hint] = r.candidates.as_slice() else {continue;};
                    let Some(ty) = hint.strip_prefix("cfml-component:") else {continue;};
                    let Some((_,member)) = r.reference_name.split_once('.') else {continue;};
                    let Some(owner) = src.unique_members.get(r.from_node_id.as_str()) else {continue;};
                    if owner.scip_symbol.is_some() || !ident(member) || !profile.sites.iter().any(|s| s.owner == r.from_node_id && s.ty == ty && s.name == r.reference_name && (s.line,s.column)==(r.line,r.column)) {continue;}
                    (ty,Some(member),"cfml-mapped-declared-receiver")
                }
                _ => continue,
            };
            let Some((alias, tail)) = ty.split_once('.') else {continue;};
            if ty.len() > 512 || !alias.eq_ignore_ascii_case(map.alias) || !tail.split('.').all(ident) {continue;}
            let Some(ordinary) = file_key(path,ty) else {continue;};
            let Some(parent) = Path::new(path).parent().and_then(Path::to_str) else {continue;};
            let near = if parent.is_empty(){ordinary.clone()}else{format!("{parent}/{ordinary}")};
            if authority.exists(&ordinary) != Some(false) || authority.exists(&near) != Some(false) {continue;}
            let target_path = format!("{}/{}.cfc",map.directory,tail.replace('.',"/"));
            let Some((target_file,_)) = sources.get(target_path.as_str()) else {continue;};
            let Some(provider) = profiles.get(target_path.as_str()) else {continue;};
            let Some(dst) = index.entries.get(&target_path.to_ascii_lowercase()).and_then(Option::as_ref) else {continue;};
            if dst.path != target_file.path || src.path == dst.path || dst.class.scip_symbol.is_some() {continue;}
            let Some((target,_)) = Files::target_component(src,dst,r,member,None,false,covered) else {continue;};
            if member.is_some() && (src.class.kind!="class" || dst.class.kind!="class" || !provider.zero_arg_methods.contains(&target)) {continue;}
            if !target_file.nodes.iter().any(|n| n.id == target && n.scip_symbol.is_none()
                && (member.is_none() || !matches!(n.metadata["visibility"].as_str(),Some("private" | "package")))) {continue;}
            selected.push(Edge{source:r.from_node_id.clone(),target,kind:r.reference_kind.clone(),line:Some(r.line),column:Some(r.column),provenance:"heuristic".into(),
                metadata:serde_json::json!({"basis":basis,"runtimeVerified":false,"mappingEvidence":"root-application-literal","mappingPath":"Application.cfc"})});
        }
        if !selected.is_empty(){result.insert(path.to_owned(), selected);}
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn component_coverage_and_access_boundaries() {
        let src = cg_extract::extract(
            "caller.cfc",
            "component { function go(required svc.One one) { return one.ping(); } }",
            "cfml",
        )
        .unwrap();
        let receiver = src
            .references
            .iter()
            .find(|r| r.reference_name == "one.ping")
            .unwrap();
        let dst = |access: &str| {
            cg_extract::extract("svc/One.cfc",&format!("<cfcomponent><cffunction name='ping' {access}><cfreturn 1></cffunction></cfcomponent>"),"cfml").unwrap()
        };
        for (access, expected) in [
            ("", true),
            ("access='public'", true),
            ("access='private'", false),
            ("access='package'", false),
            ("access='#scope#'", false),
            ("access='public' access='private'", false),
        ] {
            let fs = [src.clone(), dst(access)];
            let index = Files::new(&fs);
            assert_eq!(
                index.target(&src, receiver, &BTreeSet::new()).is_some(),
                expected,
                "{access}"
            );
            assert!(index
                .target(&src, receiver, &BTreeSet::from(["svc/One.cfc"]))
                .is_none());
        }
    }
    #[test]
    fn named_import_requires_source_owner_import_and_uncovered_endpoints() {
        let src = cg_extract::extract(
            "handlers/Run.cfc",
            "import svc.One;\ncomponent { function go(required One x) { return x.ping(1); } }",
            "cfml",
        )
        .unwrap();
        let r = src
            .references
            .iter()
            .find(|r| r.reference_name == "x.ping")
            .unwrap();
        let dst = cg_extract::extract(
            "svc/One.cfc",
            "component { function ping(any n) { return n; } }",
            "cfml",
        )
        .unwrap();
        let fs = [src.clone(), dst.clone()];
        let idx = Files::new(&fs);
        assert_eq!(
            idx.target(&src, r, &BTreeSet::new()).unwrap().1,
            "cfml-named-import-receiver"
        );
        for path in ["handlers/Run.cfc", "svc/One.cfc"] {
            assert!(idx.target(&src, r, &BTreeSet::from([path])).is_none());
        }
        for bad in [
            Reference {
                line: 999,
                ..r.clone()
            },
            Reference {
                source_file_path: Some("Other.cfc".into()),
                ..r.clone()
            },
            Reference {
                from_node_id: "missing-member".into(),
                ..r.clone()
            },
            Reference {
                scip_symbol: Some("foreign".into()),
                ..r.clone()
            },
            Reference {
                candidates: vec!["cfml-imported-component:One".into()],
                ..r.clone()
            },
            Reference {
                candidates: vec!["cfml-imported-component:other.One".into()],
                ..r.clone()
            },
        ] {
            assert!(idx.target(&src, &bad, &BTreeSet::new()).is_none());
        }
        let mut missing = src.clone();
        missing.nodes.retain(|n| n.kind != "import");
        let fs = [missing.clone(), dst];
        assert!(Files::new(&fs)
            .target(&missing, r, &BTreeSet::new())
            .is_none());
    }

    #[test]
    fn literal_factory_requires_unique_ordinary_member_arity_and_owner() {
        let source =
            "component { function go(){ var x=CreateObject('svc.One'); return x.ping(1); } }";
        let src = cg_extract::extract("handler/Run.cfc", source, "cfml").unwrap();
        let receiver = src
            .references
            .iter()
            .find(|r| r.reference_name == "x.ping")
            .unwrap();
        assert_eq!(receiver.candidates, ["cfml-literal-factory:1:svc.One"]);
        let make = |body: &str| cg_extract::extract("svc/One.cfc", body, "cfml").unwrap();
        for (body, expected) in [
            ("component { function ping(any n) { return n; } }", true),
            ("component { function ping(any n) { return arguments.n; } }", true),
            ("component { function ping(any n) { return n; } this.ping=function(z){return z;}; }", false),
            ("component extends='Base' { function ping(any n) { return n; } }", false),
            ("component { public function ping(required string n) { return n; } }", true),
            ("component { private function ping(any n) { return n; } }", false),
            ("component { package function ping(any n) { return n; } }", false),
            ("component { public static any function ping(any n) { return n; } }", false),
            ("component { function ping() { return 1; } }", false),
            ("component { function ping(any n, any m) { return n; } }", false),
            ("component { function ping(any n=1) { return n; } }", false),
            ("component { function ping(any n) { return n; } function PING() { return 1; } }", false),
            ("component { function ping(any n) { return n; } static function PING(any n) { return n; } }", false),
            ("component { function different(any n){return n;} }", false),
            ("interface { function ping(any n); }", false),
            ("<cfcomponent><cffunction name='ping'><cfreturn 1></cffunction></cfcomponent>", false),
        ] {
            let fs = [src.clone(), make(body)];
            let index = Files::new(&fs);
            let result = index.target(&src, receiver, &BTreeSet::new());
            assert_eq!(result.is_some(), expected, "{body}");
            if let Some((id, kind)) = result {
                assert_eq!(kind, "cfml-literal-factory");
                assert!(fs[1].nodes.iter().any(|n| n.id == id && n.name == "ping"));
            }
            for covered in ["handler/Run.cfc", "svc/One.cfc"] {
                assert!(index.target(&src, receiver, &BTreeSet::from([covered])).is_none());
            }
        }
        let dst = make("component { function ping(any n) { return n; } }");
        let fs = [src.clone(), dst.clone()];
        let index = Files::new(&fs);
        for bad in [
            Reference {
                source_file_path: Some("Other.cfc".into()),
                ..receiver.clone()
            },
            Reference {
                line: 999,
                ..receiver.clone()
            },
            Reference {
                from_node_id: "missing-member".into(),
                ..receiver.clone()
            },
            Reference {
                candidates: vec!["cfml-literal-factory:1:One".into()],
                ..receiver.clone()
            },
            Reference {
                candidates: vec!["cfml-literal-factory:33:svc.One".into()],
                ..receiver.clone()
            },
        ] {
            assert!(index.target(&src, &bad, &BTreeSet::new()).is_none());
        }
        let duplicate = cg_extract::extract(
            "handler/Run.cfc",
            &source.replace(" } }", " } function GO(){return 1;} }"),
            "cfml",
        )
        .unwrap();
        let ambiguous = [duplicate.clone(), dst];
        let index = Files::new(&ambiguous);
        let reference = duplicate
            .references
            .iter()
            .find(|r| r.reference_name == "x.ping")
            .unwrap();
        assert!(index
            .target(&duplicate, reference, &BTreeSet::new())
            .is_none());
    }
}
