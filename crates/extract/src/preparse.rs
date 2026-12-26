//! Layout-preserving syntax normalization for dialects that share a grammar.
//! This is not a C preprocessor: no includes, macro execution or shell commands.
//! Mask syntax, never a comment or literal. Leave unrecognized forms untouched.
#[path = "cobol_format.rs"]
mod cobol_format;
#[path = "cpp_decl_macros.rs"]
mod cpp_decl_macros;
#[path = "cpp_pure_virtual.rs"]
mod cpp_pure_virtual;
#[path = "cpp_raw_literal.rs"]
mod cpp_raw_literal;
#[path = "shader_dialects.rs"]
pub(crate) mod shader;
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
        "cpp" | "c" => c_family(source, language == "cpp", path, None),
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
    if !re.is_match(source) {
        return Cow::Borrowed(source);
    }
    // Only multiline lexical constructs can contain a directive-looking
    // physical line. Retain the existing inexpensive path when none occur.
    let lexical = (source.contains("/*")
        || source.contains("@\"")
        || source.contains("@$\"")
        || source.contains("\"\"\""))
    .then(|| {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&cg_kernel::grammar_for("csharp")?)
            .ok()?;
        parser.parse(source, None)
    })
    .flatten();
    apply(
        source,
        re.find_iter(source)
            .filter(|m| {
                let Some(offset) = m.as_str().find('#') else {
                    return true;
                };
                let hash = m.start() + offset;
                !lexical
                    .as_ref()
                    .is_some_and(|tree| csharp_literal_hash(source, tree.root_node(), hash))
            })
            .map(|m| Edit {
                span: (m.start(), m.end()),
                text: None,
            })
            .collect(),
    )
}

/// The exact hash byte must belong to complete lexical content. Interpolated
/// expressions can themselves contain real directives, so never exempt the
/// whole enclosing interpolation. Unproven/incomplete syntax retains the
/// existing directive-masking behavior.
fn csharp_literal_hash(source: &str, root: tree_sitter::Node<'_>, hash: usize) -> bool {
    if source.as_bytes().get(hash) != Some(&b'#') {
        return false;
    }
    let Some(node) = root.descendant_for_byte_range(hash, hash + 1) else {
        return false;
    };
    let complete = |n: tree_sitter::Node<'_>| !n.is_missing() && !n.has_error();
    if !complete(node) {
        return false;
    }
    match node.kind() {
        "comment" => source
            .get(node.byte_range())
            .is_some_and(|text| text.starts_with("/*") && text.ends_with("*/")),
        "verbatim_string_literal" | "raw_string_literal" => true,
        "raw_string_content" => node
            .parent()
            .is_some_and(|p| p.kind() == "raw_string_literal" && complete(p)),
        "string_content" => node
            .parent()
            .is_some_and(|p| p.kind() == "interpolated_string_expression" && complete(p)),
        _ => false,
    }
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
    /// A physical first `#` is a directive start only outside a continued line.
    directive_start: bool,
}
fn tokenize(s: &str) -> Vec<Token<'_>> {
    static LEX: OnceLock<Regex> = OnceLock::new();
    let re=LEX.get_or_init(||Regex::new(r#"(?s://[^\n]*|/\*.*?(?:\*/|$)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[a-zA-Z0-9_]+|<<<|>>>|\.\.\.|\[\[|\]\]|[^\s])"#).unwrap());
    let (mut last, mut line, mut bol) = (0, 0, 0);
    let mut directive = false;
    let mut spliced_line = false;
    let continuation = |bol: usize| {
        s[..bol - 1]
            .trim_end_matches([' ', '\t', '\r'])
            .ends_with('\\')
    };
    let mut ts = vec![];
    while let Some(m) = re.find_at(s, last) {
        let hi = cpp_raw_literal::end(s, m.as_str(), m.end()).unwrap_or(m.end());
        let token = &s[m.start()..hi];
        for (off, _) in s[last..m.start()].match_indices('\n') {
            line += 1;
            bol = last + off + 1;
            // Keep the existing directive membership for annotation masking,
            // but distinguish a spliced physical line from a new directive.
            spliced_line = continuation(bol);
            directive = directive && spliced_line;
        }
        let prefix = &s[bol..m.start()];
        let first = prefix.trim_matches([' ', '\t', '\r']).is_empty();
        let hash_at_bol = first && m.as_str() == "#";
        let directive_start = hash_at_bol && !directive && !spliced_line;
        if hash_at_bol {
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
            directive_start,
        });
        for (off, _) in token.match_indices('\n') {
            line += 1;
            bol = m.start() + off + 1;
            spliced_line = continuation(bol);
        }
        last = hi;
    }
    ts
}
// The upstream C view ignores short C++-only header guards. Keep directive
// lines; never assume the intended branch across nested defines/conditionals.
fn cplusplus_guard_edits(s: &str, ts: &[Token], edits: &mut Vec<Edit>) {
    if !s.contains("__cplusplus") {
        return;
    }
    static OPEN: OnceLock<Regex> = OnceLock::new();
    static END: OnceLock<Regex> = OnceLock::new();
    let open=OPEN.get_or_init(||Regex::new(r"^[ \t]*#[ \t]*(?:ifdef[ \t]+__cplusplus|if[ \t]+defined(?:[ \t]*\([ \t]*__cplusplus[ \t]*\)|[ \t]+__cplusplus))[ \t]*(?://[^\r\n]*)?\r?\n?$").unwrap());
    let close = END.get_or_init(|| Regex::new(r"^[ \t]*#[ \t]*endif\b").unwrap());
    let mut offset = 0;
    let mut pending = None;
    let mut directives = ts
        .iter()
        .filter(|t| t.directive_start)
        .map(|t| t.line)
        .peekable();
    for (n, line) in s.split_inclusive('\n').enumerate() {
        let directive = directives.next_if_eq(&n).is_some();
        if let Some((start, count)) = pending {
            if count <= 40 && directive && close.is_match(line) {
                if offset > start {
                    mask(edits, (start, offset))
                }
                pending = None
            } else if count >= 40 || directive {
                pending = None
            } else {
                pending = Some((start, count + 1))
            }
        }
        if directive && open.is_match(line) {
            pending = Some((offset + line.len(), 0));
        }
        offset += line.len();
    }
}
/// A stand-alone C-family diagnostic operation. This is a source-shape rule,
/// not a preprocessor: no defines are evaluated and no files or processes opened.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CFamilyRule {
    MetalAttributes,
    CudaConstructs,
    CppClassExport,
    CppMemberExport,
    CppInline,
    CppReflection,
    CppInlineAnnotation,
    LoneMacroLine,
    CLeadingAttribute,
    CplusplusGuard,
    CStatementMacro,
    CTrailingParameter,
    CKernelAnnotation,
    CParameterizedAnnotation,
    CTypeKeywordArguments,
    CScopedDeclaration,
    CInitializedDeclaration,
    CVaArgType,
    CNamedVariadic,
    CSandwichedAnnotation,
    CAutoInference,
}
impl CFamilyRule {
    /// Apply just this rule, using the same token walk as the indexing pipeline.
    pub fn normalize(self, source: &str) -> Cow<'_, str> {
        use CFamilyRule::*;
        if source.len() > 4 * 1024 * 1024 {
            return Cow::Borrowed(source);
        }
        let cpp = matches!(
            self,
            MetalAttributes
                | CudaConstructs
                | CppClassExport
                | CppMemberExport
                | CppInline
                | CppReflection
                | CppInlineAnnotation
                | LoneMacroLine
        );
        c_family(
            source,
            cpp,
            if cpp { "subject.cpp" } else { "subject.c" },
            Some(self),
        )
    }
}
fn c_family<'a>(s: &'a str, cpp: bool, path: &str, rule: Option<CFamilyRule>) -> Cow<'a, str> {
    use CFamilyRule::*;
    let runs = |r| rule.is_none_or(|which| which == r);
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
    if !cpp && runs(CplusplusGuard) {
        cplusplus_guard_edits(s, &ts, &mut edits);
    } else if cpp && rule.is_none() {
        cpp_pure_virtual::edits(&ts, &pairs, &mut edits);
        cpp_decl_macros::edits(s, &ts, &pairs, &mut edits);
    } else if rule == Some(LoneMacroLine) {
        for (i, t) in ts.iter().enumerate() {
            if !t.directive && uppercase(t.s) && cpp_decl_macros::lone(&ts, i) {
                mask(&mut edits, (t.lo, t.hi));
            }
        }
    }
    let metal = rule == Some(MetalAttributes) || path.to_ascii_lowercase().ends_with(".metal");
    let cuda = rule == Some(CudaConstructs)
        || path.to_ascii_lowercase().ends_with(".cu")
        || path.to_ascii_lowercase().ends_with(".cuh")
        || ts.iter().any(|t| {
            !t.directive && matches!(
                t.s,
                "__global__" | "__device__" | "__constant__" | "cudaStream_t"
            )
        });
    let mut cuda_validator = shader::CudaLaunchParser::new();
    let mut simple_class_scope = Vec::new();
    for (i, &t) in ts.iter().enumerate() {
        let text = |j: usize| ts.get(j).map_or("", |t| t.s);
        let prev = if i > 0 { text(i - 1) } else { "" };
        let next = text(i + 1);
        let close = if next == "(" { pairs[i + 1] } else { None };
        let same_end = |j: usize| ts.get(j + 1).is_none_or(|n| n.line != ts[j].line);
        if t.directive {
            if runs(CNamedVariadic)
                && !cpp
                && t.s == "..."
                && i > 0
                && ts[i - 1].hi == t.lo
                && ident(prev)
            {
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
            match t.s {
                "{" => simple_class_scope
                    .push(i >= 2 && matches!(text(i - 2), "class" | "struct") && ident(prev)),
                "}" => {
                    simple_class_scope.pop();
                }
                _ => {}
            }
            // A cv-qualified method is valid in a class, not at translation-unit
            // scope. Keep unusual underscore-prefixed dialect spellings unless
            // the enclosing class or a complete plain free definition is clear.
            let inline_scope = !t.s.starts_with('_')
                || simple_class_scope.last() == Some(&true)
                || (simple_class_scope.is_empty()
                    && matches!(t.s, "_ALWAYS_INLINE_" | "_FORCE_INLINE_")
                    && plain_free_inline(&ts, &pairs, i));
            let fence = t.first
                || matches!(
                    prev,
                    "" | "{"
                        | "}"
                        | ";"
                        | ":"
                        | "static"
                        | "extern"
                        | "virtual"
                        | "constexpr"
                        | "inline"
                        | "friend"
                        | "explicit"
                );
            let type_then_name = ident(next)
                && !matches!(
                    next,
                    "and"
                        | "or"
                        | "xor"
                        | "not"
                        | "bitand"
                        | "bitor"
                        | "and_eq"
                        | "or_eq"
                        | "xor_eq"
                        | "not_eq"
                        | "compl"
                )
                && (ident(text(i + 2)) || matches!(text(i + 2), "*" | "&" | ":" | "[[" | "<"));
            let between_type_and_function = !fence
                && (ident(prev) || matches!(prev, "*" | "&" | ">"))
                && ident(next)
                && text(i + 2) == "(";
            let class_export = uppercase(t.s)
                && matches!(prev, "class" | "struct")
                && ident(next)
                && !matches!(next, "final" | "override" | "alignas" | "requires")
                && matches!(text(i + 2), "final" | ":" | "{");
            let member_export = uppercase(t.s)
                && ["_API", "_EXPORT", "_ABI"]
                    .iter()
                    .any(|suffix| t.s.ends_with(suffix))
                && ident(next)
                && fence
                && type_then_name
                && !matches!(prev, "struct" | "class")
                && !matches!(next, "final" | "override");
            if runs(CppClassExport) && class_export
                || runs(CppInline)
                    && cpp_inline(t.s)
                    && inline_scope
                    && (fence && type_then_name || between_type_and_function)
                || runs(CppMemberExport) && member_export
            {
                mask(&mut edits, (t.lo, t.hi));
                continue;
            }
            if runs(MetalAttributes) && metal && t.s == "[[" && ident(next) {
                if let Some(j) = shader::attribute(&ts, i) {
                    mask(&mut edits, (t.lo, ts[j].hi));
                }
            }
            if runs(CudaConstructs) && cuda && t.s == "<<<" {
                if let Some(j) = shader::launch(s, &ts, i, &mut cuda_validator) {
                    mask(&mut edits, (t.lo, ts[j].hi));
                }
            }
        }
        if runs(CudaConstructs)
            && cuda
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
                let Some(end) = close.filter(|&j| {
                    j - i < 64
                        && ts[i + 2..j].iter().all(|x| {
                            !x.directive
                                && !matches!(x.s, ";" | "{" | "}")
                                && !x.s.starts_with("//")
                                && !x.s.starts_with("/*")
                        })
                }) else {
                    continue;
                };
                end
            } else {
                i
            };
            mask(&mut edits, (t.lo, ts[j].hi));
            continue;
        }
        // A leading annotation, return token, optional pointer/ref and a
        // named function declarator are distinct. Never eat the return type
        // immediately before a known calling convention, e.g. HRESULT WINAPI.
        let mut name = i + 2;
        while name < i + 5 && matches!(text(name), "*" | "&") {
            name += 1
        }
        if (rule.is_none() || !cpp && runs(CLeadingAttribute))
            && t.first
            && uppercase(t.s)
            && ident(next)
            && !cpp_inline(next)
            && !matches!(
                next,
                "struct" | "enum" | "union" | "class" | "const" | "volatile"
            )
            && ident(text(name))
            && text(name + 1) == "("
        {
            mask(&mut edits, (t.lo, t.hi));
            continue;
        }
        if !cpp
            && (runs(CSandwichedAnnotation)
                && ident(next)
                && matches!(prev, "static" | "extern" | "inline")
                && matches!(
                    t.s,
                    "noinline_for_stack" | "nokprobe_inline" | "noinline" | "notrace" | "noinstr"
                )
                || runs(CAutoInference) && t.s == "auto" && ident(next) && text(i + 2) == "="
                || runs(CKernelAnnotation) && c_annotation(t.s) && next != "(")
        {
            mask(&mut edits, (t.lo, t.hi));
            continue;
        }
        // An all-caps *name* in a normal parameter declaration is not
        // itself an annotation. Support only known trailing attribute markers
        // following a declared identifier, never calls/macros with arbitrary names.
        if !cpp
            && runs(CTrailingParameter)
            && matches!(t.s, "UNUSED" | "MAYBE_UNUSED" | "G_GNUC_UNUSED")
            && ident(prev)
            && matches!(next, "," | ")")
            && i >= 2
            && (ident(text(i - 2)) || text(i - 2) == "*")
            && !matches!(
                text(i - 2),
                "const"
                    | "volatile"
                    | "restrict"
                    | "struct"
                    | "union"
                    | "enum"
                    | "register"
                    | "static"
                    | "extern"
                    | "typedef"
                    | "inline"
            )
            && !matches!(
                prev,
                "const"
                    | "struct"
                    | "int"
                    | "char"
                    | "unsigned"
                    | "long"
                    | "short"
                    | "double"
                    | "float"
                    | "void"
            )
        {
            mask(&mut edits, (t.lo, t.hi));
            continue;
        }
        let Some(j) = close else { continue };
        let after = text(j + 1);
        if runs(CppReflection)
            && t.first
            && uppercase(t.s)
            && (ident(after) || matches!(after, "~" | "#"))
            || cpp
                && runs(CppInlineAnnotation)
                && (matches!(t.s, "UMETA" | "UPARAM") || t.s.starts_with("UE_DEPRECATED"))
        {
            mask(&mut edits, (t.lo, ts[j].hi));
            continue;
        }
        if cpp || !ident(t.s) {
            continue;
        }
        if runs(CParameterizedAnnotation)
            && matches!(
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
            )
        {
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
            if runs(CScopedDeclaration) && after == ";" && same_end(j + 1) {
                mask(&mut edits, (ts[i - 1].lo, ts[j + 1].hi));
                continue;
            }
            if runs(CInitializedDeclaration)
                && prev == "static"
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
        if runs(CStatementMacro)
            && t.indent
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
        if runs(CVaArgType) && t.s == "va_arg" {
            if let Some(comma) = (i + 2..j).find(|&k| text(k) == ",") {
                if j != comma + 2 || !ident(text(comma + 1)) {
                    mask(&mut edits, (ts[comma].lo, ts[j].lo));
                }
            }
            continue;
        }
        if !(runs(CTypeKeywordArguments)
            || rule == Some(CKernelAnnotation) && t.s == "container_of")
            || matches!(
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
            )
            || (ident(prev) || prev == "*") && prev != "return"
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
    if rule.is_some() {
        // The isolated SDK promises both byte and UTF-16 offsets. Indexing
        // instead follows the original parser's UTF-16/newline masking.
        edits.retain(|e| s[e.span.0..e.span.1].is_ascii());
    }
    apply(s, edits)
}
/// A syntax hint, not proof of an SDK macro's definition. Require a direct
/// translation-unit declaration, not just a token at the start of some line.
fn plain_free_inline(ts: &[Token<'_>], pairs: &[Option<usize>], i: usize) -> bool {
    const MAX_TOKENS: usize = 256;
    let previous = ts[..i]
        .iter()
        .rev()
        .find(|t| !t.s.starts_with("//") && !t.s.starts_with("/*"));
    if previous.is_some_and(|t| !t.directive && !matches!(t.s, ";" | "}")) {
        return false;
    }
    let Some([result, name, open]) = ts.get(i + 1..i + 4) else {
        return false;
    };
    if !ident(result.s) || !ident(name.s) || open.s != "(" {
        return false;
    }
    let Some(close) = pairs[i + 3] else {
        return false;
    };
    // A qualified, declared-only or otherwise affected definition is outside
    // this repair. Never bridge preprocessor directives in either region.
    let end = ts.len().min(i + MAX_TOKENS);
    if close + 1 >= end || ts[close + 1].s != "{" || ts[i..=close].iter().any(|t| t.directive) {
        return false;
    }
    let mut depth = 1;
    for t in &ts[close + 2..end] {
        if t.directive {
            return false;
        }
        match t.s {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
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
