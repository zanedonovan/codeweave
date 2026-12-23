//! Non-service Unix fixture: wraps the actual CLI lease and checkout admission.
#[cfg(unix)]
fn main() -> anyhow::Result<()> {
    use anyhow::{bail, ensure, Context};
    use codeweave_cli::verification_file_boundaries as native;
    use serde_json::{json, Value};
    use std::collections::BTreeMap;
    use std::io::{BufRead, Write};
    use std::path::Path;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [op, root, rel] = args.as_slice() {
        ensure!(op == "existing", "unexpected operation");
        println!("{}", native::existing_file(Path::new(root), rel)?);
        return Ok(());
    }
    let [op, target] = args.as_slice() else {
        bail!("expected mode and fixture name")
    };
    if op == "append-node" {
        use cg_core::{GraphFile, Node, Snapshot, Store};
        use std::io::Read;
        let mut data = Vec::new();
        std::io::stdin().take(16385).read_to_end(&mut data)?;
        ensure!(data.len() <= 16384, "oversized node fixture");
        let node: Node = serde_json::from_slice(&data)?;
        let mut store = Store::open(target)?;
        let before = store.snapshot("suite")?;
        let revision = before.as_ref().map(|s| s.revision.clone());
        let mut s = before.unwrap_or_else(|| Snapshot {
            repo: "suite".into(),
            ..Default::default()
        });
        let file = if let Some(i) = s.files.iter().position(|f| f.path == node.file_path) {
            &mut s.files[i]
        } else {
            s.files.push(GraphFile {
                path: node.file_path.clone(),
                language: node.language.clone(),
                ..Default::default()
            });
            s.files.last_mut().expect("just pushed a file")
        };
        file.nodes.push(node);
        s.revision = (s.files.iter().map(|f| f.nodes.len()).sum::<usize>()).to_string();
        store.replace_if_revision(&s, revision.as_deref())?;
        println!("true");
        return Ok(());
    }
    if op == "batch" {
        use std::io::Read;
        let mut b = Vec::new();
        std::io::stdin().take(16385).read_to_end(&mut b)?;
        ensure!(b.len() <= 16384, "oversized batch fixture");
        let ids: Vec<String> = serde_json::from_slice(&b)?;
        let store = cg_core::Store::open_read_only(target)?;
        println!(
            "{}",
            serde_json::to_string(&store.read_view()?.nodes_by_ids("suite", &ids)?)?
        );
        return Ok(());
    }
    ensure!(op == "leases", "unexpected mode");
    let mut held = BTreeMap::new();
    println!("true");
    std::io::stdout().flush()?;
    let mut input = std::io::stdin().lock();
    let mut line = Vec::new();
    loop {
        use std::io::Read;
        line.clear();
        let size = (&mut input).take(8193).read_until(b'\n', &mut line)?;
        if size == 0 || line == b"close\n" {
            break;
        }
        ensure!(size <= 8192, "oversized fixture command");
        let v: Value = serde_json::from_slice(&line)?;
        let id = v[1].as_u64().context("missing handle")?;
        let r: anyhow::Result<()> = (|| {
            match v[0].as_str() {
                Some("hold") => {
                    ensure!(
                        held.len() < 32 && !held.contains_key(&id),
                        "invalid active handle"
                    );
                    held.insert(id, native::hold(Path::new(target))?);
                }
                Some("release") => {
                    held.remove(&id);
                }
                _ => bail!("unexpected command"),
            }
            Ok(())
        })();
        let response = match r {
            Ok(()) => json!({"ok":true}),
            Err(error) => json!({"ok":false,"error":error.to_string()}),
        };
        println!("{response}");
        std::io::stdout().flush()?;
    }
    Ok(())
}
#[cfg(not(unix))]
fn main() {
    eprintln!("Unix test fixture only");
    std::process::exit(2)
}
