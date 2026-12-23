use super::*;
pub(super) fn ruby(
    g: &GraphFile,
    s: &str,
    root: Node,
    spans: &Spans,
    shadow: &mut bool,
) -> Option<Unit> {
    if !s.contains("require_relative") {
        return None;
    }
    walk(root, |n| {
        if matches!(n.kind(), "method" | "singleton_method")
            && n.child_by_field_name("name")
                .is_some_and(|id| text(s, id) == "require_relative")
        {
            *shadow = true
        }
        // Both keyword forms permit symbols, operator method names and in the
        // case of undef, multiple names without a named field.
        if matches!(n.kind(), "alias" | "undef") && text(s, n).contains("require_relative") {
            *shadow = true;
        }
        if n.kind() == "call"
            && n.child_by_field_name("method").is_some_and(|id| {
                matches!(
                    text(s, id),
                    "define_method"
                        | "define_singleton_method"
                        | "alias_method"
                        | "undef_method"
                        | "remove_method"
                )
            })
            && text(s, n).contains("require_relative")
        {
            *shadow = true
        }
    });
    let mut u = Unit::default();
    // Require a direct top-level call before arbitrary executable statements.
    for n in kids(root) {
        if n.kind() != "call"
            || n.child_by_field_name("receiver").is_some()
            || n.child_by_field_name("block").is_some()
            || n.child_by_field_name("method")
                .is_none_or(|id| text(s, id) != "require_relative")
        {
            break;
        }
        let arg = only(n.child_by_field_name("arguments")?)?;
        let body = only(arg).filter(|v| v.kind() == "string_content")?;
        let value = text(s, body);
        let raw = text(s, arg);
        if arg.kind() != "string"
            || !['\'', '"']
                .iter()
                .any(|q| raw.strip_prefix(*q).and_then(|r| r.strip_suffix(*q)) == Some(value))
        {
            return None;
        }
        let mut dest = local(&g.path, value)?;
        if !dest.ends_with(".rb") {
            if dest.rsplit('/').next()?.contains('.') {
                return None;
            }
            dest.push_str(".rb")
        }
        let (l, c) = spans.pos(n);
        u.import_sites.push((dest, l, c));
    }
    (!u.import_sites.is_empty()).then_some(u)
}
pub(super) fn pascal(g: &GraphFile, s: &str, root: Node, spans: &Spans) -> Option<Unit> {
    let unit = only(root).filter(|n| n.kind() == "unit")?;
    let declared = only(kids(unit).find(|n| n.kind() == "moduleName")?)?;
    let stem = g.path.rsplit('/').next()?.strip_suffix(".pas")?;
    if !ident(stem) || !text(s, declared).eq_ignore_ascii_case(stem) {
        return None;
    }
    let mut d = None;
    let mut unique = true;
    walk(root, |n| {
        if n.kind() == "pp" {
            let raw = text(s, n);
            if !matches!(n.parent(),Some(p) if p==unit)
                || !raw.eq_ignore_ascii_case("{$R *.dfm}")
                || d.is_some()
            {
                unique = false
            } else {
                d = Some(spans.pos(n));
            }
        }
    });
    let (l, c) = d.filter(|_| unique)?;
    Some(Unit {
        import_sites: vec![(format!("{}.dfm", g.path.strip_suffix(".pas")?), l, c)],
        ..Default::default()
    })
}
