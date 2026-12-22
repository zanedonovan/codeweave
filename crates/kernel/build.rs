// Copyright 2026 Google LLC
// MIT, see LICENSE. Modified for offline, source-verified builds.
use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::read::MultiGzDecoder;
use sha2::{Digest, Sha256};
use std::env;
use std::error::Error;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Cargo runs this under its own package workspace. Chunks contain no code to
/// execute: reconstitute exactly the bytes from the attributed source tree.
fn materialize(
    grammar: &str,
    count: usize,
    expected_len: u64,
    digest: &str,
    out: &Path,
) -> Result<PathBuf, Box<dyn Error>> {
    let source = Path::new("third_party/grammars").join(grammar);
    let mut compressed = Vec::new();
    for part in 0..count {
        let path = source.join(format!("packed/{part:03}.gz.b64"));
        let b64 = fs::read_to_string(path)?;
        STANDARD.decode_vec(b64.trim(), &mut compressed)?;
    }
    let mut data = Vec::new();
    MultiGzDecoder::new(compressed.as_slice())
        .take(expected_len + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 != expected_len || format!("{:x}", Sha256::digest(&data)) != digest {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{grammar}: source integrity check failed"),
        )
        .into());
    }
    let path = out.join(format!("{grammar}-parser.c"));
    fs::write(&path, data)?;
    Ok(path)
}
fn main() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("Cargo OUT_DIR missing")?);
    let manifest = include_str!("packaging/GRAMMARS.tsv");
    println!("cargo:rerun-if-changed=packaging/GRAMMARS.tsv");
    for line in manifest.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, size, hash, count] = fields.as_slice() else {
            return Err("invalid grammar manifest".into());
        };
        let base = Path::new("third_party/grammars").join(name);
        let parser = materialize(name, count.parse()?, size.parse()?, hash, &out)?;
        let mut build = cc::Build::new();
        build
            .include(&base)
            .file(parser);
        let scanner=base.join("scanner.c");
        if scanner.is_file(){build.file(scanner); }
        build
            .flag_if_supported("-Wno-unused-parameter")
            .flag_if_supported("-Wno-unused-but-set-variable")
            .flag_if_supported("-Wno-unused-function")
            .flag_if_supported("-Wno-unused-value")
            .flag_if_supported("-Wno-trigraphs")
            .flag_if_supported("-utf-8");
        build.compile(&format!("tree-sitter-{name}"));
        println!("cargo:rerun-if-changed={}", base.display());
    }
    Ok(())
}
