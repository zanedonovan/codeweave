//! Objective-C spellings for a bounded ASCII subset of Swift declarations.
//! A spelling is not an ABI guarantee, a linked class, or an observed call.
mod declaration;
mod receiver;
use cg_core::{GraphFile, Node};
pub(crate) use declaration::annotate;
pub use declaration::exposure;
use std::collections::BTreeSet;

const MAX_PARTS: usize = 32;
fn ident(s: &str) -> bool {
    let mut b = s.bytes();
    s.len() <= 128
        && b.next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn with_case(s: &str, upper: bool) -> Option<String> {
    if !ident(s) {
        return None;
    }
    let mut bytes = s.as_bytes().to_vec();
    if upper {
        bytes[0].make_ascii_uppercase()
    } else {
        bytes[0].make_ascii_lowercase()
    }
    String::from_utf8(bytes).ok()
}
fn selector(s: &str) -> Option<usize> {
    if s.len() > 1024 {
        return None;
    }
    if ident(s) {
        return Some(0);
    }
    let mut n = 0;
    for part in s.strip_suffix(':')?.split(':') {
        if !ident(part) {
            return None;
        }
        n += 1;
    }
    (n <= MAX_PARTS).then_some(n)
}
/// Swift's exporter spelling is approximated only for complete supported
/// labels. Explicit names must have exactly the declared arity.
pub fn method(base: &str, labels: &[Option<&str>], explicit: Option<&str>) -> Option<String> {
    if !ident(base) || labels.len() > MAX_PARTS {
        return None;
    }
    if let Some(custom) = explicit {
        return (selector(custom) == Some(labels.len())).then(|| custom.into());
    }
    let mut name = base.to_owned();
    for (i, label) in labels.iter().enumerate() {
        if let Some(l) = label.filter(|s| *s != "_" && !s.is_empty()) {
            if !ident(l) {
                return None;
            }
            if i == 0 {
                name.push_str("With");
                name.push_str(&with_case(l, true)?);
            } else {
                name.push_str(l)
            }
        } else if i != 0 {
            return None;
        }
        name.push(':');
    }
    selector(&name)?;
    Some(name)
}
pub fn initializer(
    external: &[Option<&str>],
    internal: &[&str],
    explicit: Option<&str>,
) -> Option<String> {
    if external.len() != internal.len() || external.len() > MAX_PARTS {
        return None;
    }
    if let Some(custom) = explicit {
        return (selector(custom) == Some(external.len())).then(|| custom.into());
    }
    let mut name = String::from("init");
    for (i, (ext, local)) in external.iter().zip(internal).enumerate() {
        let part = ext.filter(|s| *s != "_" && !s.is_empty()).unwrap_or(local);
        if !ident(part) || part == "_" {
            return None;
        }
        if i == 0 {
            name.push_str("With");
            name.push_str(&with_case(part, true)?)
        } else {
            name.push_str(part)
        }
        name.push(':');
    }
    selector(&name)?;
    Some(name)
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Accessors {
    pub getter: String,
    pub setter: Option<String>,
}
pub fn accessors(name: &str, explicit: Option<&str>, writable: bool) -> Option<Accessors> {
    if !ident(name) {
        return None;
    }
    let getter = explicit.unwrap_or(name);
    if !ident(getter) {
        return None;
    }
    Some(Accessors {
        getter: getter.into(),
        setter: if writable {
            Some(format!("set{}:", with_case(getter, true)?))
        } else {
            None
        },
    })
}
/// Possible Swift *names*, not evidence to choose a target across files.
pub fn swift_names(s: &str) -> Vec<String> {
    let Some(arity) = selector(s) else {
        return vec![];
    };
    let first = s.split(':').next().unwrap_or("");
    let mut names = vec![first.to_owned()];
    let mut add = |name: &str| {
        if !names.iter().any(|e| e == name) {
            names.push(name.to_string());
        }
    };
    if first.starts_with("initWith") {
        add("init")
    }
    if arity > 0 && first.as_bytes()[0].is_ascii_lowercase() {
        let prefixes = [
            "With", "For", "By", "In", "On", "At", "From", "To", "Of", "As",
        ];
        for i in 1..first.len() {
            if !first[..i].bytes().all(|c| c.is_ascii_alphanumeric()) {
                break;
            }
            if prefixes.iter().any(|p| {
                first[i..]
                    .strip_prefix(p)
                    .is_some_and(|t| t.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
            }) {
                add(&first[..i]);
                break;
            }
        }
    }
    if arity == 1 {
        if let Some(t) = first
            .strip_prefix("set")
            .filter(|s| s.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
        {
            if let Some(s) = with_case(t, false) {
                add(&s)
            }
        }
    }
    names
}
/// Cheap project capability hints; neither proves cross-language visibility.
pub fn mixed_project<'a>(files: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut swift, mut objc) = (false, false);
    for p in files {
        swift |= p.ends_with(".swift");
        objc |= p.ends_with(".m") || p.ends_with(".mm");
        if swift && objc {
            return true;
        }
    }
    false
}
pub fn selector_shaped(s: &str) -> bool {
    selector(s).is_some_and(|n| n > 0)
}
/// Select a unique declaration in an **explicit, indexed owner**, not a
/// process-wide name dictionary. Returns no call edge. Compiler-covered source
/// and ambiguous selector shapes are withheld from this heuristic.
pub fn lookup<'a>(
    files: &'a [GraphFile],
    owner_id: Option<&str>,
    class_member: bool,
    spelling: &str,
) -> Option<&'a Node> {
    selector(spelling)?;
    let owner_id = owner_id?;
    let mut owners = files.iter().flat_map(|f| {
        f.nodes
            .iter()
            .filter(move |n| n.id == owner_id && n.kind == "class" && n.language == "swift")
            .map(move |n| (f, n))
    });
    let (f, owner) = owners.next()?;
    if owners.next().is_some()
        || f.nodes
            .iter()
            .any(|n| n.scip_symbol.is_some() || n.metadata.get("scipDocumentHash").is_some())
    {
        return None;
    }
    let children: BTreeSet<_> = f
        .edges
        .iter()
        .filter(|e| e.kind == "contains" && e.source == owner.id)
        .map(|e| e.target.as_str())
        .collect();
    let mut candidates = f.nodes.iter().filter(|n| {
        let meta = &n.metadata["objcSelectorCandidate"];
        children.contains(n.id.as_str())
            && meta.get("ownerId").and_then(|v| v.as_str()) == Some(owner_id)
            && meta["classMember"].as_bool() == Some(class_member)
            && meta["selectors"]
                .as_array()
                .is_some_and(|xs| xs.iter().any(|x| x.as_str() == Some(spelling)))
    });
    let target = candidates.next()?;
    candidates.next().is_none().then_some(target)
}

/// Navigate from a real indexed Objective-C message and a *separately supplied*
/// explicit Swift owner ID. A caller that cannot provide the owner gets no
/// result. The retained caller must prove a direct typed parameter or class
/// literal matching a unique explicitly named NSObject subclass. This checks
/// source-level type/selector shape, not build visibility or execution.
/// It never adds an edge to the graph.
pub fn lookup_for_site<'a>(
    files: &'a [GraphFile],
    source_path: &str,
    site: &cg_core::Reference,
    known_owner: Option<&str>,
    class_member: bool,
) -> Option<&'a Node> {
    if site.reference_kind != "calls" {
        return None;
    }
    let mut origin = files
        .iter()
        .filter(|f| f.path == source_path && f.language == "objc");
    let source = origin.next()?;
    if origin.next().is_some()
        || !source.references.contains(site)
        || source
            .nodes
            .iter()
            .any(|n| n.scip_symbol.is_some() || n.metadata.get("scipDocumentHash").is_some())
        || !source.nodes.iter().any(|n| n.id == site.from_node_id)
    {
        return None;
    }
    let selector = site.reference_name.rsplit('.').next()?;
    let target = lookup(files, known_owner, class_member, selector)?;
    let id = known_owner?;
    let class = files
        .iter()
        .flat_map(|f| &f.nodes)
        .find(|n| n.id == id)?
        .metadata["explicitObjcClassName"]
        .as_str()?;
    if files
        .iter()
        .flat_map(|f| &f.nodes)
        .filter(|n| n.metadata["explicitObjcClassName"].as_str() == Some(class))
        .take(2)
        .count()
        != 1
    {
        return None;
    }
    receiver::matches(source.source.as_deref()?, site, class, class_member)?;
    Some(target)
}
