//! Layout-preserving syntax normalization for dialects that share a grammar.
//! This is not a C preprocessor: no includes, macro execution or shell commands.
//! Mask syntax, never a comment or literal. Leave unrecognized forms untouched.
#[path = "cobol_format.rs"]
mod cobol_format;
#[path = "cpp_pure_virtual.rs"]
mod cpp_pure_virtual;
#[path = "cpp_decl_macros.rs"]
mod cpp_decl_macros;
#[path = "cpp_raw_literal.rs"]
mod cpp_raw_literal;
use regex::Regex;
use std::borrow::Cow;
use std::sync::OnceLock;
type Span = (usize, usize);
struct Edit {
    span: Span,
    text: Option<String>,
}

pub(super) fn prepare<'a>(path: &str, source: &'a str, language: &str) -> Cow<'a, str> {
    match language {
        "vbnet" if !source.ends_with('\n') => Cow::Owned(format!("{source}\n")),
        "cobol" => cobol_format::prepare(source),
        "csharp" => csharp(source),
        "cpp" | "c" => c_family(source, language == "cpp", path),
        _ => Cow::Borrowed(source),
    }
}
fn blank(out: &mut String, s: &str) {
    for c in s.chars() {
        if c == '\n' || c == '\r' {
            out.push(c)
        } else {
            // Column units agree with upstream JS and the code graph: UTF-16.
            for _ in 0..c.len_utf16() {
                out.push(' ');
            }
        }
    }
}
fn apply(source: &str, mut edits: Vec<Edit>) -> Cow<'_, str> {
    if edits.is_empty() {
        return Cow::Borrowed(source);
    }
    edits.sort_by_key(|e| (e.span.0, std::cmp::Reverse(e.span.1)));
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for Edit {
        span: (start, end),
        text,
    } in edits
    {
        if start < cursor || start >= end {
            continue;
        }
        out.push_str(&source[cursor..start]);
        if let Some(text) = text {
            out.push_str(&text)
        } else {
            blank(&mut out, &source[start..end]);
        }
        cursor = end;
    }
    out.push_str(&source[cursor..]);
    Cow::Owned(out)
}
fn mask(edits: &mut Vec<Edit>, span: Span) {
    edits.push(Edit { span, text: None });
}

fn csharp(source: &str) -> Cow<'_, str> {
    if !source.contains('#') {
        return Cow::Borrowed(source);
    }
    static DIRECTIVE: OnceLock<Regex> = OnceLock::new();
    let re = DIRECTIVE
        .get_or_init(|| Regex::new(r"(?m)^[ \t]*#[ \t]*(?:if|elif|else|endif)\b[^\n]*").unwrap());
    apply(
        source,
        re.find_iter(source)
            .map(|m| Edit {
                span: (m.start(), m.end()),
                text: None,
            })
            .collect(),
    )
}
#[derive(Clone, Copy)]
struct Token<'a> {
    s: &'a str,
    lo: usize,
    hi: usize,
    line: usize,
    first: bool,
    indent: bool,
    directive: bool,
}
fn tokenize(s: &str) -> Vec<Token<'_>> {
    static LEX: OnceLock<Regex> = OnceLock::new();
    let re=LEX.get_or_init(||Regex::new(r#"(?s://[^\n]*|/\*.*?(?:\*/|$)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[a-zA-Z0-9_]+|<<<|>>>|\.\.\.|\[\[|\]\]|[^\s])"#).unwrap());
    let (mut last, mut line, mut bol) = (0, 0, 0);
    let mut directive = false;
    let mut ts = vec![];
    while let Some(m) = re.find_at(s,last) {
        let hi=cpp_raw_literal::end(s,m.as_str(),m.end()).unwrap_or(m.end());
        let token=&s[m.start()..hi];
        for (off, _) in s[last..m.start()].match_indices('\n') {
            line += 1;
            bol = last + off + 1;
            // Keep a continued preprocessor directive on the next physical line.
            directive = directive
                && s[..bol - 1]
                    .trim_end_matches([' ', '\t', '\r'])
                    .ends_with('\\');
        }
        let prefix = &s[bol..m.start()];
        let first = prefix.trim_matches([' ', '\t', '\r']).is_empty();
        if first && m.as_str() == "#" {
            directive = true;
        }
        ts.push(Token {
            s: token,
            lo: m.start(),
            hi,
            line,
            first,
            indent: first && !prefix.is_empty(),
            directive,
        });
        for (off, _) in token.match_indices('\n') {
            line += 1;
            bol = m.start() + off + 1;
        }
        last = hi;
    }
    ts
}
// The upstream C view ignores short C++-only header guards. Keep directive
// lines; never assume the intended branch across nested defines/conditionals.
fn cplusplus_guard_edits(s: &str, edits: &mut Vec<Edit>) {
    if !s.contains("__cplusplus") {
        return;
    }
    static OPEN: OnceLock<Regex> = OnceLock::new();
    static END: OnceLock<Regex> = OnceLock::new();
    let open=OPEN.get_or_init(||Regex::new(r"^[ \t]*#[ \t]*(?:ifdef[ \t]+__cplusplus\b|if[ \t]+defined[ \t]*\(?[ \t]*__cplusplus[ \t]*\)?)").unwrap());
    let close = END.get_or_init(|| Regex::new(r"^[ \t]*#[ \t]*endif\b").unwrap());
    let mut offset = 0;
    let mut pending = None;
    for line in s.split_inclusive('\n') {
        if let Some((start, count)) = pending {
            if count <= 40 && close.is_match(line) {
                if offset > start {
                    mask(edits, (start, offset))
                }
                pending = None
            } else if count >= 40 || line.trim_start_matches([' ', '\t']).starts_with('#') {
                pending = None
            } else {
                pending = Some((start, count + 1))
            }
        }
        if open.is_match(line) {
            pending = Some((offset + line.len(), 0));
        }
        offset += line.len();
    }
}
fn c_family<'a>(s: &'a str, cpp: bool, path: &str) -> Cow<'a, str> {
    // Ordinary source needs no normalization. Function-like macros and shader
    // attributes may be present even without uppercase declarations.
    let ts = tokenize(s);
    let mut pairs = vec![None; ts.len()];
    let mut stack = vec![];
    for (i, t) in ts.iter().enumerate() {
        match t.s {
            "(" => stack.push(i),
            ")" => {
                if let Some(open) = stack.pop() {
                    pairs[open] = Some(i);
                    pairs[i] = Some(open);
                }
            }
            _ => (),
        }
    }
    let mut edits = vec![];
    if !cpp {
        cplusplus_guard_edits(s, &mut edits);
    } else {
        cpp_pure_virtual::edits(&ts, &pairs, &mut edits);
        cpp_decl_macros::edits(s, &ts, &pairs, &mut edits);
    }
    let metal = path.to_ascii_lowercase().ends_with(".metal");
    let cuda = path.to_ascii_lowercase().ends_with(".cu")
        || path.to_ascii_lowercase().ends_with(".cuh")
        || ts.iter().any(|t| {
            matches!(
                t.s,
                "__global__" | "__device__" | "__constant__" | "cudaStream_t"
            )
        });
    for (i, &t) in ts.iter().enumerate() {
        let text = |j: usize| ts.get(j).map_or("", |t| t.s);
        let prev = if i > 0 { text(i - 1) } else { "" };
        let next = text(i + 1);
        let close = if next == "(" { pairs[i + 1] } else { None };
        let same_end = |j: usize| ts.get(j + 1).is_none_or(|n| n.line != ts[j].line);
        if t.directive {
            if !cpp && t.s == "..." && i > 0 && ts[i - 1].hi == t.lo && ident(prev) {
                // GNU named variadics in a #define parameter list, not the body.
                let lo = s[..t.lo].rfind('\n').map_or(0, |p| p + 1);
                let before = s[lo..t.lo].trim_start();
                if before.starts_with('#')
                    && before[1..].trim_start().starts_with("define ")
                    && before
                        .split_once('(')
                        .is_some_and(|(_, params)| !params.contains(['(', ')']))
                {
                    mask(&mut edits, (t.lo, t.hi));
                }
            }
            continue;
        }
        if cpp {
            if uppercase(t.s)
                && (matches!(prev, "class" | "struct")
                    && ident(next)
                    && matches!(text(i + 2), "final" | ":" | "{")
                    || (cpp_inline(t.s)
                        || ["_API", "_EXPORT", "_ABI"]
                            .iter()
                            .any(|suffix| t.s.ends_with(suffix)))
                        && ident(next))
            {
                mask(&mut edits, (t.lo, t.hi));
                continue;
            }
            if metal && t.s == "[[" && ident(next) {
                let end = (i + 2..ts.len().min(i + 64))
                    .find(|&j| matches!(text(j), "]]" | "[" | ";" | "{" | "}"));
                if let Some(j) = end.filter(|j| text(*j) == "]]") {
                    mask(&mut edits, (t.lo, ts[j].hi));
                }
            }
            if cuda && t.s == "<<<" {
                let end = (i + 1..ts.len())
                    .take_while(|&j| ts[j].hi - t.lo <= 400 && text(j) != ";")
                    .find(|&j| text(j) == ">>>");
                if let Some(j) = end {
                    mask(&mut edits, (t.lo, ts[j].hi));
                }
            }
        }
        if cuda
            && matches!(
                t.s,
                "__global__"
                    | "__device__"
                    | "__host__"
                    | "__constant__"
                    | "__shared__"
                    | "__managed__"
                    | "__grid_constant__"
                    | "__forceinline__"
                    | "__noinline__"
                    | "__launch_bounds__"
            )
        {
            let j = if t.s == "__launch_bounds__" {
                close.unwrap_or(i)
            } else {
                i
            };
            mask(&mut edits, (t.lo, ts[j].hi));
            continue;
        }
        if t.first && uppercase(t.s) && ident(next) && ident(text(i + 2)) && text(i + 3) == "(" {
            mask(&mut edits, (t.lo, t.hi));
            continue;
        }
        if !cpp
            && (matches!(prev, "static" | "extern" | "inline")
                && matches!(
                    t.s,
                    "noinline_for_stack" | "nokprobe_inline" | "noinline" | "notrace" | "noinstr"
                )
                || t.s == "auto" && ident(next) && text(i + 2) == "="
                || c_annotation(t.s) && next != "(")
        {
            mask(&mut edits, (t.lo, t.hi));
            continue;
        }
        let Some(j) = close else { continue };
        let after = text(j + 1);
        if t.first && uppercase(t.s) && (ident(after) || matches!(after, "~" | "#"))
            || cpp && (matches!(t.s, "UMETA" | "UPARAM") || t.s.starts_with("UE_DEPRECATED"))
        {
            mask(&mut edits, (t.lo, ts[j].hi));
            continue;
        }
        if cpp || !ident(t.s) {
            continue;
        }
        if matches!(
            t.s,
            "__free"
                | "__printf"
                | "__scanf"
                | "__counted_by"
                | "__counted_by_le"
                | "__counted_by_be"
                | "__guarded_by"
                | "__pt_guarded_by"
                | "__acquires"
                | "__releases"
                | "__must_hold"
                | "__cleanup"
                | "__aligned"
                | "__section"
                | "__bpf_md_ptr"
                | "__assume_aligned"
        ) {
            let end = if t.first && after == ";" { j + 1 } else { j };
            mask(&mut edits, (t.lo, ts[end].hi));
            continue;
        }
        if uppercase(t.s)
            && i > 0
            && ts[i - 1].first
            && matches!(prev, "static" | "extern")
            && ts[j].line == t.line
        {
            if after == ";" && same_end(j + 1) {
                mask(&mut edits, (ts[i - 1].lo, ts[j + 1].hi));
                continue;
            }
            if prev == "static"
                && after == "="
                && (same_end(j + 1) || (text(j + 2) == "{" && same_end(j + 2)))
                && j >= i + 5
                && ident(text(j - 1))
                && text(j - 2) == ","
            {
                let name = ts[j - 1];
                let arg = &s[ts[i + 1].hi..ts[j - 2].lo];
                if arg
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_ \t*".contains(&c))
                {
                    let prefix = format!(
                        "static {}",
                        arg.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
                    );
                    if prefix.len() < name.lo - ts[i - 1].lo {
                        let repl = format!(
                            "{}{}{}{}",
                            prefix,
                            " ".repeat(name.lo - ts[i - 1].lo - prefix.len()),
                            name.s,
                            " ".repeat(ts[j].hi - name.hi)
                        );
                        edits.push(Edit {
                            span: (ts[i - 1].lo, ts[j].hi),
                            text: Some(repl),
                        });
                        continue;
                    }
                }
            }
        }
        if t.indent
            && t.s
                .bytes()
                .all(|c| c == b'_' || c.is_ascii_lowercase() || c.is_ascii_digit())
            && !matches!(
                t.s,
                "if" | "while" | "for" | "switch" | "return" | "do" | "else" | "sizeof"
            )
            && ts[j].line <= t.line + 5
            && (after == "{" || same_end(j) && ident(after))
        {
            mask(&mut edits, (t.lo, ts[j].hi));
            continue;
        }
        if t.s == "va_arg" {
            if let Some(comma) = (i + 2..j).find(|&k| text(k) == ",") {
                if j != comma + 2 || !ident(text(comma + 1)) {
                    mask(&mut edits, (ts[comma].lo, ts[j].lo));
                }
            }
            continue;
        }
        if matches!(
            t.s,
            "sizeof"
                | "alignof"
                | "_Alignof"
                | "typeof"
                | "__typeof__"
                | "__typeof"
                | "offsetof"
                | "_Generic"
                | "if"
                | "while"
                | "for"
                | "switch"
                | "case"
        ) || (ident(prev) || prev == "*") && prev != "return"
        {
            continue;
        }
        // Type arguments are *not* variables or qualified type-casts here.
        // Match a whole argument "struct S" or "struct S *", never a declaration.
        let mut start = i + 2;
        let mut k = start;
        while k <= j && ts[k].hi - ts[i + 1].lo <= 600 {
            if k < j && text(k) == "(" {
                if let Some(end) = pairs[k] {
                    k = end + 1;
                    continue;
                }
            }
            if k == j || text(k) == "," {
                if start + 2 <= k
                    && matches!(text(start), "struct" | "union" | "enum")
                    && ident(text(start + 1))
                    && (start + 2..k).all(|p| text(p) == "*")
                {
                    mask(&mut edits, (ts[start].lo, ts[start].hi));
                    for tok in &ts[start + 2..k] {
                        mask(&mut edits, (tok.lo, tok.hi));
                    }
                }
                start = k + 1;
            }
            k += 1;
        }
    }
    apply(s, edits)
}
fn ident(s: &str) -> bool {
    s.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn uppercase(s: &str) -> bool {
    s.len() >= 3
        && s.as_bytes()[0].is_ascii_uppercase()
        && s.bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
}
fn cpp_inline(s: &str) -> bool {
    matches!(
        s,
        "FORCEINLINE_DEBUGGABLE"
            | "FORCENOINLINE"
            | "FORCEINLINE"
            | "PUGI__FN_NO_INLINE"
            | "PUGI__FN"
            | "PUGIXML_FUNCTION"
            | "_ALWAYS_INLINE_"
            | "_FORCE_INLINE_"
            | "BOOST_FORCEINLINE"
            | "BOOST_NOINLINE"
            | "Q_INVOKABLE"
            | "Q_SCRIPTABLE"
            | "Q_ALWAYS_INLINE"
            | "Q_SLOT"
            | "Q_SIGNAL"
            | "FOLLY_ALWAYS_INLINE"
            | "FOLLY_NOINLINE"
            | "ABSL_ATTRIBUTE_ALWAYS_INLINE"
            | "ABSL_ATTRIBUTE_NOINLINE"
            | "LLVM_ATTRIBUTE_ALWAYS_INLINE"
            | "LLVM_ATTRIBUTE_NOINLINE"
            | "V8_INLINE"
            | "V8_NOINLINE"
            | "EIGEN_STRONG_INLINE"
            | "EIGEN_ALWAYS_INLINE"
            | "EIGEN_DEVICE_FUNC"
            | "RAPIDJSON_FORCEINLINE"
            | "MOZ_ALWAYS_INLINE"
            | "MOZ_NEVER_INLINE"
            | "PROTOBUF_ALWAYS_INLINE"
            | "PROTOBUF_NOINLINE"
            | "FMT_CONSTEXPR20"
            | "FMT_CONSTEXPR"
            | "FMT_INLINE"
            | "JSON_HEDLEY_ALWAYS_INLINE"
            | "JSON_HEDLEY_NEVER_INLINE"
            | "HEDLEY_ALWAYS_INLINE"
            | "HEDLEY_NEVER_INLINE"
            | "GLM_FUNC_QUALIFIER"
            | "GLM_FUNC_DECL"
            | "GLM_CONSTEXPR"
            | "GLM_INLINE"
            | "SIMD_FORCE_INLINE"
            | "SK_ALWAYS_INLINE"
            | "CV_ALWAYS_INLINE"
            | "CV_INLINE"
            | "EA_FORCE_INLINE"
            | "EA_NOINLINE"
            | "CC_INLINE"
            | "NEVER_INLINE"
            | "G_INLINE_FUNC"
            | "SQLITE_PRIVATE"
            | "SQLITE_API"
            | "STDMETHODCALLTYPE"
            | "WINAPIV"
            | "WINAPI"
            | "APIENTRY"
            | "ALWAYS_INLINE"
            | "FORCE_INLINE"
            | "NOINLINE"
    )
}
fn c_annotation(s: &str) -> bool {
    matches!(
        s,
        "__init"
            | "__exit"
            | "__initdata"
            | "__initconst"
            | "__exitdata"
            | "__devinit"
            | "__devexit"
            | "__cpuinit"
            | "__meminit"
            | "__meminitdata"
            | "__net_init"
            | "__net_exit"
            | "__net_initdata"
            | "__init_or_module"
            | "__user"
            | "__kernel"
            | "__iomem"
            | "__percpu"
            | "__rcu"
            | "__force"
            | "__nocast"
            | "__must_check"
            | "__maybe_unused"
            | "__always_unused"
            | "__used"
            | "__cold"
            | "__hot"
            | "__weak"
            | "__pure"
            | "__sched"
            | "__malloc"
            | "__visible"
            | "__deprecated"
            | "__ro_after_init"
            | "__read_mostly"
            | "__refdata"
            | "__latent_entropy"
            | "__randomize_layout"
            | "__no_randomize_layout"
            | "__bpf_kfunc"
            | "__function_aligned"
            | "__always_inline"
            | "__noreturn"
            | "__cacheline_aligned_in_smp"
            | "__cacheline_aligned"
            | "__cacheline_internodealigned_in_smp"
            | "____cacheline_aligned_in_smp"
            | "____cacheline_aligned"
            | "____cacheline_internodealigned_in_smp"
            | "__noclone"
            | "__lockfunc"
            | "__ref"
            | "__private"
            | "__bitwise"
            | "__nosavedata"
            | "__no_kcsan"
            | "__cpuidle"
            | "__ksym"
            | "__initdata_memblock"
            | "__initdata_or_meminfo"
    )
}

#[cfg(test)]
#[path = "../tests/support/preparse_cases.rs"]
mod oracle;
