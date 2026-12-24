//! Original two-part call coordinates and ordinary arity. Not a type checker.
use super::{kids, name, text};
use std::collections::BTreeSet;
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Arity {
    pub inner: usize,
    pub outer: usize,
}
const MAX_ARGS: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DeclaredArity {
    Fixed(usize),
    GoVariadic { min: usize },
}
impl DeclaredArity {
    pub(super) fn accepts(self, observed: usize) -> bool {
        observed <= MAX_ARGS
            && match self {
                Self::Fixed(count) => observed == count,
                Self::GoVariadic { min } => observed >= min,
            }
    }
}

/// Only a final single named variadic parameter with a simple element type.
/// The preceding ordinary named parameters count individually, including
/// grouped names. This certifies a count, not parameter type compatibility.
fn go_variadic(ps: Node, src: &str) -> Option<DeclaredArity> {
    if ps.has_error() {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut min = 0usize;
    let mut params = kids(ps).peekable();
    while let Some(p) = params.next() {
        let tail = p.kind() == "variadic_parameter_declaration";
        if !tail && p.kind() != "parameter_declaration" {
            return None;
        }
        let ty = p.child_by_field_name("type")?;
        let mut count = 0usize;
        for i in 0..p.child_count() {
            if p.field_name_for_child(i as u32) != Some("name") {
                continue;
            }
            let id = p.child(i)?;
            if id.kind() != "identifier" || id.is_missing() {
                return None;
            }
            let id = text(id, src);
            if id != "_" && !names.insert(id) {
                return None;
            }
            count = count.checked_add(1)?;
            if count > MAX_ARGS {
                return None;
            }
        }
        if count == 0 || ty.is_missing() {
            return None;
        }
        if tail {
            return (params.peek().is_none()
                && count == 1
                && ty.kind() == "type_identifier"
                && min.checked_add(1)? <= MAX_ARGS)
                .then_some(DeclaredArity::GoVariadic { min });
        }
        min = min.checked_add(count)?;
        if min >= MAX_ARGS {
            return None;
        }
    }
    None
}

/// Count declared parameter positions, including one declaration with several
/// Go names. Keep the existing fixed proof; only Go has a bounded new tail.
pub(super) fn declared(n: Node, src: &str, go: bool, member: bool) -> Option<DeclaredArity> {
    if n.child_by_field_name("type_parameters").is_some() {
        return None;
    }
    let ps = n.child_by_field_name("parameters")?;
    if go && kids(ps).any(|p| p.kind() == "variadic_parameter_declaration") {
        return go_variadic(ps, src);
    }
    let mut count = 0usize;
    let mut receiver = false;
    for (i, p) in kids(ps).enumerate() {
        if go {
            if p.kind() != "parameter_declaration" || p.child_by_field_name("type").is_none() {
                return None;
            }
            let names = (0..p.child_count())
                .filter(|&j| p.field_name_for_child(j as u32) == Some("name"))
                .count();
            count = count.checked_add(names.max(1))?;
        } else if p.kind() == "self_parameter" && member && i == 0 {
            receiver = true;
        } else if p.kind() == "parameter"
            && p.child_by_field_name("pattern")
                .is_some_and(|x| x.kind() != "self")
            && p.child_by_field_name("type").is_some()
        {
            count += 1;
        } else {
            return None;
        }
        if count > MAX_ARGS {
            return None;
        }
    }
    (go || member == receiver).then_some(DeclaredArity::Fixed(count))
}

/// A Go direct function-valued argument can be a tuple expansion. Without a
/// checked expression result, the syntactic count does not prove its arity.
fn ordinary_args(n: Node, go: bool) -> Option<usize> {
    let mut count = 0;
    for arg in kids(n.child_by_field_name("arguments")?) {
        if matches!(
            arg.kind(),
            "attribute_item" | "variadic_argument" | "macro_invocation"
        ) {
            return None;
        }
        if go {
            let mut a = arg;
            while a.kind() == "parenthesized_expression" {
                let mut k = kids(a);
                a = k.next()?;
                if k.next().is_some() {
                    return None;
                }
            }
            if a.kind() == "call_expression" {
                return None;
            }
        }
        count += 1;
        if count > MAX_ARGS {
            return None;
        }
    }
    Some(count)
}

pub(super) fn call(n: Node, s: &str, go: bool) -> Option<((u32, u32, String), Arity)> {
    if n.kind() != "call_expression" || n.child_by_field_name("type_arguments").is_some() {
        return None;
    }
    let sel = n.child_by_field_name("function")?;
    if sel.kind()
        != if go {
            "selector_expression"
        } else {
            "field_expression"
        }
    {
        return None;
    }
    let inner = sel.child_by_field_name(if go { "operand" } else { "value" })?;
    if inner.kind() != "call_expression" || inner.child_by_field_name("type_arguments").is_some() {
        return None;
    }
    let head = inner.child_by_field_name("function")?;
    let member = name(sel, "field", s)?;
    let factory = if go {
        if head.kind() != "identifier" || !super::super::resolution::ident(text(head, s)) {
            return None;
        }
        text(head, s).to_owned()
    } else {
        if head.kind() != "scoped_identifier" {
            return None;
        }
        let ty = head.child_by_field_name("path")?;
        if !matches!(ty.kind(), "identifier" | "type_identifier")
            || !super::super::resolution::ident(text(ty, s))
        {
            return None;
        }
        format!("{}::{}", text(ty, s), name(head, "name", s)?)
    };
    let point = n.start_position();
    let offset = n.start_byte();
    Some((
        (
            point.row as u32 + 1,
            s[offset - point.column..offset].encode_utf16().count() as u32,
            format!("{factory}().{member}"),
        ),
        Arity {
            inner: ordinary_args(inner, go)?,
            outer: ordinary_args(n, go)?,
        },
    ))
}

/// Bound this proof to declarations not transformed by conditional or arbitrary
/// attributes. Retain all declaration names separately as veto candidates.
fn benign_attr(n: Node, s: &str) -> bool {
    let Some(a) = kids(n).find(|c| c.kind() == "attribute") else {
        return false;
    };
    kids(a).next().is_some_and(|key| {
        key.kind() == "identifier"
            && matches!(
                text(key, s),
                "derive"
                    | "allow"
                    | "warn"
                    | "deny"
                    | "forbid"
                    | "doc"
                    | "inline"
                    | "test"
                    | "must_use"
                    | "repr"
                    | "cold"
            )
    })
}
pub(super) fn rust_file_unproved(root: Node, s: &str) -> bool {
    kids(root).any(|a| a.kind() == "inner_attribute_item" && !benign_attr(a, s))
}
/// A default import identifier comes from the actual package declaration, not
/// its final path segment. Admit only explicit aliases and the small known
/// standard-library set; dot imports or C cannot prove a local name.
pub(super) fn go_unknown_import(root: Node, s: &str) -> bool {
    let mut stack: Vec<_> = kids(root)
        .filter(|n| n.kind() == "import_declaration")
        .collect();
    while let Some(n) = stack.pop() {
        if n.kind() == "import_spec" {
            let path = n
                .child_by_field_name("path")
                .map(|x| text(x, s).trim_matches(['"', '`']))
                .unwrap_or("");
            if path == "C" || path.is_empty() {
                return true;
            }
            if let Some(alias) = n.child_by_field_name("name") {
                if text(alias, s) == "." {
                    return true;
                }
            } else if !matches!(
                path,
                "database/sql"
                    | "net/http"
                    | "fmt"
                    | "context"
                    | "errors"
                    | "sync"
                    | "time"
                    | "os"
                    | "io"
                    | "strings"
                    | "bytes"
                    | "math"
                    | "sort"
                    | "encoding/json"
                    | "strconv"
                    | "reflect"
                    | "log"
            ) {
                return true;
            }
        } else {
            stack.extend(kids(n));
        }
    }
    false
}
pub(super) fn rust_unproved(n: Node, s: &str) -> bool {
    let mut cur = Some(n);
    while let Some(x) = cur {
        let mut prev = x.prev_named_sibling();
        while let Some(a) = prev {
            if !a.is_extra() {
                if a.kind() != "attribute_item" {
                    break;
                }
                if !benign_attr(a, s) {
                    return true;
                }
            }
            prev = a.prev_named_sibling();
        }
        cur = x.parent();
    }
    false
}
pub(super) fn go_unproved(path: &str, s: &str) -> bool {
    let base = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .strip_suffix(".go")
        .unwrap_or("");
    let suffix = base.rsplit_once('_').map(|(_, x)| x);
    base.is_empty()
        || base.starts_with(['.', '_'])
        || suffix.is_some_and(|part| {
            matches!(
                part,
                "test"
                    | "aix"
                    | "android"
                    | "darwin"
                    | "dragonfly"
                    | "freebsd"
                    | "illumos"
                    | "ios"
                    | "js"
                    | "linux"
                    | "netbsd"
                    | "openbsd"
                    | "plan9"
                    | "solaris"
                    | "wasip1"
                    | "windows"
                    | "386"
                    | "amd64"
                    | "arm"
                    | "arm64"
                    | "loong64"
                    | "mips"
                    | "mipsle"
                    | "mips64"
                    | "mips64le"
                    | "ppc64"
                    | "ppc64le"
                    | "riscv64"
                    | "s390x"
                    | "wasm"
            )
        })
        || s.lines()
            .take_while(|line| !line.trim_start().starts_with("package "))
            .any(|l| {
                l.trim_start().starts_with("//go:build") || l.trim_start().starts_with("// +build")
            })
}
