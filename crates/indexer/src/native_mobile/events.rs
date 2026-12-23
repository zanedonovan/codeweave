//! React Native's legacy emitter delivers on a *global* JS event bus. These
//! source declarations establish possible connections, never private module
//! routing, package activation, callback identity for a wrapper, or delivery.
use super::*;
pub(super) mod android;
mod forwarder;
pub(super) mod ios;
pub(super) mod javascript;

pub(super) struct Send {
    pub owner: String,
    pub module: String,
    pub platform: &'static str,
    pub registration: Option<String>,
    pub forwarder: Option<(u32, u32)>,
    pub event: String,
    pub site: (u32, u32),
}
pub(super) struct Subscription {
    pub module: String,
    pub event: String,
    pub target: String,
    pub relation: &'static str,
    pub site: (u32, u32),
}
#[derive(Default)]
pub(super) struct Facts {
    pub sends: Vec<Send>,
    pub subscriptions: Vec<Subscription>,
    pub packages: Vec<String>,
}
impl Facts {
    pub fn is_empty(&self) -> bool {
        self.sends.is_empty() && self.subscriptions.is_empty() && self.packages.is_empty()
    }
}
// Cap each native-platform/event bipartite group instead of publishing an
// arbitrary truncated selection or materializing an unbounded product.
const MAX_EVENT_PAIRS: usize = 256;
pub(super) fn join(
    units: &BTreeMap<String, Unit>,
    scopes: &BTreeMap<String, manifest::Package>,
    covered: &BTreeSet<&str>,
) -> BTreeMap<String, Vec<Edge>> {
    let mut listeners = BTreeMap::<(&str, &str, &str), Vec<(&str, &Subscription)>>::new();
    let mut registrations = BTreeMap::<(&str, &str), Vec<&str>>::new();
    let mut owners = BTreeMap::<(&str, &str, &str), BTreeSet<(&str, &str)>>::new();
    let mut send_counts = BTreeMap::<(&str, &str, &str, &str), usize>::new();
    let mut publishers = BTreeMap::<(&str, &str, &str), BTreeSet<&str>>::new();
    for (p, u) in units {
        let Some(cx) = scopes.get(p).filter(|v| v.rn) else {
            continue;
        };
        for r in &u.events.packages {
            registrations.entry((&cx.root, r)).or_default().push(p);
        }
        for (f, module, platform, owner) in &u.owners {
            if *f == Family::Legacy {
                owners
                    .entry((&cx.root, module, platform))
                    .or_default()
                    .insert((p, owner));
            }
        }
        // Keep ambiguous or compiler-owned native facts in the census too.
        for s in &u.events.sends {
            *send_counts
                .entry((&cx.root, s.platform, &s.module, &s.event))
                .or_default() += 1;
            publishers
                .entry((&cx.root, s.platform, &s.event))
                .or_default()
                .insert(&s.module);
        }
        for l in &u.events.subscriptions {
            listeners
                .entry((&cx.root, &l.module, &l.event))
                .or_default()
                .push((p, l));
        }
    }
    let mut result: BTreeMap<String, Vec<Edge>> = BTreeMap::new();
    for (p, u) in units {
        let Some(cx) = scopes
            .get(p)
            .filter(|v| v.rn && !covered.contains(p.as_str()))
        else {
            continue;
        };
        for s in &u.events.sends {
            if s.forwarder.is_some() && !cx.forward_074 {
                continue;
            }
            if s.platform == "ios" && u.prefix_modules.contains(&s.module) && !cx.prefix_073 {
                continue;
            }
            if let Some(key) = &s.registration {
                let Some([provider]) = registrations
                    .get(&(cx.root.as_str(), key))
                    .map(Vec::as_slice)
                else {
                    continue;
                };
                if covered.contains(provider) {
                    continue;
                }
            }
            if owners
                .get(&(cx.root.as_str(), &s.module, s.platform))
                .is_none_or(|v| v.len() != 1)
                || publishers
                    .get(&(cx.root.as_str(), s.platform, &s.event))
                    .is_none_or(|v| v.len() != 1)
            {
                continue;
            }
            let Some(matches) = listeners.get(&(cx.root.as_str(), &s.module, &s.event)) else {
                continue;
            };
            if matches.len().saturating_mul(
                send_counts[&(
                    cx.root.as_str(),
                    s.platform,
                    s.module.as_str(),
                    s.event.as_str(),
                )],
            ) > MAX_EVENT_PAIRS
            {
                continue;
            }
            for (file, l) in matches {
                if covered.contains(file) {
                    continue;
                }
                let mut e = edge(
                    &s.owner,
                    &l.target,
                    l.relation,
                    s.site,
                    "rn-possible-global-event",
                    &s.event,
                );
                e.metadata = serde_json::json!({"synthesizedBy":"rn-possible-global-event","event":s.event,
                    "module":s.module,"platform":s.platform,"bus":"global-RCTDeviceEventEmitter",
                    "deliveryVerified":false,"hostActivationVerified":false,"subscriptionAt":{"file":file,"line":l.site.0,"column":l.site.1}});
                if let Some((line, column)) = s.forwarder {
                    e.metadata["helperEmitAt"] =
                        serde_json::json!({"file":p,"line":line,"column":column});
                }
                result.entry(p.clone()).or_default().push(e);
            }
        }
    }
    result
}
pub(super) fn only(n: Node<'_>) -> Option<Node<'_>> {
    let mut it = kids(n);
    let first = it.next()?;
    it.next().is_none().then_some(first)
}
