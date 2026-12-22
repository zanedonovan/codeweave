//! Type names are matched inside a source project; short names are never repository-global keys.
use super::*;
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Ty {
    pub name: String,
    pub args: Vec<Ty>,
}
impl Ty {
    pub fn from(n: N<'_>, s: &str) -> Option<Self> {
        Self::parse(n, s, 0)
    }
    fn parse(n: N<'_>, s: &str, depth: usize) -> Option<Self> {
        if depth > 16 {
            return None;
        }
        let (prefix, name) = match n.kind() {
            "qualified_name" => (
                format!("{}.", simple_path(f(n, "qualifier")?, s)?),
                f(n, "name")?,
            ),
            "alias_qualified_name" if t(f(n, "alias")?, s) == "global" => {
                ("global::".into(), f(n, "name")?)
            }
            _ => (String::new(), n),
        };
        let (name, args) = match name.kind() {
            "generic_name" => (
                kids(name).next()?,
                kids(kids(name).find(|a| a.kind() == "type_argument_list")?)
                    .map(|a| Self::parse(a, s, depth + 1))
                    .collect::<Option<Vec<_>>>()?,
            ),
            "identifier" | "predefined_type" => (name, vec![]),
            _ => return None,
        };
        let ident = t(name, s);
        word(ident).then(|| Self {
            name: prefix + ident,
            args,
        })
    }
}
pub(super) fn simple_path(n: N<'_>, s: &str) -> Option<String> {
    let p = t(n, s);
    let rest = p.strip_prefix("global::").unwrap_or(p);
    rest.split('.').all(word).then(|| p.to_owned())
}
pub(super) fn word(s: &str) -> bool {
    crate::resolution::ident(s)
}
#[derive(Clone, Default)]
pub(super) struct Names {
    pub ns: String,
    pub imports: BTreeSet<String>,
    pub aliases: BTreeMap<String, Ty>,
}
impl Names {
    pub fn expanded<'a>(&'a self, ty: &'a Ty) -> &'a Ty {
        if ty.args.is_empty() {
            self.aliases.get(&ty.name).unwrap_or(ty)
        } else {
            ty
        }
    }
    pub fn refine(&self, n: N<'_>, s: &str) -> Option<Self> {
        let mut out = self.clone();
        for u in kids(n).filter(|v| v.kind() == "using_directive") {
            if (0..u.child_count())
                .filter_map(|i| u.child(i))
                .any(|x| matches!(x.kind(), "static" | "unsafe" | "global"))
            {
                return None;
            }
            if let Some(alias) = f(u, "name") {
                let dest = Ty::from(kids(u).last()?, s)?;
                if out.aliases.insert(t(alias, s).into(), dest).is_some() {
                    return None;
                }
            } else {
                out.imports.insert(simple_path(kids(u).next()?, s)?);
            }
        }
        Some(out)
    }
}
#[derive(Clone)]
pub(super) struct Decl {
    pub path: String,
    pub fq: String,
    pub arity: usize,
    pub bases: Vec<Ty>,
    pub ctx: Names,
    pub class: bool,
}
#[derive(Clone, Default)]
pub(super) struct Catalog {
    pub decls: BTreeMap<(String, String, usize), Vec<Decl>>,
}
fn primitive_fq(name: &str, a: usize) -> bool {
    a == 0
        && matches!(
            name,
            "System.Int32" | "System.Int64" | "System.String" | "System.Boolean" | "System.Object"
        )
}
fn fw(name: &str, arity: usize) -> bool {
    matches!(
        (name, arity),
        (
            "MediatR.IMediator"
                | "MediatR.ISender"
                | "MediatR.IPublisher"
                | "MediatR.INotification",
            0
        ) | ("MediatR.IRequest", 0 | 1)
            | ("MediatR.IRequestHandler", 1 | 2)
            | ("MediatR.INotificationHandler", 1)
            | ("System.Threading.CancellationToken", 0)
            | ("System.Threading.Tasks.Task", 0 | 1)
    )
}
impl Catalog {
    pub fn exists(&self, scope: &str, name: &str, a: usize) -> bool {
        self.decls.contains_key(&(scope.into(), name.into(), a))
    }
    pub fn lookup(&self, scope: &str, v: &Ty) -> Option<&Decl> {
        let [one] = self
            .decls
            .get(&(scope.into(), v.name.clone(), v.args.len()))?
            .as_slice()
        else {
            return None;
        };
        Some(one)
    }
    pub fn resolve(&self, scope: &str, ctx: &Names, v: &Ty) -> Option<Ty> {
        self.res(scope, ctx, v, 0)
    }
    fn res(&self, scope: &str, ctx: &Names, v: &Ty, depth: usize) -> Option<Ty> {
        if depth > 16 {
            return None;
        }
        let primitive = match v.name.as_str() {
            "int" => Some("System.Int32"),
            "long" => Some("System.Int64"),
            "string" => Some("System.String"),
            "bool" => Some("System.Boolean"),
            "object" => Some("System.Object"),
            _ => None,
        };
        let root = v.name.strip_prefix("global::").unwrap_or(&v.name);
        let mut roots = BTreeSet::new();
        let mut expanded = String::new();
        if let Some(a) = ctx
            .aliases
            .get(root.split('.').next()?)
            .filter(|_| root == v.name)
        {
            if let Some((_, tail)) = root.split_once('.') {
                if !a.args.is_empty() {
                    return None;
                }
                expanded = format!("{}.{tail}", a.name);
            } else if v.args.is_empty() {
                let mut no_alias = ctx.clone();
                no_alias.aliases.clear();
                return self.res(scope, &no_alias, a, depth + 1);
            } else {
                return None;
            }
        }
        let spelling = if expanded.is_empty() {
            &v.name
        } else {
            &expanded
        };
        let root = spelling.strip_prefix("global::").unwrap_or(spelling);
        if let Some(p) = primitive {
            roots.insert(p.to_owned());
        } else if spelling != root {
            roots.insert(root.to_owned());
        } else {
            // Even a dotted name is namespace-relative unless global:: is explicit.
            // If multiple source-visible interpretations exist, do not guess.
            let parents = std::iter::successors(Some(ctx.ns.as_str()), |p| {
                p.rsplit_once('.').map(|(ns, _)| ns)
            });
            for ns in parents
                .chain(std::iter::once(""))
                .chain(ctx.imports.iter().map(String::as_str))
            {
                let key = if ns.is_empty() {
                    root.into()
                } else {
                    format!("{ns}.{root}")
                };
                if self.exists(scope, &key, v.args.len())
                    || fw(&key, v.args.len())
                    || primitive_fq(&key, v.args.len())
                {
                    roots.insert(key);
                }
            }
        }
        let mut it = roots.into_iter();
        let name = it.next()?;
        if it.next().is_some() {
            return None;
        }
        // A locally defined lookalike even in the vendor namespace cannot prove a library type.
        if fw(&name, v.args.len()) && self.exists(scope, &name, v.args.len()) {
            return None;
        }
        let args = v
            .args
            .iter()
            .map(|arg| self.res(scope, ctx, arg, depth + 1))
            .collect::<Option<Vec<_>>>()?;
        Some(Ty { name, args })
    }
    /// For an interface, only the framework name and arity are required. The fixture
    /// leaves an unrelated response DTO undeclared; never use it to identify requests.
    pub fn framework(&self, scope: &str, ctx: &Names, v: &Ty) -> Option<String> {
        let probe = Ty {
            name: v.name.clone(),
            args: v
                .args
                .iter()
                .map(|_| Ty {
                    name: "int".into(),
                    args: vec![],
                })
                .collect(),
        };
        let id = self.resolve(scope, ctx, &probe)?;
        fw(&id.name, id.args.len()).then_some(id.name)
    }
}
