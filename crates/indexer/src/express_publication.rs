//! Source-only Express declarations: independent manifest and held source proof.
use crate::corpus::held_names::{self, Kind, Observation, State};
use crate::route_candidates::{qualified_express, ExpressMode};
use anyhow::Result;
use cap_std::fs::Dir;
use cg_core::{Edge, GraphFile};
use serde::de::{Error as _, IgnoredAny, MapAccess, Visitor};
use serde::Deserialize;
use sha2::Sha256;
use std::collections::BTreeSet;
use std::fmt;

// The caller has already bounded and admitted the manifest. Decode maps directly
// so duplicate decoded keys cannot silently replace an earlier declaration.
struct Dependencies(Option<String>);
impl<'de> Deserialize<'de> for Dependencies {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Dependencies;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a dependency object with unique names")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Dependencies, A::Error> {
                let mut seen = BTreeSet::new();
                let mut express = None;
                while let Some((name, version)) = a.next_entry::<String, String>()? {
                    if !seen.insert(name.clone()) {
                        return Err(A::Error::custom("duplicate dependency name"));
                    }
                    if name == "express" {
                        express = Some(version);
                    }
                }
                Ok(Dependencies(express))
            }
        }
        d.deserialize_map(Object)
    }
}

struct Manifest(ExpressMode);
impl<'de> Deserialize<'de> for Manifest {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Object;
        impl<'de> Visitor<'de> for Object {
            type Value = Manifest;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("one unambiguous Express manifest")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Manifest, A::Error> {
                let mut seen = BTreeSet::new();
                let mut version = None;
                let mut mode = ExpressMode::CommonJs;
                while let Some(key) = a.next_key::<String>()? {
                    if !seen.insert(key.clone()) {
                        return Err(A::Error::custom("duplicate manifest key"));
                    }
                    match key.as_str() {
                        "dependencies" | "devDependencies" => {
                            if let Some(v) = a.next_value::<Dependencies>()?.0 {
                                if version.replace(v).is_some() {
                                    return Err(A::Error::custom("ambiguous Express dependency"));
                                }
                            }
                        }
                        "peerDependencies" | "optionalDependencies" => {
                            if a.next_value::<Dependencies>()?.0.is_some() {
                                return Err(A::Error::custom(
                                    "unsupported Express dependency authority",
                                ));
                            }
                        }
                        "type" => {
                            mode = match a.next_value::<String>()?.as_str() {
                                "commonjs" => ExpressMode::CommonJs,
                                "module" => ExpressMode::Module,
                                _ => return Err(A::Error::custom("unsupported package mode")),
                            };
                        }
                        "name" => {
                            if a.next_value::<String>()? == "express" {
                                return Err(A::Error::custom(
                                    "package self-reference is not dependency authority",
                                ));
                            }
                        }
                        "workspaces" | "overrides" | "resolutions" | "pnpm" | "browser"
                        | "alias" => {
                            return Err(A::Error::custom(
                                "unsupported package resolution authority",
                            ));
                        }
                        _ => {
                            a.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                if !version.as_deref().is_some_and(exact_version) {
                    return Err(A::Error::custom(
                        "Express requires one exact version triple",
                    ));
                }
                Ok(Manifest(mode))
            }
        }
        d.deserialize_map(Object)
    }
}

fn exact_version(s: &str) -> bool {
    let mut parts = s.split('.');
    (0..3).all(|_| {
        parts.next().is_some_and(|p| {
            !p.is_empty()
                && (p == "0" || !p.starts_with('0'))
                && p.bytes().all(|c| c.is_ascii_digit())
                && p.parse::<u32>().is_ok()
        })
    }) && parts.next().is_none()
}

pub(crate) fn manifest_mode(bytes: &[u8]) -> Option<ExpressMode> {
    serde_json::from_slice::<Manifest>(bytes).ok().map(|m| m.0)
}

pub(crate) fn root_source(path: &str, language: &str) -> bool {
    !path.contains('/')
        && !path.ends_with(".d.ts")
        && matches!(
            (path.rsplit_once('.').map(|(_, ext)| ext), language),
            (Some("js"), "javascript") | (Some("ts"), "typescript")
        )
}

/// This source-only TypeScript profile cannot certify alternate compiler
/// resolution. Observe only the two fixed names, never their JSON bodies.
pub(crate) fn typescript_configs(dir: &Dir) -> Option<[Observation; 2]> {
    let stamps = ["tsconfig.json", "jsconfig.json"]
        .map(|name| held_names::observe(dir, name, Kind::ExpressConfig));
    stamps
        .iter()
        .all(|s| s.state == State::Missing)
        .then_some(stamps)
}

/// The ordinary graph already has raw extraction facts. Add only a fully
/// qualified declaration, with an existing local handler when one was named.
/// No changes to raw references, cache facts, or unrelated framework nodes.
pub(crate) fn publish(
    f: &mut GraphFile,
    src: &str,
    mode: ExpressMode,
    revision: &mut Sha256,
) -> Result<Option<Vec<Edge>>> {
    if !root_source(&f.path, &f.language) || src.len() > 1024 * 1024 {
        return Ok(None);
    }
    let file_id = format!("file:{}", f.path);
    if f.nodes.iter().filter(|n| n.kind == "file").count() != 1
        || f.nodes.iter().filter(|n| n.id == file_id).count() != 1
        || !f.nodes.iter().any(|n| {
            n.kind == "file" && n.id == file_id && n.file_path == f.path && n.scip_symbol.is_none()
        })
    {
        return Ok(None);
    }
    let Ok(sites) = qualified_express(f, src, mode) else {
        return Ok(None);
    };
    if sites.is_empty() {
        return Ok(None);
    }
    let mut ids: BTreeSet<_> = f.nodes.iter().map(|n| n.id.clone()).collect();
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for site in sites {
        if !ids.insert(site.route.id.clone()) {
            return Ok(None);
        }
        if let Some(handler) = site.handler {
            let mut candidates = f.nodes.iter().filter(|n| {
                n.kind == "function" && n.name == handler.name && n.file_path == f.path
            });
            let Some(target) = candidates.next() else {
                return Ok(None);
            };
            if candidates.next().is_some()
                || f.nodes.iter().filter(|n| n.id == target.id).count() != 1
                || target.scip_symbol.is_some()
                || target.start_line != handler.declaration_line
                || target.start_column != handler.declaration_column
            {
                return Ok(None);
            }
            edges.push(Edge {
                source: site.route.id.clone(),
                target: target.id.clone(),
                kind: "references".into(),
                line: Some(handler.line),
                column: Some(handler.column),
                provenance: "heuristic".into(),
                metadata: serde_json::json!({"framework":"express","basis":"local-root-factory","role":"declared-handler"}),
            });
        }
        nodes.push(site.route);
    }
    // Proof loss can change the derived graph while the source hashes stay the
    // same. Frame only the portable actual plan, never the transient inode.
    crate::frame(revision, b"express-root-declarations-v1");
    crate::frame(revision, &serde_json::to_vec(&(&nodes, &edges))?);
    f.nodes.extend(nodes);
    Ok(Some(edges))
}
