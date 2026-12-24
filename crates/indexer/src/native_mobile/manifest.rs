use super::*;
use std::path::Path;
/// Bounded registry version syntax only; dependencies aliased to a different
/// package, paths, URLs and ambiguous duplicate constraints cannot establish RN ownership.
pub(super) fn registry_dep(doc: &serde_json::Value, name: &str, dev: bool) -> bool {
    let sections = [
        "dependencies",
        "peerDependencies",
        "optionalDependencies",
        "devDependencies",
    ];
    let mut vs = sections[..if dev { 4 } else { 3 }]
        .iter()
        .filter_map(|s| doc.get(*s)?.get(name));
    let Some(v) = vs.next().and_then(|v| v.as_str()) else {
        return false;
    };
    if vs.any(|x| x.as_str() != Some(v)) {
        return false;
    }
    if v == "*" {
        return true;
    }
    let c: Vec<_> = v.strip_prefix(['^', '~']).unwrap_or(v).split('.').collect();
    (1..=3).contains(&c.len())
        && c.iter().all(|x| {
            !x.is_empty()
                && (*x == "0" || !x.starts_with('0'))
                && x.bytes().all(|b| b.is_ascii_digit())
                && x.parse::<u32>().is_ok()
        })
}
// New Kotlin eligibility must not depend on a duplicate-key JSON last-wins
// interpretation. The existing older manifest profiles remain unchanged.
fn unique_keys(text: &str) -> bool {
    use serde::de::{Error, MapAccess, SeqAccess, Visitor};
    struct Unique;
    impl<'de> serde::Deserialize<'de> for Unique {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                type Value = Unique;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("JSON without duplicate keys")
                }
                fn visit_bool<E: Error>(self, _: bool) -> Result<Unique, E> {
                    Ok(Unique)
                }
                fn visit_i64<E: Error>(self, _: i64) -> Result<Unique, E> {
                    Ok(Unique)
                }
                fn visit_u64<E: Error>(self, _: u64) -> Result<Unique, E> {
                    Ok(Unique)
                }
                fn visit_f64<E: Error>(self, _: f64) -> Result<Unique, E> {
                    Ok(Unique)
                }
                fn visit_str<E: Error>(self, _: &str) -> Result<Unique, E> {
                    Ok(Unique)
                }
                fn visit_unit<E: Error>(self) -> Result<Unique, E> {
                    Ok(Unique)
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                    while a.next_element::<Unique>()?.is_some() {}
                    Ok(Unique)
                }
                fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Unique, A::Error> {
                    let mut keys = BTreeSet::<String>::new();
                    while let Some(k) = a.next_key::<String>()? {
                        if !keys.insert(k) {
                            return Err(A::Error::custom("duplicate project key"));
                        }
                        a.next_value::<Unique>()?;
                    }
                    Ok(Unique)
                }
            }
            d.deserialize_any(V)
        }
    }
    serde_json::from_str::<Unique>(text).is_ok()
}
#[derive(Clone, serde::Serialize)]
pub(super) struct Package {
    pub root: String,
    pub expo: bool,
    pub rn: bool,
    pub prefix_073: bool,
    pub forward_074: bool,
    pub kotlin_074: bool,
    pub spec_dir: Option<String>,
    pub providers: BTreeMap<String, String>,
}
impl Package {
    pub fn allowed(&self, f: Family) -> bool {
        match f {
            Family::Expo => self.expo,
            Family::Legacy => self.rn,
        }
    }
}
pub(super) fn project_scopes<'a>(
    d: &Dir,
    files: impl Iterator<Item = &'a String>,
) -> anyhow::Result<BTreeMap<String, Package>> {
    let mut docs: BTreeMap<String, Option<Package>> = BTreeMap::new();
    let mut out = BTreeMap::new();
    let mut missing = BTreeSet::new();
    for path in files {
        let Some(parent) = Path::new(path).parent() else {
            continue;
        };
        for dir in parent.ancestors() {
            let name = dir.join("package.json");
            let root = name.to_string_lossy().to_string();
            if missing.contains(&root) {
                continue;
            }
            if !docs.contains_key(&root) {
                match d.symlink_metadata(&name) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        missing.insert(root);
                        continue;
                    }
                    Err(e) => return Err(e.into()),
                    Ok(m) if !m.is_file() => {
                        docs.insert(root.clone(), None);
                    }
                    Ok(_) => {
                        let text = super::super::corpus::optional_text(d, &name)?;
                        let json = text
                            .as_deref()
                            .and_then(|v| serde_json::from_str::<serde_json::Value>(v).ok());
                        let pkg = json.filter(|x| x.is_object()).map(|doc| {
                            let dep = |id: &str| {
                                ["dependencies", "peerDependencies", "optionalDependencies"]
                                    .iter()
                                    .any(|k| doc[k][id].is_string())
                            };
                            let mut providers = BTreeMap::new();
                            let cg = &doc["codegenConfig"];
                            if cg["name"].as_str().is_some_and(ident)
                                && matches!(cg["type"].as_str(), Some("components" | "all"))
                            {
                                if let Some(mp) = cg["ios"]["componentProvider"].as_object() {
                                    for (k, v) in mp {
                                        if let Some(s) = v.as_str().filter(|s| ident(s) && ident(k))
                                        {
                                            providers.insert(k.clone(), s.into());
                                        }
                                    }
                                }
                            }
                            let forward_074 = registry_dep(&doc, "react-native", false)
                                && ["dependencies", "peerDependencies", "optionalDependencies"]
                                    .iter()
                                    .any(|k| doc[*k]["react-native"].as_str() == Some("0.74.0"))
                                && doc.get("overrides").is_none()
                                && doc.get("resolutions").is_none();
                            Package {
                                root: root.clone(),
                                expo: dep("expo-modules-core"),
                                forward_074,
                                kotlin_074: forward_074 && text.as_deref().is_some_and(unique_keys),
                                prefix_073: registry_dep(&doc, "react-native", false)
                                    && ["dependencies", "peerDependencies", "optionalDependencies"]
                                        .iter()
                                        .any(|k| {
                                            doc[*k]["react-native"].as_str() == Some("0.73.0")
                                        }),
                                rn: registry_dep(&doc, "react-native", false),
                                spec_dir: cg["jsSrcsDir"]
                                    .as_str()
                                    .filter(|p| {
                                        !p.is_empty()
                                            && !p.contains(['\\', ':'])
                                            && Path::new(p).components().all(|c| {
                                                matches!(
                                                    c,
                                                    std::path::Component::Normal(_)
                                                        | std::path::Component::CurDir
                                                )
                                            })
                                    })
                                    .map(|p| {
                                        dir.join(p)
                                            .components()
                                            .filter(|c| !matches!(c, std::path::Component::CurDir))
                                            .collect::<std::path::PathBuf>()
                                            .to_string_lossy()
                                            .to_string()
                                    }),
                                providers,
                            }
                        });
                        docs.insert(root.clone(), pkg);
                    }
                }
            }
            if let Some(Some(cx)) = docs.get(&root) {
                out.insert(path.clone(), cx.clone());
            }
            break;
        }
    }
    Ok(out)
}
