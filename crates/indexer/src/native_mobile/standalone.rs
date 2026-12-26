//! Candidate syntax only. A single supplied file cannot demonstrate installed native targets.
use super::*;
use crate::route_candidates::Candidates;
use anyhow::{ensure, Result};
pub(crate) fn inspect(framework: &str, path: &str, src: &str) -> Result<Candidates> {
    let mut out = Candidates::default();
    let Some(lang) = cg_extract::detect_language(path, src) else {
        return Ok(out);
    };
    let expo = framework == "expo" && matches!(lang, "swift" | "kotlin");
    let fabric =
        framework == "fabric" && matches!(lang, "tsx" | "typescript" | "javascript" | "jsx");
    if !expo && !fabric {
        return Ok(out);
    }
    let g = cg_extract::extract(path, src, lang)?;
    let mut u = Unit::default();
    if expo {
        expo::scan_inner(&mut u, &g, src, true);
    } else {
        js::scan_inner(&mut u, &g, src, true);
    }
    ensure!(u.specs.len() <= 1024, "too many mobile declarations");
    for mut n in u.specs {
        n.metadata = serde_json::json!({"scope":"syntaxCandidate","framework":framework,"registrationVerified":false});
        out.nodes.push(n);
    }
    Ok(out)
}
pub(super) fn props(
    u: &mut Unit,
    g: &GraphFile,
    src: &str,
    root: Node,
    call: Node,
    component: &str,
) {
    let Some(args) = f(call, "type_arguments") else {
        return;
    };
    let mut a = kids(args);
    let Some(id) = a.next().filter(|x| x.kind() == "type_identifier") else {
        return;
    };
    if a.next().is_some() {
        return;
    }
    let mut ifs = kids(root)
        .map(|d| {
            if d.kind() == "export_statement" {
                f(d, "declaration").unwrap_or(d)
            } else {
                d
            }
        })
        .filter(|d| {
            d.kind() == "interface_declaration"
                && f(*d, "name").is_some_and(|x| t(x, src) == t(id, src))
        });
    let Some(iface) = ifs.next() else { return };
    if ifs.next().is_some() {
        return;
    }
    let Some(body) = f(iface, "body") else { return };
    let mut props = BTreeMap::new();
    for x in kids(body) {
        let Some(k) = f(x, "name")
            .filter(|p| x.kind() == "property_signature" && p.kind() == "property_identifier")
        else {
            continue;
        };
        let name = t(k, src);
        let (l, c) = at(k, src);
        if props
            .insert(
                name,
                syntax_node(
                    g,
                    "property",
                    name,
                    l,
                    c,
                    &format!("{component}.{name}"),
                    "fabric-property-syntax",
                ),
            )
            .is_some()
        {
            return;
        }
    }
    u.specs.extend(props.into_values());
}
pub(crate) fn rn_signal(path: &str, src: &str) -> bool {
    if path.rsplit('/').next() == Some("package.json") {
        return serde_json::from_str::<serde_json::Value>(src)
            .ok()
            .is_some_and(|v| manifest::registry_dep(&v, "react-native", true));
    }
    let Some(lang) = cg_extract::detect_language(path, src) else {
        return false;
    };
    if lang == "objc" {
        return legacy::registered_macro(src);
    }
    if matches!(lang, "typescript" | "tsx" | "javascript" | "jsx") {
        let Some(tree) = parse(lang, src).filter(|t| !t.root_node().has_error()) else {
            return false;
        };
        let Some(m) = Module::parse(lang, src) else {
            return false;
        };
        return kids(tree.root_node())
            .filter(|v| v.kind() == "import_statement")
            .any(|n| {
                let mut q = vec![n];
                while let Some(c) = q.pop() {
                    q.extend(kids(c));
                    if c.kind() == "identifier"
                        && js::origin(&m, t(c, src), "react-native", "TurboModuleRegistry")
                    {
                        return true;
                    }
                }
                false
            });
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn mobile_signal_requires_actual_declaration_not_a_comment_body_or_forged_package() {
        use crate::route_candidates::react_native_source_signal as sig;
        for (f, s, expected) in [
            (
                "i.m",
                "@implementation Pay\nRCT_EXPORT_MODULE(RCTPay)\n@end",
                true,
            ),
            (
                "i.m",
                "@implementation Pay\n-(void)x {RCT_EXPORT_MODULE(X);}\n@end",
                false,
            ),
            (
                "i.mm",
                "// RCT_EXPORT_MODULE()\n@implementation Pay\n@end",
                false,
            ),
            ("i.m", "@implementation Pay\nRCT_EXPORT_MODULE()", false),
            (
                "package.json",
                r#"{"peerDependencies":{"react-native":"^0.73"}}"#,
                true,
            ),
            (
                "package.json",
                r#"{"dependencies":{"react-native":"npm:other@1.2.3"}}"#,
                false,
            ),
            (
                "package.json",
                r#"{"dependencies":{"react-native":"0.73.0"},"peerDependencies":{"react-native":"1.0.0"}}"#,
                false,
            ),
            (
                "x.ts",
                "import { TurboModuleRegistry as R } from 'react-native';",
                true,
            ),
            (
                "x.ts",
                "import { TurboModuleRegistry as R } from 'another-lib';",
                false,
            ),
        ] {
            assert_eq!(sig(f, s).unwrap(), expected, "{s}")
        }
    }
}
