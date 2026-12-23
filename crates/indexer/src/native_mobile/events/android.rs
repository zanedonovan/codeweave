use super::*;
const BRIDGE: &str = "com.facebook.react.bridge.";
const PKG: &str = "com.facebook.react.ReactPackage";
const DEV: &str = "com.facebook.react.modules.core.DeviceEventManagerModule";
fn package<'a>(root: Node<'_>, src: &'a str) -> Option<&'a str> {
    let mut ps = kids(root).filter(|n| n.kind() == "package_declaration");
    let p = only(ps.next()?)?;
    let n = t(p, src);
    (ps.next().is_none() && n.split('.').all(ident)).then_some(n)
}
pub(super) fn named_import(raw: &str, want: &str, im: &BTreeSet<&str>) -> bool {
    raw == want
        || want.rsplit_once('.').is_some_and(|(_, last)| {
            raw == last
                && im.contains(want)
                && !im
                    .iter()
                    .any(|a| *a != want && a.rsplit('.').next() == Some(last))
        })
}
fn public_instance(n: Node<'_>) -> bool {
    find(n, "modifiers").is_some_and(|m| {
        let mods = (0..m.child_count())
            .filter_map(|i| m.child(i))
            .collect::<Vec<_>>();
        mods.iter().any(|n| n.kind() == "public")
            && !mods
                .iter()
                .any(|n| matches!(n.kind(), "static" | "abstract"))
    })
}
fn full_type(raw: &str, pkg: &str, im: &BTreeSet<&str>) -> Option<String> {
    if raw.contains('.') {
        return raw.split('.').all(ident).then(|| raw.to_owned());
    }
    if !ident(raw) {
        return None;
    }
    let mut q = im.iter().filter(|v| v.rsplit('.').next() == Some(raw));
    let one = q.next().map(|x| (*x).to_owned());
    if q.next().is_some() {
        None
    } else {
        Some(one.unwrap_or_else(|| format!("{pkg}.{raw}")))
    }
}
/// A narrow source factory witness, not proof this package was installed in a
/// host application. Unsupported autolinkers/factories simply don't bind.
pub(in super::super) fn providers(u: &mut Unit, root: Node<'_>, src: &str, im: &BTreeSet<&str>) {
    let Some(pkg) = package(root, src) else {
        return;
    };
    if kids(root)
        .filter(|n| n.kind() == "import_declaration")
        .any(|n| t(n, src).contains('*'))
    {
        return;
    }
    for c in kids(root).filter(|c| c.kind() == "class_declaration") {
        let Some(interface) = f(c, "interfaces").and_then(only).and_then(only) else {
            continue;
        };
        if !named_import(t(interface, src), PKG, im) {
            continue;
        }
        let Some(body) = f(c, "body") else { continue };
        // A nested type may shadow the constructed module; a field named
        // Collections may masquerade as the static factory receiver.
        if f(c, "superclass").is_some()
            || f(c, "type_parameters").is_some()
            || kids(body)
                .any(|n| !matches!(n.kind(), "method_declaration" | "constructor_declaration"))
        {
            continue;
        }
        let methods: Vec<_> = kids(body)
            .filter(|m| {
                m.kind() == "method_declaration"
                    && f(*m, "name").is_some_and(|v| t(v, src) == "createNativeModules")
            })
            .collect();
        let [m] = methods.as_slice() else { continue };
        if !public_instance(*m) || f(*m, "type_parameters").is_some() {
            continue;
        }
        let Some(pt) = f(*m, "parameters").and_then(only) else {
            continue;
        };
        let Some(name) = f(pt, "name") else { continue };
        if matches!(t(name, src), "Collections" | "java") {
            continue;
        }
        if !f(pt, "type").is_some_and(|n| {
            named_import(t(n, src), &format!("{BRIDGE}ReactApplicationContext"), im)
        }) {
            continue;
        }
        let Some(rt) = f(*m, "type").filter(|v| v.kind() == "generic_type") else {
            continue;
        };
        let ts = kids(rt).collect::<Vec<_>>();
        let [list, args] = ts.as_slice() else {
            continue;
        };
        if !named_import(t(*list, src), "java.util.List", im)
            || !only(*args)
                .is_some_and(|n| named_import(t(n, src), &format!("{BRIDGE}NativeModule"), im))
        {
            continue;
        }
        let Some(ret) = f(*m, "body")
            .and_then(only)
            .filter(|n| n.kind() == "return_statement")
            .and_then(only)
        else {
            continue;
        };
        if ret.kind() != "method_invocation"
            || !f(ret, "name").is_some_and(|n| t(n, src) == "singletonList")
            || !f(ret, "object")
                .is_some_and(|n| named_import(t(n, src), "java.util.Collections", im))
        {
            continue;
        }
        let Some(new) = f(ret, "arguments")
            .and_then(only)
            .filter(|v| v.kind() == "object_creation_expression")
        else {
            continue;
        };
        if !f(new, "arguments")
            .and_then(only)
            .is_some_and(|n| n.kind() == "identifier" && t(n, src) == t(name, src))
            || find(new, "class_body").is_some()
        {
            continue;
        }
        if let Some(key) = f(new, "type").and_then(|n| full_type(t(n, src), pkg, im)) {
            u.events.packages.push(key);
        }
    }
}
/// Recognize only the actual SDK receiver chain as the sole statement of this
/// source method. A random object with a method called emit is not evidence.
pub(in super::super) fn sender(
    u: &mut Unit,
    src: &str,
    root: Node<'_>,
    class: Node<'_>,
    m: Node<'_>,
    row: &Row,
    module: &str,
    im: &BTreeSet<&str>,
) {
    let Some(pkg) = package(root, src) else {
        return;
    };
    if f(class, "type_parameters").is_some()
        || f(m, "type_parameters").is_some()
        || f(class, "body").is_some_and(|b| {
            kids(b).any(|v| {
                matches!(
                    v.kind(),
                    "class_declaration"
                        | "interface_declaration"
                        | "enum_declaration"
                        | "record_declaration"
                        | "annotation_type_declaration"
                )
            })
        })
    {
        return;
    }
    let Some(classname) = f(class, "name") else {
        return;
    };
    if f(class, "body").is_some_and(|b| {
        kids(b).any(|x| f(x, "name").is_some_and(|n| t(n, src) == "getReactApplicationContext"))
    }) {
        return;
    }
    let Some(call) = f(m, "body")
        .and_then(only)
        .filter(|v| v.kind() == "expression_statement")
        .and_then(only)
    else {
        return;
    };
    if let Some((event, helper)) = super::forwarder::inspect(class, m, call, src, im) {
        u.events.sends.push(Send {
            module: module.into(),
            platform: "android",
            owner: row.id.clone(),
            registration: Some(format!("{pkg}.{}", t(classname, src))),
            event,
            site: at(call, src),
            forwarder: Some(helper),
        });
        return;
    }
    if !named_call(call, src, "emit") {
        return;
    }
    let Some(js) = f(call, "object").filter(|v| named_call(*v, src, "getJSModule")) else {
        return;
    };
    let Some(ctx) = f(js, "object").filter(|v| named_call(*v, src, "getReactApplicationContext"))
    else {
        return;
    };
    if f(ctx, "object").is_some() || !f(ctx, "arguments").is_some_and(|a| kids(a).next().is_none())
    {
        return;
    }
    let Some(lit) = f(js, "arguments")
        .and_then(only)
        .filter(|v| v.kind() == "class_literal")
        .and_then(only)
    else {
        return;
    };
    if !t(lit, src)
        .strip_suffix(".RCTDeviceEventEmitter")
        .is_some_and(|v| named_import(v, DEV, im))
    {
        return;
    }
    let Some(args) = f(call, "arguments") else {
        return;
    };
    let args = kids(args).collect::<Vec<_>>();
    let [key, _] = args.as_slice() else { return };
    let Some(event) = string(*key, src).filter(|_| key.kind() == "string_literal") else {
        return;
    };
    u.events.sends.push(Send {
        module: module.into(),
        platform: "android",
        owner: row.id.clone(),
        registration: Some(format!("{pkg}.{}", t(classname, src))),
        event,
        site: at(call, src),
        forwarder: None,
    });
}
fn named_call(n: Node<'_>, s: &str, name: &str) -> bool {
    n.kind() == "method_invocation" && f(n, "name").is_some_and(|v| t(v, s) == name)
}
