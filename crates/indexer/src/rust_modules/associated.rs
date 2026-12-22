//! Concrete inherent functions, keyed by the *resolved declaration* of their owner.
//! Neither a bare function call nor a trait implementation enters this lookup.
use super::{allowed, Addr, Def, Map, Site, Vis};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Member {
    pub owner: Option<Vec<String>>,
    pub name: String,
    pub target: Option<(Def, usize)>,
    pub vis: Vis,
}
type Bound<'a> = (&'a str, &'a Addr, &'a Member);
pub(super) struct Index<'a> {
    known: BTreeMap<(&'a str, &'a str), Vec<Bound<'a>>>,
    uncertain: BTreeSet<(&'a str, &'a str)>,
}
fn source_chain(map: &Map<'_>, addr: &Addr) -> bool {
    (0..=addr.1.len()).all(|i| {
        map.at
            .get(&(addr.0.clone(), addr.1[..i].to_vec()))
            .is_some_and(|p| !map.covered.contains(*p))
    })
}
impl<'a> Index<'a> {
    pub fn new(map: &'a Map<'_>) -> Self {
        let mut out = Self {
            known: BTreeMap::new(),
            uncertain: BTreeSet::new(),
        };
        for (addr, &file) in &map.at {
            for member in &map.bridge.units[file].members {
                let owner = member
                    .owner
                    .as_ref()
                    .and_then(|path| map.follow(addr, path, &mut BTreeSet::new(), 0));
                if let Some((_, d)) = owner {
                    if matches!(d.kind.as_str(), "struct" | "enum") {
                        out.known
                            .entry((&d.id, &member.name))
                            .or_default()
                            .push((file, addr, member));
                        continue;
                    }
                }
                // Opaque generic impls, compiler-owned documents and local aliases
                // may hide a competing definition. Never search another target.
                out.uncertain.insert((&addr.0, &member.name));
            }
        }
        out
    }
    pub fn target(&self, map: &Map<'_>, at: &Addr, site: &Site) -> Option<(&'a str, &'a Def)> {
        let argc = site.argc?;
        let (member, owner) = site.path.split_last()?;
        if owner.is_empty() || !source_chain(map, at) {
            return None;
        }
        let (type_file, ty) = map.follow(at, owner, &mut BTreeSet::new(), 0)?;
        let [type_addr] = map.addresses.get(type_file)?.as_slice() else {
            return None;
        };
        if self
            .uncertain
            .contains(&(type_addr.0.as_str(), member.as_str()))
        {
            return None;
        }
        let [(file, where_declared, method)] = self
            .known
            .get(&(ty.id.as_str(), member.as_str()))?
            .as_slice()
        else {
            return None;
        };
        let (d, arity) = method.target.as_ref()?;
        (arity == &argc
            && type_addr.0 == where_declared.0
            && source_chain(map, type_addr)
            && source_chain(map, where_declared)
            && allowed(method.vis, where_declared, at))
        .then_some((file, d))
    }
}
