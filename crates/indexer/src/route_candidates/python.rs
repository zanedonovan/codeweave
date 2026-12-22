//! Top-level Python grammar, deliberately not a recursive text scanner.
use super::{metadata, Candidates, MAX_SITES};
use anyhow::{ensure, Context, Result};
use cg_core::{Node, Reference};
use tree_sitter::{Node as Ast, Parser};

fn kids(n: Ast<'_>) -> impl Iterator<Item = Ast<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i))
        .filter(|n| !n.is_extra())
}
fn txt<'s>(n: Ast<'_>, s: &'s str) -> &'s str {
    &s[n.byte_range()]
}
fn word<'s>(n: Ast<'_>, s: &'s str) -> Option<&'s str> {
    (n.kind() == "identifier").then(|| txt(n, s))
}
fn final_word(n: Ast<'_>) -> Option<Ast<'_>> {
    let mut p = n;
    while p.kind() == "attribute" {
        p = p.child_by_field_name("object")?;
    }
    if p.kind() != "identifier" {
        return None;
    }
    if n.kind() == "identifier" {
        Some(n)
    } else {
        n.child_by_field_name("attribute")
    }
}
fn pos(s: &str, n: Ast<'_>, end: bool) -> (u32, u32) {
    let (b, p) = if end {
        (n.end_byte(), n.end_position())
    } else {
        (n.start_byte(), n.start_position())
    };
    (
        p.row as u32 + 1,
        s[b - p.column..b].encode_utf16().count() as u32,
    )
}
struct Reader<'a> {
    framework: &'a str,
    path: &'a str,
    src: &'a str,
    out: &'a mut Candidates,
}
impl Reader<'_> {
    fn site(
        &mut self,
        n: Ast<'_>,
        label: String,
        reference: (&str, &str, Ast<'_>),
        methods: &[String],
    ) -> Result<()> {
        ensure!(
            self.out.nodes.len() < MAX_SITES,
            "too many route candidates"
        );
        ensure!(
            reference.0.len() <= 1024,
            "route reference spelling exceeds 1024 bytes"
        );
        let (l, c) = pos(self.src, n, false);
        let (el, ec) = pos(self.src, n, true);
        let (rl, rc) = pos(self.src, reference.2, false);
        let id = cg_kernel::node_id(
            self.path,
            "route",
            &format!("{}:{c}:{label}", self.framework),
            l,
        );
        let mut meta = metadata(self.framework);
        if !methods.is_empty() {
            meta["methods"] = serde_json::json!(methods);
        }
        self.out.nodes.push(Node {
            id: id.clone(),
            kind: "route".into(),
            name: label.clone(),
            qualified_name: format!("{}::route:{label}", self.path),
            file_path: self.path.into(),
            language: "python".into(),
            start_line: l,
            start_column: c,
            end_line: el,
            end_column: ec,
            metadata: meta,
            ..Node::default()
        });
        self.out.references.push(Reference {
            from_node_id: id,
            reference_name: reference.0.into(),
            reference_kind: reference.1.into(),
            line: rl,
            column: rc,
            ..Reference::default()
        });
        Ok(())
    }
    fn decorator(&mut self, deco: Ast<'_>, handler: Ast<'_>) -> Result<()> {
        let Some(call) = kids(deco).next().filter(|c| c.kind() == "call") else {
            return Ok(());
        };
        let Some(f) = call
            .child_by_field_name("function")
            .filter(|c| c.kind() == "attribute")
        else {
            return Ok(());
        };
        if final_word(f).is_none() {
            return Ok(());
        }
        let (Some(method), Some(args)) = (
            f.child_by_field_name("attribute"),
            call.child_by_field_name("arguments"),
        ) else {
            return Ok(());
        };
        if let Some((methods, path)) = crate::web_routes::fragment_decorator(
            self.framework,
            txt(method, self.src),
            args,
            self.src,
        ) {
            self.site(
                deco,
                format!(
                    "{} {}",
                    methods[0],
                    if path.is_empty() { "/" } else { path }
                ),
                (txt(handler, self.src), "references", handler),
                &methods,
            )?;
        }
        Ok(())
    }
    fn resource(&mut self, call: Ast<'_>) -> Result<()> {
        let Some(f) = call
            .child_by_field_name("function")
            .filter(|f| f.kind() == "attribute")
        else {
            return Ok(());
        };
        if !final_word(f)
            .is_some_and(|n| matches!(txt(n, self.src), "add_resource" | "add_org_resource"))
        {
            return Ok(());
        }
        let Some(args) = call.child_by_field_name("arguments") else {
            return Ok(());
        };
        let mut args = kids(args);
        let Some(target) = args.next().and_then(final_word) else {
            return Ok(());
        };
        let mut paths = Vec::new();
        for arg in args {
            if arg.kind() == "keyword_argument" {
                continue;
            }
            let Some(path) =
                crate::django_urls::py_string(arg, self.src).filter(|p| p.starts_with('/'))
            else {
                return Ok(());
            };
            paths.push((arg, path));
        }
        for (marker, path) in paths {
            self.site(
                marker,
                format!("ANY {path}"),
                (txt(target, self.src), "references", target),
                &[],
            )?;
        }
        Ok(())
    }
    fn django_list(&mut self, assign: Ast<'_>) -> Result<()> {
        if !assign
            .child_by_field_name("left")
            .is_some_and(|n| word(n, self.src) == Some("urlpatterns"))
        {
            return Ok(());
        }
        let Some(list) = assign
            .child_by_field_name("right")
            .filter(|n| matches!(n.kind(), "list" | "tuple"))
        else {
            return Ok(());
        };
        for call in kids(list).filter(|n| n.kind() == "call") {
            if !call
                .child_by_field_name("function")
                .and_then(final_word)
                .is_some_and(|n| matches!(txt(n, self.src), "path" | "re_path" | "url"))
            {
                continue;
            }
            let Some(args) = call.child_by_field_name("arguments") else {
                continue;
            };
            let mut items = kids(args);
            let Some(path) = items
                .next()
                .and_then(|n| crate::django_urls::py_string(n, self.src))
            else {
                continue;
            };
            let Some(target) = items.next() else { continue };
            if items.any(|i| i.kind() != "keyword_argument") {
                continue;
            }
            let reference = if target.kind() == "call" {
                let Some(f) = target.child_by_field_name("function") else {
                    continue;
                };
                let Some(args) = target.child_by_field_name("arguments") else {
                    continue;
                };
                let Some(last) = final_word(f) else { continue };
                match txt(last, self.src) {
                    "as_view" if kids(args).next().is_none() => f
                        .child_by_field_name("object")
                        .and_then(final_word)
                        .map(|t| (txt(t, self.src), "references", t)),
                    "include" => {
                        let mut items = kids(args);
                        let t = items.next();
                        t.filter(|_| items.next().is_none()).and_then(|t| {
                            crate::django_urls::py_string(t, self.src)
                                .filter(|s| s.split('.').all(crate::resolution::ident))
                                .map(|name| (name, "imports", t))
                        })
                    }
                    _ => None,
                }
            } else {
                final_word(target).map(|t| (txt(t, self.src), "references", t))
            };
            if let Some(r) = reference {
                self.site(call, path.into(), r, &[])?;
            }
        }
        Ok(())
    }
}
pub(super) fn inspect(framework: &str, path: &str, s: &str, out: &mut Candidates) -> Result<()> {
    if framework == "django" && path.rsplit('/').next() != Some("urls.py") {
        return Ok(());
    }
    let mut parser = Parser::new();
    parser.set_language(&cg_kernel::grammar_for("python").context("missing Python grammar")?)?;
    let tree = parser.parse(s, None).context("incomplete Python parse")?;
    if tree.root_node().has_error() {
        return Ok(());
    }
    let mut r = Reader {
        framework,
        path,
        src: s,
        out,
    };
    for top in kids(tree.root_node()) {
        if framework == "django" {
            if let Some(n) = kids(top)
                .next()
                .filter(|n| top.kind() == "expression_statement" && n.kind() == "assignment")
            {
                r.django_list(n)?
            }
        } else if top.kind() == "decorated_definition" {
            let Some(h) = top
                .child_by_field_name("definition")
                .filter(|d| d.kind() == "function_definition")
                .and_then(|d| d.child_by_field_name("name"))
            else {
                continue;
            };
            for d in kids(top).filter(|n| n.kind() == "decorator") {
                r.decorator(d, h)?;
            }
        } else if framework == "flask" && top.kind() == "expression_statement" {
            if let Some(c) = kids(top).next().filter(|c| c.kind() == "call") {
                r.resource(c)?;
            }
        }
    }
    Ok(())
}
