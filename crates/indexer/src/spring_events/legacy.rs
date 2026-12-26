//! Evidence for ApplicationListener<E extends ApplicationEvent>; annotation listeners do not use this bound.
use super::{children, field, is_type, name, only, Member, Node, Unit, INTERFACE, PUBLISHER};
use std::collections::{BTreeMap, BTreeSet};

const EVENT: &str = "org.springframework.context.ApplicationEvent";
const MAX_CLASSES: usize = 32;

#[derive(Default)]
pub(super) struct Hierarchy(BTreeMap<String, Class>);
struct Class {
    file: String,
    parent: String,
    public: bool,
    abstract_: bool,
    final_: bool,
}

pub(super) fn has(node: Node, word: &str) -> bool {
    children(node)
        .find(|c| c.kind() == "modifiers")
        .is_some_and(|m| {
            (0..m.child_count())
                .filter_map(|i| m.child(i))
                .any(|k| k.kind() == word)
        })
}
pub(super) fn concrete(c: Node) -> bool {
    !has(c, "abstract")
}
/// Java permits trivia inside a dotted package name. Look at identifier leaves,
/// never a raw substring or inferred directory name, for local SDK lookalikes.
pub(super) fn vendor_shadow(root: Node, s: &str) -> bool {
    let Some(name) = children(root)
        .find(|n| n.kind() == "package_declaration")
        .and_then(|d| children(d).find(|n| matches!(n.kind(), "identifier" | "scoped_identifier")))
    else {
        return false;
    };
    let mut ids = Vec::new();
    let mut todo = vec![name];
    while let Some(n) = todo.pop() {
        if n.kind() == "identifier" {
            ids.push(&s[n.byte_range()]);
        } else {
            let kids = children(n).collect::<Vec<_>>();
            todo.extend(kids.into_iter().rev());
        }
        if ids.len() > 3 {
            return false;
        }
    }
    ids == ["org", "springframework", "context"]
        && children(root)
            .filter(|n| is_type(*n))
            .filter_map(|n| super::name(n, s))
            .any(|n| {
                matches!(
                    n,
                    "ApplicationEvent" | "ApplicationListener" | "ApplicationEventPublisher"
                )
            })
}
// Only the conventional common Java source root is admitted. Separate Maven/Gradle
// roots that happen to spell the same FQN cannot supply an otherwise missing ancestor.
pub(super) fn root<'a>(file: &'a str, fqn: &str) -> Option<&'a str> {
    let (pkg, _) = fqn.rsplit_once('.')?;
    let parent = file.rsplit_once('/')?.0;
    let suffix = pkg.replace('.', "/");
    if parent == suffix {
        return Some("");
    }
    parent.strip_suffix(&suffix)?.strip_suffix('/')
}
impl Hierarchy {
    pub(super) fn observe(&mut self, c: Node, u: &Unit, path: &str) {
        let Some((short, body)) = name(c, u.src).zip(field(c, "body")) else {
            return;
        };
        let Some(p) = field(c, "superclass")
            .and_then(only)
            .and_then(|n| u.resolve(n))
        else {
            return;
        };
        if field(c, "type_parameters").is_some() || children(body).any(is_type) {
            return;
        }
        self.0.insert(
            format!("{}.{short}", u.package),
            Class {
                file: path.into(),
                parent: p,
                public: has(c, "public"),
                abstract_: has(c, "abstract"),
                final_: has(c, "final"),
            },
        );
    }
    pub(super) fn proves(
        &self,
        event: &str,
        publisher: &Member,
        receiver: &Member,
        definitions: &BTreeMap<String, usize>,
        covered: &BTreeSet<&str>,
    ) -> bool {
        if [EVENT, INTERFACE, PUBLISHER]
            .iter()
            .any(|k| definitions.contains_key(*k))
        {
            return false;
        }
        let Some(scope) = root(&publisher.path, &publisher.owner) else {
            return false;
        };
        if root(&receiver.path, &receiver.owner) != Some(scope) {
            return false;
        }
        let mut current = event;
        let mut child: Option<&str> = None;
        let mut seen = BTreeSet::new();
        for _ in 0..MAX_CLASSES {
            if definitions.get(current) != Some(&1) || !seen.insert(current) {
                return false;
            }
            let Some(class) = self.0.get(current) else {
                return false;
            };
            if root(&class.file, current) != Some(scope) || covered.contains(class.file.as_str()) {
                return false;
            }
            let package = |s: &str| s.rfind('.').unwrap_or(0);
            let visible =
                |from: &str| class.public || current[..package(current)] == from[..package(from)];
            if let Some(subtype) = child {
                if class.final_ || !visible(subtype) {
                    return false;
                }
            } else if class.abstract_ || !visible(&publisher.owner) || !visible(&receiver.owner) {
                return false;
            }
            if class.parent == EVENT {
                return true;
            }
            child = Some(current);
            current = &class.parent;
        }
        false
    }
}
pub(super) fn implementation(m: Node, u: &Unit, legacy: &str) -> bool {
    if name(m, u.src) != Some("onApplicationEvent")
        || !has(m, "public")
        || has(m, "static")
        || has(m, "abstract")
        || has(m, "native")
        || field(m, "body").is_none()
        || field(m, "type").is_none_or(|v| v.kind() != "void_type")
        || children(m).any(|n| matches!(n.kind(), "throws" | "dimensions"))
    {
        return false;
    }
    let p = field(m, "parameters").and_then(only);
    p.is_some_and(|p| {
        p.kind() == "formal_parameter"
            && field(p, "dimensions").is_none()
            && field(p, "type").and_then(|t| u.resolve(t)).as_deref() == Some(legacy)
    })
}
