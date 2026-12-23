use super::super::legacy::Tok;
use super::*;
fn literal(n: Node<'_>, s: &str) -> Option<String> {
    let v = t(n, s).strip_prefix("@\"")?.strip_suffix('"')?;
    (n.kind() == "string_literal" && ident(v)).then(|| v.into())
}
fn method_name<'a>(m: Node<'_>, s: &'a str) -> Option<&'a str> {
    if m.child(0)?.kind() != "-" || kids(m).any(|x| x.kind() == "method_parameter") {
        return None;
    }
    let mut names = kids(m).filter(|v| v.kind() == "identifier");
    let n = names.next()?;
    names.next().is_none().then(|| t(n, s))
}
fn stmt<'a>(m: Node<'a>, kind: &str) -> Option<Node<'a>> {
    find(m, "compound_statement")
        .and_then(only)
        .filter(|v| v.kind() == kind)
        .and_then(only)
}
pub(in super::super) fn scan(
    u: &mut Unit,
    g: &GraphFile,
    s: &str,
    tokens: &[Tok<'_>],
    class: &str,
    module: &str,
    registration: std::ops::Range<usize>,
    impl_start: usize,
) {
    // Decode the original grammar's ordinary method/message AST after masking
    // only the export directive already recognized as a top-level module macro.
    // The correction does not change any byte offset or remove conditionals.
    let mut bytes = s.as_bytes().to_owned();
    for b in &mut bytes[registration] {
        if !matches!(*b, b'\r' | b'\n') {
            *b = b' '
        }
    }
    let Some(control) = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|v| parse("objc", v))
        .filter(|t| !t.root_node().has_error())
    else {
        return;
    };
    let root = control.root_node();
    let includes_sdk = kids(root)
        .filter(|n| n.kind() == "preproc_include")
        .any(|n| {
            n.child(0).is_some_and(|v| t(v, s) == "#import")
                && f(n, "path").is_some_and(|v| t(v, s) == "<React/RCTEventEmitter.h>")
        });
    if !includes_sdk {
        return;
    }
    let interfaces: Vec<_> = kids(root)
        .filter(|n| {
            n.kind() == "class_interface"
                && find(*n, "identifier").is_some_and(|v| t(v, s) == class)
        })
        .collect();
    let [iface] = interfaces.as_slice() else {
        return;
    };
    if !f(*iface, "superclass").is_some_and(|v| t(v, s) == "RCTEventEmitter") {
        return;
    }
    // Category/dynamic overriding or a same-named fake SDK class is out of scope.
    if kids(root).any(|n| {
        matches!(n.kind(), "class_interface" | "class_implementation")
            && (find(n, "identifier").is_some_and(|v| t(v, s) == "RCTEventEmitter")
                || (0..n.child_count()).any(|i| n.child(i).is_some_and(|k| k.kind() == "(")))
    }) {
        return;
    }
    if tokens
        .iter()
        .any(|k| k.s == "sendEventWithName" && k.at < impl_start)
    {
        return;
    }
    let implementations: Vec<_> = kids(root)
        .filter(|n| {
            n.kind() == "class_implementation"
                && find(*n, "identifier").is_some_and(|v| t(v, s) == class)
        })
        .collect();
    let [imp] = implementations.as_slice() else {
        return;
    };
    if imp.start_byte() != impl_start {
        return;
    }
    let methods = kids(*imp)
        .filter(|n| n.kind() == "implementation_definition")
        .flat_map(kids)
        .filter(|n| n.kind() == "method_definition")
        .collect::<Vec<_>>();
    if methods
        .iter()
        .any(|m| kids(*m).any(|n| n.kind() == "identifier" && t(n, s) == "sendEventWithName"))
    {
        return;
    }
    let supported = methods
        .iter()
        .filter(|m| method_name(**m, s) == Some("supportedEvents"))
        .collect::<Vec<_>>();
    let [sup] = supported.as_slice() else { return };
    let Some(array) = stmt(**sup, "return_statement").filter(|n| n.kind() == "array_literal")
    else {
        return;
    };
    let Some(names) = kids(array)
        .map(|v| literal(v, s))
        .collect::<Option<BTreeSet<String>>>()
    else {
        return;
    };
    for m in methods {
        let Some(name) = method_name(m, s) else {
            continue;
        };
        let Some(msg) =
            stmt(m, "expression_statement").filter(|v| v.kind() == "message_expression")
        else {
            continue;
        };
        let Some(r) = f(msg, "receiver").filter(|r| r.kind() == "identifier" && t(*r, s) == "self")
        else {
            continue;
        };
        let children = kids(msg).collect::<Vec<_>>();
        let [recv, first, arg, second, _] = children.as_slice() else {
            continue;
        };
        if *recv != r || t(*first, s) != "sendEventWithName" || t(*second, s) != "body" {
            continue;
        }
        let Some(event) = literal(*arg, s).filter(|k| names.contains(k)) else {
            continue;
        };
        let Some(row) = symbol(
            g,
            "method",
            name,
            m.start_position().row as u32 + 1,
            m.end_position().row as u32 + 1,
        ) else {
            continue;
        };
        u.events.sends.push(Send {
            owner: row.id.clone(),
            module: module.into(),
            platform: "ios",
            registration: None,
            forwarder: None,
            event,
            site: at(msg, s),
        });
    }
}
