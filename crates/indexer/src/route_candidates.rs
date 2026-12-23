//! Inspect an explicitly selected framework's **syntax**, without loading a
//! project, resolving symbols, or promoting fragments to the published graph.
use anyhow::{bail, ensure, Result};
use cg_core::{Node, Reference};
use serde::Serialize;

mod astro;
mod constructor;
mod constructor_members;
mod go;
mod manifest;
pub(crate) use manifest::probe_declaration;
pub mod drupal;
pub(crate) mod rest;
mod web;
pub use go::declares_goframe;
pub(crate) use manifest::{declared_frameworks, DeclaredFramework};
pub(crate) fn local_bindings(f: &mut cg_core::GraphFile, src: &str) -> Vec<cg_core::Edge> {
    match f.language.as_str() {
        "python" => constructor::edges(f, src),
        "go" => go::bound(f, src),
        "typescript" | "tsx" | "javascript" | "jsx" if src.contains("@nestjs/common") => {
            web::nest_bound(f, src)
        }
        _ => vec![],
    }
}
mod python;
pub(crate) use astro::AstroPages;

#[derive(Default, Serialize)]
pub struct Candidates {
    pub nodes: Vec<Node>,
    pub references: Vec<Reference>,
}

const MAX_SITES: usize = 1024;

/// Relative, forward-slash paths identify source only. No path is ever opened.
pub fn inspect(framework: &str, path: &str, source: &str) -> Result<Candidates> {
    ensure!(
        source.len() <= 1024 * 1024,
        "route inspection exceeds 1 MiB source budget"
    );
    ensure!(valid_path(path), "invalid repository-relative source path");
    let mut result = Candidates::default();
    match framework {
        "expo" | "fabric" => {
            return crate::native_mobile::standalone::inspect(framework, path, source)
        }
        "drupal" => drupal::inspect(path, source, &mut result)?,
        "django" | "flask" | "fastapi" => {
            if cg_extract::detect_language(path, source) == Some("python") {
                python::inspect(framework, path, source, &mut result)?;
            }
        }
        "go" | "goframe" if path.ends_with(".go") => {
            go::inspect(framework, path, source, &mut result)?
        }
        "go" | "goframe" => (),
        "express" | "nestjs" | "react" => web::inspect(framework, path, source, &mut result)?,
        "spring" | "rust" | "laravel" | "rails" | "aspnet" => {
            rest::inspect(framework, path, source, &mut result)?
        }
        "play" if cg_extract::is_play_routes(path) => {
            let g = cg_extract::extract(path, source, "yaml")?;
            for mut n in g.nodes.into_iter().filter(|n| n.kind == "route") {
                ensure!(result.nodes.len() < MAX_SITES, "too many route candidates");
                n.metadata = metadata("play");
                result.nodes.push(n);
            }
            let ids: std::collections::BTreeSet<_> =
                result.nodes.iter().map(|n| n.id.as_str()).collect();
            result.references.extend(
                g.references
                    .into_iter()
                    .filter(|r| ids.contains(r.from_node_id.as_str())),
            );
        }
        "play" => (),
        "astro" => {
            if let Some((_, name)) = astro::convention(path) {
                result.nodes.push(astro::node(path, name));
            }
        }
        _ => bail!("unsupported route convention"),
    }
    Ok(result)
}
fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 4096
        && !path
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':'))
        && path.split('/').all(|c| !matches!(c, "" | "." | ".."))
}
fn metadata(framework: &str) -> serde_json::Value {
    serde_json::json!({"framework":framework,"scope":"syntaxCandidate","registrationVerified":false})
}

/// Recognize source or manifest spelling, never registration or runtime reachability.
pub fn react_native_source_signal(path: &str, source: &str) -> Result<bool> {
    ensure!(
        valid_path(path) && source.len() <= 1024 * 1024,
        "invalid mobile input path or size"
    );
    Ok(crate::native_mobile::standalone::rn_signal(path, source))
}
