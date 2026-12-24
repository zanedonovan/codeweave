//! Closed local `let` construction and member navigation; not a Swift type checker.
use super::*;
use crate::factory_sites::Sites;

const MAX_SOURCE: usize = 524_288;
const MAX_NODES: usize = 65_536;
const MAX_NAMES: usize = 65_536;
const MAX_ROOT: usize = 256;

fn ident(s: &str) -> bool {
    let b = s.as_bytes();
    b.first()
        .is_some_and(|x| x.is_ascii_alphabetic() || *x == b'_')
        && b.iter().all(|x| x.is_ascii_alphanumeric() || *x == b'_')
}
fn identifier<'s>(n: Node, kind: &str, s: &'s str) -> Option<&'s str> {
    let text = txt(n, s);
    (n.kind() == kind && ident(text)).then_some(text)
}
fn int_signature(n: Node, s: &str) -> Option<Signature> {
    let (sig, is_static) = decl_sig(n, s)?;
    let result = crate::factory_sites::exact_one(kids(n).filter(|v| v.kind() == "user_type"))?;
    (n.kind() == "function_declaration"
        && !is_static
        && sig.args.is_empty()
        && token(n, "->")
        && simple_type(result, s) == Some("Int")
        && f(n, "body").is_some())
    .then_some(sig)
}

fn syntax(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.child_count())
        .filter_map(move |i| n.child(i))
        .filter(|n| !n.is_extra())
}
fn niladic_call(n: Node) -> Option<Node> {
    let (base, args) = parts(n)?;
    let children: Vec<_> = syntax(n).collect();
    let [a, suffix] = children.as_slice() else {
        return None;
    };
    (*a == base
        && crate::factory_sites::exact_one(syntax(*suffix)) == Some(args)
        && syntax(args).map(|n| n.kind()).eq(["(", ")"]))
    .then_some(base)
}
fn plain_nav<'t, 's>(n: Node<'t>, s: &'s str) -> Option<(Node<'t>, &'s str)> {
    let (recv, member) = nav(n, s)?;
    let nodes: Vec<_> = syntax(n).collect();
    let [target, suffix] = nodes.as_slice() else {
        return None;
    };
    (*target == recv
        && syntax(*suffix)
            .map(|n| n.kind())
            .eq([".", "simple_identifier"]))
    .then_some((recv, member))
}

struct Local<'t, 's> {
    caller: Node<'t>,
    owner: Node<'t>,
    target: Node<'t>,
    construct: Node<'t>,
    call: Node<'t>,
    caller_name: &'s str,
    ty: &'s str,
    member: &'s str,
    call_name: String,
}
fn local<'t, 's>(root: Node<'t>, caller: Node<'t>, s: &'s str) -> Option<Local<'t, 's>> {
    int_signature(caller, s)?;
    let caller_name = identifier(f(caller, "name")?, "simple_identifier", s)?;
    let body = f(caller, "body")?;
    let statements = crate::factory_sites::exact_one(kids(body))?;
    if statements.kind() != "statements" {
        return None;
    }
    let seq: Vec<_> = kids(statements).collect();
    let [binding, ret] = seq.as_slice() else {
        return None;
    };
    if binding.kind() != "property_declaration"
        || ret.kind() != "control_transfer_statement"
        || !token(*ret, "return")
    {
        return None;
    }
    let bind: Vec<_> = kids(*binding).collect();
    let [lett, pattern, construct] = bind.as_slice() else {
        return None;
    };
    if lett.kind() != "value_binding_pattern"
        || !token(*lett, "let")
        || pattern.kind() != "pattern"
        || f(*binding, "name") != Some(*pattern)
        || f(*binding, "value") != Some(*construct)
    {
        return None;
    }
    let var = crate::factory_sites::exact_one(kids(*pattern))?;
    if f(*pattern, "bound_identifier") != Some(var) {
        return None;
    }
    let receiver = identifier(var, "simple_identifier", s)?;
    let class_id = niladic_call(*construct)?;
    let ty = identifier(class_id, "simple_identifier", s)?;
    if receiver == ty || receiver == caller_name || ty == "Int" {
        return None;
    }
    let call = f(*ret, "result")?;
    if crate::factory_sites::exact_one(kids(*ret)) != Some(call) {
        return None;
    }
    let head = niladic_call(call)?;
    let (recv, member) = plain_nav(head, s)?;
    if identifier(recv, "simple_identifier", s)? != receiver || !ident(member) {
        return None;
    }
    let owner = crate::factory_sites::exact_one(
        kids(root).filter(|n| n.kind() == "class_declaration" && name(*n, "name", s) == Some(ty)),
    )?;
    let class = class(owner, s)?;
    let members = f(owner, "body")?;
    // Only the ordinary implicit initializer; all other class-body shapes,
    // including explicit init, storage, nested declarations, deinit and macros,
    // are outside this source profile.
    if kids(members).any(|n| n.kind() != "function_declaration")
        || !class
            .construct
            .as_ref()
            .is_some_and(|sig| sig.args.is_empty() && !sig.private)
    {
        return None;
    }
    let method = single(class.methods.get(member)?)?.as_ref()?;
    let target = crate::factory_sites::exact_one(
        kids(members).filter(|n| name(*n, "name", s) == Some(member)),
    )?;
    let sig = int_signature(target, s)?;
    if method.at != target.start_byte() || sig.private {
        return None;
    }
    Some(Local {
        caller,
        owner,
        target,
        construct: *construct,
        call,
        caller_name,
        ty,
        member,
        call_name: format!("{receiver}.{member}"),
    })
}

#[derive(Default)]
pub(in crate::nominal_chains) struct Bridge {
    opaque: bool,
    names: BTreeMap<String, u32>,
    proposals: BTreeMap<String, Vec<(Edge, String, String)>>,
}
impl Bridge {
    pub(in crate::nominal_chains) fn invalidate(&mut self) {
        self.opaque = true;
    }
    fn add(&mut self, name: &str) -> Option<()> {
        if !ident(name) || (!self.names.contains_key(name) && self.names.len() >= MAX_NAMES) {
            return None;
        }
        let count = self.names.entry(name.into()).or_default();
        *count = count.saturating_add(1);
        Some(())
    }
    fn census(&mut self, root: Node, s: &str) -> Option<()> {
        if s.len() > MAX_SOURCE
            || root.named_child_count() > MAX_ROOT
            || root.has_error()
            || kids(root).any(|n| {
                !matches!(
                    n.kind(),
                    "class_declaration"
                        | "function_declaration"
                        | "protocol_declaration"
                        | "typealias_declaration"
                        | "property_declaration"
                        | "import_declaration"
                )
            })
        {
            return None;
        }
        let mut cursor = root.walk();
        for _ in 0..MAX_NODES {
            let n = cursor.node();
            match n.kind() {
                "directive"
                | "compiler_control_statement"
                | "macro_declaration"
                | "macro_invocation"
                | "macro_expansion" => return None,
                "simple_identifier" | "type_identifier" if txt(n, s).contains('`') => return None,
                "class_declaration" => {
                    let k = f(n, "name")?;
                    if token(n, "extension") {
                        self.add(simple_type(k, s)?)?;
                    } else {
                        self.add(identifier(k, "type_identifier", s)?)?;
                    }
                }
                "function_declaration" | "protocol_declaration" | "typealias_declaration" => {
                    self.add(name(n, "name", s)?)?
                }
                "pattern" => {
                    // Tuple-pattern leaves do not carry the bound_identifier
                    // field in the pinned grammar. Census both ordinary and
                    // nested pattern identifiers; extra names conservatively veto.
                    for k in kids(n).filter(|v| v.kind() == "simple_identifier") {
                        self.add(identifier(k, "simple_identifier", s)?)?;
                    }
                }
                _ => (),
            }
            if cursor.goto_first_child() {
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return Some(());
                }
            }
        }
        None
    }
    pub(in crate::nominal_chains) fn scan(
        &mut self,
        g: &GraphFile,
        root: Node,
        s: &str,
        external: bool,
    ) {
        if self.opaque {
            return;
        }
        if self.census(root, s).is_none() {
            self.invalidate();
            return;
        }
        if external {
            return;
        }
        let candidates: Vec<_> = kids(root)
            .filter(|n| n.kind() == "function_declaration")
            .filter_map(|n| local(root, n, s))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let sites = Sites::new(g, s);
        let mut ids = BTreeMap::<&str, Vec<_>>::new();
        for n in &g.nodes {
            ids.entry(n.id.as_str()).or_default().push(n);
        }
        let node = |id: &str, kind: &str, qualified: &str| {
            let n = *single(ids.get(id)?)?;
            (n.kind == kind
                && n.file_path == g.path
                && n.language == "swift"
                && n.qualified_name == qualified)
                .then_some(n)
        };
        let Some(file_root) =
            crate::factory_sites::exact_one(g.nodes.iter().filter(|n| n.kind == "file"))
        else {
            return;
        };
        if node(&file_root.id, "file", &g.path).is_none() {
            return;
        }
        let contains = g
            .edges
            .iter()
            .filter(|e| e.kind == "contains")
            .map(|e| (e.source.as_str(), e.target.as_str()))
            .collect::<BTreeSet<_>>();
        let mut refs = BTreeMap::<_, Vec<&Reference>>::new();
        for (i, pos) in crate::lexical::reference_positions(
            s,
            g.references
                .iter()
                .enumerate()
                .filter(|(_, r)| r.reference_kind == "calls"),
        ) {
            let r = &g.references[i];
            refs.entry((pos, r.reference_name.as_str()))
                .or_default()
                .push(r);
        }
        for v in candidates {
            let bound = (|| {
                let caller = node(sites.id(v.caller, s)?, "function", v.caller_name)?;
                let owner = node(sites.id(v.owner, s)?, "class", v.ty)?;
                let target = node(
                    sites.id(v.target, s)?,
                    "method",
                    &format!("{}::{}", v.ty, v.member),
                )?;
                let ctor = single(refs.get(&(v.construct.start_byte(), v.ty))?)?;
                let r = single(refs.get(&(v.call.start_byte(), v.call_name.as_str()))?)?;
                if !contains.contains(&(file_root.id.as_str(), caller.id.as_str()))
                    || !contains.contains(&(file_root.id.as_str(), owner.id.as_str()))
                    || !contains.contains(&(owner.id.as_str(), target.id.as_str()))
                    || [ctor, r].iter().any(|r| {
                        r.from_node_id != caller.id
                            || r.source_file_path.as_deref().is_some_and(|p| p != g.path)
                    })
                {
                    return None;
                }
                let mut e =
                    crate::factory_sites::edge(r, &target.id, "swift-local-immutable-receiver");
                e.metadata["language"] = "swift".into();
                e.metadata["dispatch"] = "possible-virtual".into();
                e.metadata["receiverBinding"] = "immutable-local".into();
                Some((e, v.ty.into(), v.caller_name.into()))
            })();
            if let Some(p) = bound {
                self.proposals.entry(g.path.clone()).or_default().push(p);
            }
        }
    }
    pub(in crate::nominal_chains) fn apply(
        self,
        covered: &BTreeSet<&str>,
    ) -> BTreeMap<String, Vec<Edge>> {
        if self.opaque || self.names.contains_key("Int") {
            return BTreeMap::new();
        }
        self.proposals
            .into_iter()
            .filter(|(p, _)| !covered.contains(p.as_str()))
            .filter_map(|(p, v)| {
                let edges: Vec<_> = v
                    .into_iter()
                    .filter(|(_, ty, caller)| {
                        self.names.get(ty) == Some(&1) && self.names.get(caller) == Some(&1)
                    })
                    .map(|(e, _, _)| e)
                    .collect();
                (!edges.is_empty()).then_some((p, edges))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = "class Logger { func log() -> Int { return 1 } }\nfunc use() -> Int { let lg = Logger(); return lg.log() }\n";
    const DECOY: &str = "class Other { func log() -> Int { return 2 } }\n";

    fn graph(path: &str, source: &str) -> GraphFile {
        cg_extract::extract(path, source, "swift").unwrap()
    }
    fn edges(source: &str, others: &[&str], covered: &[&str]) -> Vec<Edge> {
        let mut b = crate::nominal_chains::Bridge::default();
        b.scan(&graph("svc.swift", source), source);
        for (i, s) in others.iter().enumerate() {
            b.scan(&graph(&format!("other{i}.swift"), s), s);
        }
        b.apply(&covered.iter().copied().collect())
            .remove("svc.swift")
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.metadata["basis"] == "swift-local-immutable-receiver")
            .collect()
    }
    fn one(source: &str, expected: &str) {
        let f = graph("svc.swift", source);
        let actual = edges(source, &[], &[]);
        let [e] = actual.as_slice() else {
            panic!("expected one member in {source}: {actual:?}")
        };
        let caller = f.nodes.iter().find(|n| n.id == e.source).unwrap();
        let method = f.nodes.iter().find(|n| n.id == e.target).unwrap();
        assert_eq!(
            (
                caller.qualified_name.as_str(),
                method.qualified_name.as_str()
            ),
            ("use", expected)
        );
        assert_eq!(e.metadata["dispatch"], "possible-virtual");
        assert_eq!(e.metadata["runtimeVerified"], false);
        let before = source.split_once("lg.log").unwrap().0;
        assert_eq!(
            (e.line, e.column),
            (
                Some(before.matches('\n').count() as u32 + 1),
                Some(before.rsplit('\n').next().unwrap().encode_utf16().count() as u32)
            )
        );
    }
    #[test]
    fn exact_swift_local_receiver_and_decoys() {
        one(SOURCE, "Logger::log");
        one(&format!("{DECOY}{SOURCE}"), "Logger::log");
        one(
            &format!("{DECOY}{}", SOURCE.replace("= Logger()", "= Other()")),
            "Other::log",
        );
        one(
            &SOURCE.replace("func log", "fileprivate func log"),
            "Logger::log",
        );
        one(
            &SOURCE
                .replace("return lg.log", "/*🧭*/ return lg.log")
                .replace('\n', "\r\n"),
            "Logger::log",
        );
        assert_eq!(
            edges(SOURCE, &["import Swift\nclass Unrelated {}\n"], &[]).len(),
            1
        );
        assert!(edges(SOURCE, &[], &["svc.swift"]).is_empty());
    }
    #[test]
    fn strict_swift_local_shape_and_visibility() {
        for source in [
            SOURCE.replace("let lg", "var lg"),
            SOURCE.replace("let lg", "let lg: Logger"),
            SOURCE.replace("return lg.log()", "lg = Logger(); return lg.log()"),
            SOURCE.replace("return lg.log()", "return other.log()"),
            SOURCE.replace("lg.log()", "lg?.log()"),
            SOURCE.replace("lg.log()", "lg!.log()"),
            SOURCE.replace("lg.log()", "lg.log?()"),
            SOURCE.replace("lg.log()", "lg.log() {}"),
            SOURCE.replace("lg.log()", "lg.log(1)"),
            SOURCE.replace("lg.log()", "lg.missing()"),
            SOURCE.replace("func use()", "func use(_ n: Int)"),
            SOURCE.replace("func use()", "func use() async"),
            SOURCE.replace("func use()", "func use() throws"),
            SOURCE.replace("func use() -> Int", "func use() -> String"),
            SOURCE.replace("func log", "private func log"),
            SOURCE.replace("func log", "static func log"),
            SOURCE.replace("func log()", "func log(_ n: Int = 0)"),
            SOURCE.replace("func log()", "func log() async"),
            SOURCE.replace("func log() -> Int", "func log() -> String"),
            SOURCE.replace("class Logger {", "class Logger { init() {}\n"),
            SOURCE.replace("class Logger {", "class Logger { var state = 0;"),
            SOURCE.replace("class Logger {", "class Logger: Parent {"),
            SOURCE.replace("class Logger {", "class Logger<T> {"),
            SOURCE.replace("class Logger {", "@MainActor class Logger {"),
            SOURCE.replace(
                "class Logger {",
                "class Logger { func log(_ n: Int) -> Int { n }\n",
            ),
            format!("import Swift\n{SOURCE}"),
            format!("{SOURCE}extension Logger {{ func unrelated() {{}} }}\n"),
        ] {
            assert!(edges(&source, &[], &[]).is_empty(), "{source}");
        }
    }
    #[test]
    fn project_census_counts_covered_and_hidden_competitors() {
        for other in [
            "class Logger {}\n",
            "struct Logger {}\n",
            "protocol Logger {}\n",
            "extension Logger { func unrelated() {} }\n",
            "typealias Logger = Another\n",
            "typealias Int = Swift.Int\n",
            "func Logger() -> Int { return 0 }\n",
            "func use() -> Int { return 0 }\n",
            "let Logger = 2\n",
            "let (Logger, other) = (2,3)\n",
            "func `Logger`() {}\n",
            "#if DEBUG\nclass Logger {}\n#endif\n",
        ] {
            assert!(edges(SOURCE, &[other], &[]).is_empty(), "{other}");
            assert!(
                edges(SOURCE, &[other], &["other0.swift"]).is_empty(),
                "covered: {other}"
            );
        }
        assert_eq!(
            edges(SOURCE, &["let (unrelated, more) = (2,3)\n"], &[]).len(),
            1
        );
    }
    #[test]
    fn raw_graph_evidence_and_budget_fail_closed() {
        let g = graph("svc.swift", SOURCE);
        for variant in 0..8 {
            let mut f = g.clone();
            let target = f.nodes.iter().find(|n| n.kind == "method").unwrap().clone();
            let r = f
                .references
                .iter()
                .find(|r| r.reference_name == "lg.log")
                .unwrap()
                .clone();
            match variant {
                0 => f.nodes.push(target),
                1 => f
                    .edges
                    .retain(|e| e.target != target.id || e.kind != "contains"),
                2 => f.references.push(r),
                3 => f
                    .references
                    .iter_mut()
                    .filter(|r| r.reference_name == "Logger")
                    .for_each(|r| r.source_file_path = Some("wrong.swift".into())),
                4 => f
                    .references
                    .iter_mut()
                    .filter(|r| r.reference_name == "lg.log")
                    .for_each(|r| r.column += 1),
                5 => f
                    .nodes
                    .iter_mut()
                    .filter(|n| n.id == target.id)
                    .for_each(|n| n.qualified_name = "Other::log".into()),
                6 => f
                    .nodes
                    .iter_mut()
                    .filter(|n| n.kind == "class")
                    .for_each(|n| n.file_path = "wrong.swift".into()),
                7 => f
                    .references
                    .iter_mut()
                    .filter(|r| r.reference_name == "lg.log")
                    .for_each(|r| r.from_node_id = target.id.clone()),
                _ => unreachable!(),
            }
            let mut b = crate::nominal_chains::Bridge::default();
            b.scan(&f, SOURCE);
            let actual = b.apply(&BTreeSet::new());
            assert!(
                !actual
                    .values()
                    .flatten()
                    .any(|e| e.metadata["basis"] == "swift-local-immutable-receiver"),
                "variant {variant}"
            );
        }
        for other in [
            "class Broken {".into(),
            " ".repeat(MAX_SOURCE + 1),
            (0..=MAX_ROOT)
                .map(|i| format!("class T{i} {{}}\n"))
                .collect::<String>(),
        ] {
            let mut b = crate::nominal_chains::Bridge::default();
            b.scan(&g, SOURCE);
            b.scan(
                &GraphFile {
                    path: "other.swift".into(),
                    language: "swift".into(),
                    ..Default::default()
                },
                &other,
            );
            assert!(!b
                .apply(&BTreeSet::new())
                .values()
                .flatten()
                .any(|e| e.metadata["basis"] == "swift-local-immutable-receiver"));
        }
        let mut b = Bridge::default();
        b.names = (0..MAX_NAMES).map(|i| (format!("name{i}"), 1)).collect();
        assert!(b.add("name0").is_some());
        assert!(b.add("nameExtra").is_none());
    }
}
