// MIT, adapted from cloudspannerecosystem/spannercg (Copyright 2026 Google LLC).
//! Nix and Terraform tree-sitter visitors and their shared graph emitter.
mod nix;
mod terraform;

use crate::{buffers::EmitOut, syntax::*, textutil};


pub(super) fn extract(path: &str, source: &str, language: &str) -> Result<EmitOut, String> {
    extract_mode(path, source, language, false)
}

pub(super) fn extract_mode(path: &str, source: &str, language: &str, canonical: bool) -> Result<EmitOut, String> {
    let tree=parse_tree(source,language)?;
    let root = tree.root_node();
    if root.has_error() {
        return Err("parse tree contains syntax errors; no graph produced".into());
    }
    let mut ctx = Context::new(path, source);
    match language {
        "nix" => nix::visit(root, &mut ctx),
        "terraform" => terraform::visit(root, &mut ctx, canonical),
        _ => return Err("unsupported IaC language".into()),
    }
    Ok(ctx.finish())
}
