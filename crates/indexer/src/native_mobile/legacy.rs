use super::*;
const BRIDGE: &str = "com.facebook.react.bridge.";
fn is_imported(raw: &str, want: &str, imports: &BTreeSet<&str>) -> bool {
    raw == format!("{BRIDGE}{want}")
        || (raw == want && imports.contains(format!("{BRIDGE}{want}").as_str()))
}
pub(super) fn java(u: &mut Unit, g: &GraphFile, src: &str) {
    let Some(tree) = parse("java", src).filter(|x| !x.root_node().has_error()) else {
        return;
    };
    let root = tree.root_node();
    let mut imports = BTreeSet::new();
    for i in kids(root).filter(|n| n.kind() == "import_declaration") {
        let Some(path) = kids(i).next().filter(|v| v.kind() == "scoped_identifier") else {
            continue;
        };
        if kids(i).count() == 1 {
            imports.insert(t(path, src));
        }
    }
    kotlin_legacy::java_witnesses(u, root, src, &imports);
    if kids(root)
        .filter(|n| {
            matches!(
                n.kind(),
                "class_declaration" | "interface_declaration" | "annotation_type_declaration"
            )
        })
        .any(|n| {
            f(n, "name")
                .is_some_and(|p| matches!(t(p, src), "ReactMethod" | "ReactContextBaseJavaModule"))
        })
    {
        return;
    }
    events::android::providers(u, root, src, &imports);
    for class in kids(root).filter(|n| n.kind() == "class_declaration") {
        let Some(base) = f(class, "superclass").and_then(|b| kids(b).next()) else {
            continue;
        };
        if !is_imported(t(base, src), "ReactContextBaseJavaModule", &imports) {
            continue;
        }
        let Some(body) = f(class, "body") else {
            continue;
        };
        let methods = kids(body)
            .filter(|p| p.kind() == "method_declaration")
            .collect::<Vec<_>>();
        let names = methods
            .iter()
            .filter(|p| f(**p, "name").is_some_and(|q| t(q, src) == "getName"))
            .collect::<Vec<_>>();
        let [get] = names.as_slice() else { continue };
        let Some(modifiers) = find(**get, "modifiers") else {
            continue;
        };
        let mods = (0..modifiers.child_count())
            .filter_map(|i| modifiers.child(i))
            .collect::<Vec<_>>();
        if !mods.iter().any(|a| a.kind() == "public")
            || mods
                .iter()
                .any(|a| matches!(a.kind(), "static" | "abstract"))
            || !f(**get, "type").is_some_and(|n| matches!(t(n, src), "String" | "java.lang.String"))
        {
            continue;
        }
        if !f(**get, "parameters").is_some_and(|v| kids(v).next().is_none()) {
            continue;
        }
        let Some(b) = f(**get, "body") else { continue };
        let stmts = kids(b).collect::<Vec<_>>();
        let [ret] = stmts.as_slice() else { continue };
        if ret.kind() != "return_statement" {
            continue;
        }
        let Some(module) = kids(*ret)
            .next()
            .filter(|p| p.kind() == "string_literal")
            .and_then(|s| string(s, src))
        else {
            continue;
        };
        let Some(classname) = f(class, "name") else {
            continue;
        };
        let Some(owner) = symbol(
            g,
            "class",
            t(classname, src),
            class.start_position().row as u32 + 1,
            class.end_position().row as u32 + 1,
        ) else {
            continue;
        };
        u.owners
            .insert((Family::Legacy, module.clone(), "android", owner.id.clone()));
        for m in methods {
            let Some(mods) = find(m, "modifiers") else {
                continue;
            };
            let attrs = (0..mods.child_count())
                .filter_map(|i| mods.child(i))
                .collect::<Vec<_>>();
            if !attrs.iter().any(|a| a.kind() == "public")
                || attrs
                    .iter()
                    .any(|a| matches!(a.kind(), "static" | "abstract"))
            {
                continue;
            }
            if !attrs
                .iter()
                .filter(|v| matches!(v.kind(), "annotation" | "marker_annotation"))
                .any(|a| {
                    f(*a, "name").is_some_and(|k| is_imported(t(k, src), "ReactMethod", &imports))
                })
            {
                continue;
            }
            let Some(name) = f(m, "name").map(|v| t(v, src)) else {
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
            if src.contains("RCTDeviceEventEmitter") {
                events::android::sender(u, src, root, class, m, row, &module, &imports);
            }
            u.defs.push(Def {
                owner: owner.id.clone(),
                module: module.clone(),
                method: name.into(),
                platform: "android",
                family: Family::Legacy,
                row: row.clone(),
                existing: true,
            });
        }
    }
}
// The Objective-C grammar represents RN declaration macros as ERROR/macro nodes.
// Tokenize only top-level implementation directives, not method bodies; never run CPP.
#[derive(Clone, Copy)]
pub(super) struct Tok<'a> {
    pub(super) s: &'a str,
    pub(super) at: usize,
}
fn toks(s: &str) -> Option<Vec<Tok<'_>>> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let a = i;
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i..].starts_with(b"//") {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1
            }
            continue;
        }
        if b[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < b.len() && !b[i..].starts_with(b"*/") {
                i += 1
            }
            if i + 1 >= b.len() {
                return None;
            }
            i += 2;
            continue;
        }
        if !s.is_char_boundary(i) {
            return None;
        }
        if b[i] == b'#' {
            while i < b.len() && b[i] != b'\n' {
                i += 1
            }
        } else if matches!(b[i], b'\'' | b'"') {
            let q = b[i];
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == q {
                    break;
                }
                i += 1
            }
            if i >= b.len() {
                return None;
            }
            i += 1;
        } else if b[i].is_ascii_alphanumeric() || b[i] == b'_' {
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1
            }
        } else {
            i += s[i..].chars().next()?.len_utf8()
        }
        out.push(Tok { s: &s[a..i], at: a });
    }
    Some(out)
}
fn close(a: &[Tok<'_>], idx: usize, open: &str, shut: &str) -> Option<usize> {
    if a.get(idx)?.s != open {
        return None;
    }
    let mut depth = 1;
    for (i, x) in a.iter().enumerate().skip(idx + 1) {
        if x.s == open {
            depth += 1
        }
        if x.s == shut {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}
fn interface_views(u: &mut Unit, g: &GraphFile, s: &str, tokens: &[Tok<'_>]) {
    let mut declared = BTreeMap::<&str, Vec<u32>>::new();
    for x in tokens.windows(5).filter(|x| {
        x[0].s == "@" && x[1].s == "interface" && x[3].s == ":" && x[4].s == "RCTViewComponentView"
    }) {
        declared
            .entry(x[2].s)
            .or_default()
            .push(at_byte(s, x[0].at).0);
    }
    for x in tokens
        .windows(3)
        .filter(|x| x[0].s == "@" && x[1].s == "implementation")
    {
        let Some([at_decl]) = declared.get(x[2].s).map(Vec::as_slice) else {
            continue;
        };
        let at_impl = at_byte(s, x[0].at).0;
        // The native extractor frequently collapses same-file @interface and
        // @implementation to its single class row. Both source anchors must exist.
        let mut rows = g.nodes.iter().filter(|n| {
            n.kind == "class"
                && n.name == x[2].s
                && (n.start_line == *at_decl || n.start_line == at_impl)
        });
        if let Some(row) = rows.next() {
            if rows.next().is_none() {
                u.native_views.push(row.clone());
            }
        }
    }
}
pub(super) fn objc(u: &mut Unit, g: &GraphFile, src: &str) {
    let Some(tokens) = toks(src) else { return };
    let mut sdk = false;
    let mut fabric = false;
    for tok in tokens.iter().filter(|t| t.s.starts_with('#')) {
        let Some((directive, path)) = tok.s[1..].trim().split_once(char::is_whitespace) else {
            return;
        };
        match directive {
            "include" | "import" => {
                let raw = path.trim();
                let Some(header) = raw
                    .strip_prefix('<')
                    .and_then(|v| v.strip_suffix('>'))
                    .or_else(|| raw.strip_prefix('"')?.strip_suffix('"'))
                else {
                    return;
                };
                sdk |= header == "React/RCTBridgeModule.h";
                fabric |= header == "React/RCTViewComponentView.h";
            }
            _ => return,
        }
    }
    if fabric {
        interface_views(u, g, src, &tokens)
    }
    if !sdk && !src.contains("RCT_EXPORT_METHOD") {
        return;
    }
    let candidate_control = if sdk {
        None
    } else {
        let Some(locations) = sites::objc_locations(src, &tokens) else {
            return;
        };
        let Some(tree) = parse("objc", src) else {
            return;
        };
        Some((tree, locations))
    };
    // A single export directive is the only byte-aligned Objective-C control
    // we certify. Bound the number of whole-file reparses to one per file.
    let verify_event = src.contains("sendEventWithName")
        && tokens
            .iter()
            .filter(|v| v.s == "RCT_EXPORT_MODULE")
            .take(2)
            .count()
            == 1;
    let mut i = 0;
    while i + 2 < tokens.len() {
        if tokens[i].s != "@" || tokens[i + 1].s != "implementation" {
            i += 1;
            continue;
        }
        let class = tokens[i + 2].s;
        let start = tokens[i].at;
        i += 3;
        if !ident(class) || tokens.get(i).is_some_and(|v| v.s == "(") {
            continue;
        }
        let mut module = vec![];
        let mut registration = None;
        let mut methods = vec![];
        let mut ended = false;
        while i < tokens.len() {
            if tokens[i].s == "@" && tokens.get(i + 1).is_some_and(|t| t.s == "end") {
                ended = true;
                i += 2;
                break;
            }
            if tokens[i].s == "{" {
                let Some(j) = close(&tokens, i, "{", "}") else {
                    return;
                };
                i = j + 1;
                continue;
            }
            if tokens[i].s == "(" || tokens[i].s == "[" {
                let open = tokens[i].s;
                let Some(j) = close(&tokens, i, open, if open == "(" { ")" } else { "]" }) else {
                    return;
                };
                i = j + 1;
                continue;
            }
            let macro_ = tokens[i].s;
            let macro_at = tokens[i].at;
            if !matches!(
                macro_,
                "RCT_EXPORT_MODULE" | "RCT_EXPORT_METHOD" | "RCT_REMAP_METHOD"
            ) {
                i += 1;
                continue;
            }

            let Some(end) = close(&tokens, i + 1, "(", ")") else {
                return;
            };
            let args = &tokens[i + 2..end];
            i = end + 1;
            if macro_ == "RCT_EXPORT_MODULE" {
                let value = if args.is_empty() {
                    Some(class)
                } else if args.len() == 1 {
                    ident(args[0].s).then_some(args[0].s)
                } else {
                    None
                };
                registration = Some(macro_at..tokens[end].at + tokens[end].s.len());
                let raw = value;
                let value = value
                    .map(|v| {
                        v.strip_prefix("RK")
                            .or_else(|| v.strip_prefix("RCT"))
                            .unwrap_or(v)
                    })
                    .filter(|v| ident(v));
                if raw != value {
                    if let Some(s) = value {
                        u.prefix_modules.insert(s.to_owned());
                    }
                }
                module.push(value);
                continue;
            }
            let Some(first) = args.first().filter(|v| ident(v.s)) else {
                continue;
            };
            if macro_ == "RCT_REMAP_METHOD"
                && (!args.get(1).is_some_and(|v| v.s == ",")
                    || !args.get(2).is_some_and(|v| ident(v.s)))
            {
                continue;
            }
            if tokens.get(i).is_some_and(|v| v.s == "{") {
                // Candidate syntax only: a literal no-arg selector or one
                // unambiguous typed argument, no nested expression/alias.
                let simple = macro_ == "RCT_EXPORT_METHOD"
                    && (args.len() == 1
                        || matches!(args,
                    [_,colon,open,ty,close,arg] if colon.s==":" && open.s=="(" && ident(ty.s)
                        && close.s==")" && ident(arg.s)));
                methods.push((first.s, first.at, macro_at, simple));
            }
        }
        let [Some(module)] = module.as_slice() else {
            continue;
        };
        if !ended {
            continue;
        }
        let l = if let Some((_, loc)) = &candidate_control {
            if let Some((l, _)) = loc.get(&start) {
                *l
            } else {
                continue;
            }
        } else {
            at_byte(src, start).0
        };
        let owner = g
            .nodes
            .iter()
            .find(|r| r.kind == "class" && r.name == class && r.start_line == l)
            .or_else(|| g.nodes.iter().find(|r| r.kind == "file"));
        let Some(owner) = owner else { continue };
        if !sdk {
            if methods.len() > sites::MAX_SITES_PER_OWNER {
                continue;
            }
            let Some((tree, loc)) = candidate_control.as_ref() else {
                continue;
            };
            let mut occurrences = BTreeMap::<&str, usize>::new();
            for &(name, ..) in &methods {
                *occurrences.entry(name).or_default() += 1;
            }
            for &(name, byte, mac, simple) in &methods {
                if owner.kind == "class"
                    && simple
                    && occurrences.get(name) == Some(&1)
                    && sites::objc_anchor(tree, src, class, start, mac, byte, name)
                {
                    if let Some(&position) = loc.get(&byte) {
                        u.sites.push(sites::Site::new(
                            g,
                            owner,
                            Family::Legacy,
                            name,
                            position,
                            "RCT_EXPORT_METHOD",
                        ));
                    }
                }
            }
            continue;
        }
        u.owners.insert((
            Family::Legacy,
            (*module).into(),
            "ios",
            format!("{class}:{start}"),
        ));
        if verify_event {
            if let Some(range) = registration {
                events::ios::scan(u, g, src, &tokens, class, module, range, start);
            }
        }
        for (name, byte, _, _) in methods {
            let (l, col) = at_byte(src, byte);
            let row = node(
                g,
                "method",
                name,
                l,
                col,
                &format!("{module}.{name}"),
                "rn-export",
            );
            u.defs.push(Def {
                owner: owner.id.clone(),
                module: (*module).into(),
                method: name.into(),
                platform: "ios",
                family: Family::Legacy,
                row,
                existing: false,
            });
        }
    }
}

/// Spelling evidence only, not a certificate that the macro expands or that a module is loaded.
pub(super) fn registered_macro(s: &str) -> bool {
    let Some(ts) = toks(s) else { return false };
    if ts.iter().any(|v| {
        v.s.starts_with('#') && !v.s.starts_with("#import ") && !v.s.starts_with("#include ")
    }) {
        return false;
    }
    let mut i = 0;
    while i + 2 < ts.len() {
        if ts[i].s != "@" || ts[i + 1].s != "implementation" || !ident(ts[i + 2].s) {
            i += 1;
            continue;
        }
        i += 3;
        let mut found = false;
        while i < ts.len() {
            if ts[i].s == "@" && ts.get(i + 1).is_some_and(|v| v.s == "end") {
                if found {
                    return true;
                }
                i += 2;
                break;
            }
            if ts[i].s == "RCT_EXPORT_MODULE" {
                let Some(j) = close(&ts, i + 1, "(", ")") else {
                    return false;
                };
                found |= j == i + 2 || j == i + 3 && ident(ts[i + 2].s);
                i = j + 1;
                continue;
            }
            let closing = match ts[i].s {
                "{" => Some("}"),
                "(" => Some(")"),
                "[" => Some("]"),
                _ => None,
            };
            if let Some(end) = closing {
                let Some(j) = close(&ts, i, ts[i].s, end) else {
                    return false;
                };
                i = j + 1
            } else {
                i += 1
            }
        }
    }
    false
}
