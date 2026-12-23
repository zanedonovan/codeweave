//! One observed private Android helper only. No global method lookup or inferred execution.
use super::*;
const BRIDGE: &str = "com.facebook.react.bridge.";
const DEV: &str = "com.facebook.react.modules.core.DeviceEventManagerModule";
fn one_call(n: Node<'_>) -> Option<Node<'_>> {
    let stmt = f(n, "body").and_then(only)?;
    (stmt.kind() == "expression_statement")
        .then(|| only(stmt))
        .flatten()
        .filter(|n| n.kind() == "method_invocation")
}
fn method(n: Node<'_>, src: &str, name: &str) -> bool {
    n.kind() == "method_invocation" && f(n, "name").is_some_and(|x| t(x, src) == name)
}
fn direct(n: Node<'_>, src: &str) -> bool {
    f(n, "object").is_none_or(|o| o.kind() == "this" && t(o, src) == "this")
}
fn args(n: Node<'_>) -> Option<Vec<Node<'_>>> {
    Some(kids(f(n, "arguments")?).collect())
}
fn exact(v: &str, name: &str, im: &BTreeSet<&str>) -> bool {
    super::android::named_import(v, name, im)
}
fn value_parameter(caller: Node<'_>, node: Node<'_>, src: &str, im: &BTreeSet<&str>) -> bool {
    if node.kind() == "null_literal" {
        return true;
    }
    if node.kind() != "identifier" {
        return false;
    }
    let Some(ps) = f(caller, "parameters") else {
        return false;
    };
    kids(ps).any(|p| {
        f(p, "name").is_some_and(|n| t(n, src) == t(node, src))
            && f(p, "type").is_some_and(|ty| {
                let v = t(ty, src);
                v == "java.lang.String" || exact(v, "com.facebook.react.bridge.ReadableMap", im)
            })
    })
}
pub(super) fn inspect(
    class: Node<'_>,
    caller: Node<'_>,
    call: Node<'_>,
    src: &str,
    im: &BTreeSet<&str>,
) -> Option<(String, (u32, u32))> {
    if !direct(call, src) || !method(call, src, "sendEvent") || im.iter().any(|s| s.ends_with(".*"))
    {
        return None;
    }
    let a = args(call)?;
    let [get, key, payload] = a.as_slice() else {
        return None;
    };
    if !method(*get, src, "getReactApplicationContext")
        || !direct(*get, src)
        || !args(*get)?.is_empty()
        || key.kind() != "string_literal"
        || !value_parameter(caller, *payload, src, im)
    {
        return None;
    }
    let event = string(*key, src)?;
    let methods: Vec<_> = kids(f(class, "body")?)
        .filter(|m| {
            m.kind() == "method_declaration"
                && f(*m, "name").is_some_and(|n| t(n, src) == "sendEvent")
        })
        .collect();
    let [m] = methods.as_slice() else { return None };
    let mods = find(*m, "modifiers")?;
    if t(mods, src) != "private"
        || f(*m, "type_parameters").is_some()
        || t(f(*m, "type")?, src) != "void"
        || f(*m, "throws").is_some()
    {
        return None;
    }
    let ps = kids(f(*m, "parameters")?).collect::<Vec<_>>();
    let [p, q, r] = ps.as_slice() else {
        return None;
    };
    let ty = |n| f(n, "type").map(|v| t(v, src));
    let nm = |n| f(n, "name").map(|v| t(v, src));
    let ctx = nm(*p)?;
    let key = nm(*q)?;
    let val = nm(*r)?;
    if !exact(ty(*p)?, &format!("{BRIDGE}ReactContext"), im)
        || ty(*q) != (Some("java.lang.String"))
        || ty(*r) != Some("java.lang.Object")
        || ctx == key
        || ctx == val
        || key == val
    {
        return None;
    }
    let emit = one_call(*m)?;
    let js = f(emit, "object")?;
    let recv = f(js, "object")?;
    if !method(emit, src, "emit")
        || !method(js, src, "getJSModule")
        || recv.kind() != "identifier"
        || t(recv, src) != ctx
    {
        return None;
    }
    let a = args(js)?;
    let [class_lit] = a.as_slice() else {
        return None;
    };
    let lit = only(*class_lit)?;
    if class_lit.kind() != "class_literal"
        || !exact(t(lit, src).strip_suffix(".RCTDeviceEventEmitter")?, DEV, im)
    {
        return None;
    }
    let a = args(emit)?;
    let [k, v] = a.as_slice() else { return None };
    if k.kind() != "identifier"
        || v.kind() != "identifier"
        || t(*k, src) != key
        || t(*v, src) != val
    {
        return None;
    }
    Some((event, at(emit, src)))
}
