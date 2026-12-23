//! Explicit caller-owned input inspection. Projects wire fields, never embedded source.
use super::{descriptor, load};
use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::io::{self, Write};
use std::path::PathBuf;
pub fn parse_scip_descriptor(s: &str) -> Option<Value> {
    let (name, shape) = descriptor::full(s).or_else(|| descriptor::parsed(s))?;
    Some(json!({"name":name,"shape":shape}))
}
pub fn inspect_scip_documents(paths: &[PathBuf]) -> Result<Value> {
    ensure!(paths.len() <= 16, "inspection input limit exceeded");
    let docs = load(paths)?;
    ensure!(docs.len() <= 64, "inspection document limit exceeded");
    let mut remaining = 4096usize;
    let mut bytes = 1048576usize;
    let mut out = Vec::new();
    for (_, d) in docs {
        let mut occ = Vec::new();
        let mut symbols = Vec::new();
        let mut charge = |s: &str| -> Result<()> {
            ensure!(
                remaining > 0 && bytes >= s.len(),
                "inspection output limit exceeded"
            );
            remaining -= 1;
            bytes -= s.len();
            Ok(())
        };
        for o in d.occurrences {
            charge(&o.symbol)?;
            let (line, start, endline, end) = o
                .span()
                .ok_or_else(|| anyhow::anyhow!("missing occurrence range"))?;
            ensure!(
                line >= 0 && start >= 0 && end >= 0 && (line, start) <= (endline, end),
                "invalid occurrence range"
            );
            occ.push(json!({"line":line,"symbol":o.symbol,"roles":o.roles}));
        }
        for s in d.symbols {
            charge(&s.symbol)?;
            let mut rs = Vec::new();
            for r in s.relations {
                charge(&r.symbol)?;
                rs.push(json!({"symbol":r.symbol,"isImplementation":r.implementation}));
            }
            symbols.push(json!({"symbol":s.symbol,"relationships":rs}));
        }
        out.push(json!({"relativePath":d.path,"occurrences":occ,"symbols":symbols}));
    }
    let output = Value::Array(out);
    struct Count(usize);
    impl Write for Count {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.0 = self
                .0
                .checked_sub(data.len())
                .ok_or_else(|| io::Error::other("serialized inspection exceeds 1 MiB"))?;
            Ok(data.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(Count(1024 * 1024), &output)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{Document, Index, Occurrence};
    use prost::Message;
    use std::fs;

    fn artifact(path: &std::path::Path, symbol: &str, range: Vec<i32>, text: &str) {
        let doc = Document {
            path: "src/mod.ts".into(),
            text: text.into(),
            occurrences: vec![Occurrence {
                range,
                symbol: symbol.into(),
                roles: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        fs::write(path, Index { docs: vec![doc] }.encode_to_vec()).unwrap();
    }
    #[test]
    fn caller_owned_projection_excludes_source_and_rejects_conflicting_corpora() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("one.scip");
        let b = tmp.path().join("two.scip");
        artifact(&a, "example", vec![3, 5, 4, 1], "benign_retained_marker");
        fs::copy(&a, &b).unwrap();
        let p = inspect_scip_documents(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(
            p,
            json!([{"relativePath":"src/mod.ts","occurrences":[{"line":3,"symbol":"example","roles":1}],"symbols":[]}])
        );
        artifact(&b, "different", vec![3, 5, 4, 1], "other");
        assert!(inspect_scip_documents(&[a, b])
            .unwrap_err()
            .to_string()
            .contains("conflicting"));
    }
    #[test]
    fn malformed_wire_ranges_and_json_escaping_fail_closed() {
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("one.scip");
        for range in [vec![2, 1, -1], vec![3, 0, 1, 1], vec![1, 10, 9], vec![0, 7]] {
            artifact(&a, "example", range, "");
            assert!(inspect_scip_documents(std::slice::from_ref(&a)).is_err());
        }
        // Control characters are larger in JSON than in their original wire string.
        artifact(&a, &"\t".repeat(524_288), vec![0, 0, 2], "");
        assert!(inspect_scip_documents(std::slice::from_ref(&a))
            .unwrap_err()
            .to_string()
            .contains("serialized inspection"));
    }
}
