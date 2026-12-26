//! Original upstream multi-file input plus adversarial package/import and incremental cases.
use cg_core::Store;
use cg_indexer::index;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tempfile::tempdir;
const FIX: [(&str, &str); 6] = [
    (
        "OrderEvents.java",
        include_str!("registry_fixtures/shop/OrderEvents.java"),
    ),
    (
        "OrderService.java",
        include_str!("registry_fixtures/shop/OrderService.java"),
    ),
    (
        "AuditListener.java",
        include_str!("registry_fixtures/shop/AuditListener.java"),
    ),
    (
        "ShippingListener.java",
        include_str!("registry_fixtures/shop/ShippingListener.java"),
    ),
    (
        "TxListener.java",
        include_str!("registry_fixtures/shop/TxListener.java"),
    ),
    (
        "LegacyListener.java",
        include_str!("registry_fixtures/shop/LegacyListener.java"),
    ),
];
fn put(p: &Path, f: &str, src: &str) {
    let p = p.join(f);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, src).unwrap();
}
fn facts(s: &mut Store, p: &Path) -> BTreeSet<(String, String, String)> {
    index(s, p, "fixture", &Default::default()).unwrap();
    let fs = s.snapshot("fixture").unwrap().unwrap().files;
    let n: BTreeMap<_, _> = fs
        .iter()
        .flat_map(|f| {
            f.nodes
                .iter()
                .map(|n| (n.id.clone(), (f.path.clone(), n.name.clone())))
        })
        .collect();
    fs.iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "spring-event")
        .map(|e| {
            assert_eq!(e.provenance, "heuristic");
            assert_eq!(e.kind, "calls");
            assert!(e.column.is_some());
            assert_eq!(
                e.metadata["registeredAt"],
                format!("{}:{}", n[&e.source].0, e.line.unwrap())
            );
            assert_eq!(e.metadata["dispatchAt"], e.metadata["registeredAt"]);
            assert_eq!(e.metadata["deliveryVerified"], false);
            assert_eq!(e.metadata["registrationVerified"], false);
            assert!(matches!(
                e.metadata["listenerContract"].as_str(),
                Some("annotated-payload" | "ApplicationListener<ApplicationEvent subtype>")
            ));
            (
                n[&e.source].1.clone(),
                n[&e.target].1.clone(),
                e.metadata["eventType"].as_str().unwrap().into(),
            )
        })
        .collect()
}
#[test]
fn original_fanout_across_all_listener_forms_and_warm_binding_retraction() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    for (f, v) in FIX {
        put(p, &format!("shop/{f}"), v)
    }
    let four = BTreeSet::from([
        (
            "ship".into(),
            "audit".into(),
            "shop.OrderShippedEvent".into(),
        ),
        (
            "ship".into(),
            "afterShipped".into(),
            "shop.OrderShippedEvent".into(),
        ),
        (
            "ship".into(),
            "onShipped".into(),
            "shop.OrderShippedEvent".into(),
        ),
        (
            "cancel".into(),
            "onApplicationEvent".into(),
            "shop.OrderCancelledEvent".into(),
        ),
    ]);
    let annotated = four
        .iter()
        .filter(|(a, _, _)| a == "ship")
        .cloned()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        facts(&mut s, p),
        annotated,
        "plain OrderCancelledEvent violates the generic bound, not the annotation payload contract"
    );
    put(p,"shop/OrderEvents.java",&FIX[0].1.replace("class OrderCancelledEvent { }","class OrderCancelledEvent extends org.springframework.context.ApplicationEvent { OrderCancelledEvent(){super(new Object());} }"));
    assert_eq!(facts(&mut s, p), four);
    put(
        p,
        "second-module/Events.java",
        "package shop; class OrderShippedEvent {}",
    );
    let only_cancel: BTreeSet<_> = four
        .iter()
        .filter(|(a, _, _)| a == "cancel")
        .cloned()
        .collect();
    assert_eq!(facts(&mut s, p), only_cancel);
    fs::remove_file(p.join("second-module/Events.java")).unwrap();
    put(
        p,
        "shop/ShippingListener.java",
        &FIX[3].1.replace(
            "org.springframework.context.event.EventListener",
            "project.privateannotations.EventListener",
        ),
    );
    assert_eq!(
        facts(&mut s, p),
        four.iter()
            .filter(|(_, name, _)| name != "onShipped")
            .cloned()
            .collect()
    );
    put(
        p,
        "shop/OrderService.java",
        &FIX[1].1.replace(
            "org.springframework.context.ApplicationEventPublisher",
            "company.ApplicationEventPublisher",
        ),
    );
    assert!(facts(&mut s, p).is_empty());
}
const PRODUCER: &str = "package app;
import model.Done;
import org.springframework.context.ApplicationEventPublisher;
class Pub {
 ApplicationEventPublisher bus;
 void send(){ this.bus.publishEvent(new Done()); }
 void byParameter(ApplicationEventPublisher sender){ sender.publishEvent(new model.Done()); }
 void customParam(Other bus){ bus.publishEvent(new Done()); }
 void fakeLocal(){ Other bus = new Other(); bus.publishEvent(new Done()); }
 void inLambda(){ Runnable r = () -> bus.publishEvent(new Done()); }
 void inString(){ String r = \"bus.publishEvent(new Done())\"; }
 void notInline(Done payload){ bus.publishEvent(payload); }
 void subtype(){ bus.publishEvent(new Done() {}); }
 void notBus(){ getBus().publishEvent(new Done()); }
 void innerType(Outer outer){ bus.publishEvent(outer.new Done()); }
 void shadowType(){ class Done {} bus.publishEvent(new Done()); }
}";
const LISTENER: &str = "package views;
import org.springframework.context.event.EventListener;
import model.Done;
class Listener {
 @EventListener(classes=Done.class) void fromClass() {}
 @EventListener void annotated(Done event) {}
 @EventListener void other(wrong.Done event) {}
 @EventListener(condition=\"false\") void conditional(Done event) {}
 @EventListener(wrong.Done.class) void mismatched(Done event) {}
 @EventListener void tooMany(Done event, String s) {}
 void plain(Done event) {}
}";
#[test]
fn distinguishes_qualified_typing_and_receivers_from_shadows_and_runtime_selections() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    put(p, "Pub.java", PRODUCER);
    put(p, "Listener.java", LISTENER);
    put(p, "model/Done.java", "package model; public class Done {}");
    put(p, "wrong/Done.java", "package wrong; public class Done {}");
    let expected: BTreeSet<_> = ["send", "byParameter"]
        .into_iter()
        .flat_map(|a| {
            ["fromClass", "annotated"]
                .into_iter()
                .map(move |b| (a.into(), b.into(), "model.Done".into()))
        })
        .collect();
    assert_eq!(facts(&mut s, p), expected);
    put(
        p,
        "Pub.java",
        &PRODUCER.replace("import model.Done;", "import model.*;"),
    );
    assert!(facts(&mut s, p).is_empty());
    put(p, "Pub.java", PRODUCER);
    put(
        p,
        "Pub.java",
        &PRODUCER.replace("class Pub {", "class Pub extends Parent {"),
    );
    assert!(facts(&mut s, p).is_empty());
    put(
        p,
        "Pub.java",
        &PRODUCER.replace("import model.Done;", "import static model.Outer.Done;"),
    );
    assert!(facts(&mut s, p).is_empty());
    put(p, "Pub.java", PRODUCER);
    fs::remove_file(p.join("model/Done.java")).unwrap();
    assert!(facts(&mut s, p).is_empty());
}
#[test]
fn mismatched_legacy_generic_fake_annotation_and_missing_pub_identity_never_link() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut s = Store::memory().unwrap();
    put(p, "app/Pub.java", PRODUCER);
    put(p, "model/Done.java", "package model; public class Done {}");
    put(p,"app/Legacy.java","package app; import org.springframework.context.ApplicationListener;
      class Bad implements ApplicationListener<other.Done>{ public void onApplicationEvent(model.Done e) {} }");
    put(
        p,
        "Fake.java",
        &LISTENER.replace(
            "org.springframework.context.event.EventListener",
            "local.EventListener",
        ),
    );
    assert!(facts(&mut s, p).is_empty());
    put(p,"app/Legacy.java","package app; class Good implements org.springframework.context.ApplicationListener<model.Done>{ public void onApplicationEvent(model.Done e) {} }");
    assert!(
        facts(&mut s, p).is_empty(),
        "plain Done is not an ApplicationEvent"
    );
    put(p,"model/Done.java","package model; import org.springframework.context.ApplicationEvent; public class Done extends ApplicationEvent {public Done(){super(new Object());}}");
    assert_eq!(facts(&mut s, p).len(), 2);
}

#[test]
fn legacy_hierarchy_must_exist_remain_unique_and_stay_within_one_java_source_root() {
    let t = tempdir().unwrap();
    let p = t.path();
    let mut db = Store::memory().unwrap();
    let client="package x; import org.springframework.context.ApplicationEventPublisher; public class Pub { void fire(ApplicationEventPublisher sender){sender.publishEvent(new Ev());} }";
    let class = "package x; public class Ev extends Base { public Ev(){super();} }";
    let parent="package x; import org.springframework.context.ApplicationEvent; public class Base extends ApplicationEvent { public Base(){super(new Object());} }";
    let listener="package x; import org.springframework.context.ApplicationListener; public class Listens implements ApplicationListener<Ev> { public void onApplicationEvent(Ev event) {} }";
    let path = "src/main/java/x";
    let set = |k: &str, v: &str| put(p, &format!("{path}/{k}.java"), v);
    for (n, v) in [
        ("Pub", client),
        ("Ev", class),
        ("Base", parent),
        ("Listens", listener),
    ] {
        set(n, v);
    }
    let yes = BTreeSet::from([("fire".into(), "onApplicationEvent".into(), "x.Ev".into())]);
    assert_eq!(facts(&mut db, p), yes);
    for (f, from, to) in [
        ("Listens","public void onApplicationEvent","public <T> void onApplicationEvent"),
        ("Listens","public void onApplicationEvent(Ev event) {}","public void onApplicationEvent(Ev event) {} public void onApplicationEvent(String other) {}"),
        (
            "Base",
            "org.springframework.context.ApplicationEvent",
            "imitator.ApplicationEvent",
        ),
        ("Base", "extends ApplicationEvent", "extends Unknown"),
        (
            "Listens",
            "public class Listens",
            "public abstract class Listens",
        ),
        ("Base", "extends ApplicationEvent", "extends Ev"),
        ("Base", "public class Base", "public final class Base"),
        ("Ev", "public class Ev", "public abstract class Ev"),
        ("Ev", "extends Base", "extends Foreign<Base>"),
        (
            "Listens",
            "public void onApplicationEvent",
            "private void onApplicationEvent",
        ),
        (
            "Listens",
            "public void onApplicationEvent",
            "public static void onApplicationEvent",
        ),
        (
            "Listens",
            "public void onApplicationEvent",
            "public int onApplicationEvent",
        ),
        ("Listens", "(Ev event) {}", "(Ev event) throws Exception {}"),
        ("Listens", "(Ev event) {}", "(Ev event[]) {}"),
        ("Listens", "(Ev event) {}", "(Ev... event) {}"),
        (
            "Listens",
            "public void onApplicationEvent(Ev event) {}",
            "public abstract void onApplicationEvent(Ev event);",
        ),
    ] {
        let original = match f {
            "Base" => parent,
            "Ev" => class,
            _ => listener,
        };
        set(f, &original.replace(from, to));
        assert!(facts(&mut db, p).is_empty(), "{f} {to}");
        set(f, original);
    }
    for (path, body) in [
        ("fallback/x/Base.java", parent),
        (
            "fake/org/springframework/context/ApplicationEvent.java",
            "package org.springframework.context; public class ApplicationEvent {}",
        ),
        (
            "fake/org/springframework/context/ApplicationListener.java",
            "package org.springframework.context; public interface ApplicationListener<T> {}",
        ),
    ] {
        put(p, path, body);
        assert!(facts(&mut db, p).is_empty(), "{path}");
        fs::remove_file(p.join(path)).unwrap();
    }
    put(p,"fake/locals/Shadow.java","package org /* legal trivia */ . springframework . context; interface ApplicationEventPublisher {}");
    assert!(facts(&mut db, p).is_empty());
    fs::remove_file(p.join("fake/locals/Shadow.java")).unwrap();
    fs::remove_file(p.join(format!("{path}/Base.java"))).unwrap();
    put(p, "other/main/java/x/Base.java", parent);
    assert!(
        facts(&mut db, p).is_empty(),
        "unrelated same package FQN shouldn't complete the chain"
    );
    fs::remove_file(p.join("other/main/java/x/Base.java")).unwrap();
    set("Base", parent);
    assert_eq!(facts(&mut db, p), yes);
    assert_eq!(facts(&mut Store::memory().unwrap(), p), yes);
}

const FINAL_PAYLOAD_INPUTS: &[(&str, &str)] = &[
    (
        "app/Publisher.java",
        include_str!("fixtures/spring_final_payload/app/Publisher.java"),
    ),
    (
        "model/Done.java",
        include_str!("fixtures/spring_final_payload/model/Done.java"),
    ),
    (
        "model/Recorded.java",
        include_str!("fixtures/spring_final_payload/model/Recorded.java"),
    ),
    (
        "other/Done.java",
        include_str!("fixtures/spring_final_payload/other/Done.java"),
    ),
    (
        "views/Listeners.java",
        include_str!("fixtures/spring_final_payload/views/Listeners.java"),
    ),
    (
        "views/Legacy.java",
        include_str!("fixtures/spring_final_payload/views/Legacy.java"),
    ),
];
fn final_payload_fixture(root: &Path) {
    for (path, body) in FINAL_PAYLOAD_INPUTS {
        put(root, path, body);
    }
}
fn final_payload_facts(s: &Store) -> BTreeSet<(String, String, u32, u32, String)> {
    let snap = s.snapshot("fixture").unwrap().unwrap();
    let ids: BTreeMap<_, _> = snap
        .files
        .iter()
        .flat_map(|f| &f.nodes)
        .map(|n| (&n.id, n.name.as_str()))
        .collect();
    snap.files
        .iter()
        .flat_map(|f| &f.edges)
        .filter(|e| e.metadata["synthesizedBy"] == "spring-event")
        .map(|e| {
            assert_eq!(e.metadata["eventType"], "model.Done");
            assert_eq!(e.metadata["registrationVerified"], false);
            assert_eq!(e.metadata["deliveryVerified"], false);
            assert_eq!(e.kind, "calls");
            assert_eq!(e.provenance, "heuristic");
            (
                ids[&e.source].to_owned(),
                ids[&e.target].to_owned(),
                e.line.unwrap(),
                e.column.unwrap(),
                e.metadata["payloadEvidence"]
                    .as_str()
                    .unwrap_or("inline")
                    .into(),
            )
        })
        .collect()
}
fn final_payload_expected(typed: bool) -> BTreeSet<(String, String, u32, u32, String)> {
    let sites = [
        ("inline", 6, 55, "inline"),
        ("parameter", 7, 70, "declared-final-parameter"),
        ("local", 8, 85, "direct-final-local"),
        ("qualified", 9, 76, "declared-final-parameter"),
    ];
    sites
        .into_iter()
        .take(if typed { 4 } else { 1 })
        .flat_map(|(source, line, col, form)| {
            ["onApplicationEvent", "onDone", "afterDone"]
                .into_iter()
                .map(move |target| (source.into(), target.into(), line, col, form.into()))
        })
        .collect()
}

#[test]
fn final_payload_parameters_and_direct_locals_share_all_listener_contracts() {
    let t = tempdir().unwrap();
    let p = t.path();
    final_payload_fixture(p);
    let mut store = Store::memory().unwrap();
    index(&mut store, p, "fixture", &Default::default()).unwrap();
    assert_eq!(final_payload_facts(&store), final_payload_expected(true));
    let initial = store.snapshot("fixture").unwrap().unwrap();
    assert!(initial.files.iter().any(|f| f.path == "model/Recorded.java"
        && f.nodes.iter().any(|n| n.kind == "class" && n.qualified_name == "model::Recorded")),
        "record declaration remains indexed independently of withheld Spring relationships");
    let refs: Vec<_> = initial
        .files
        .iter()
        .find(|f| f.path == "app/Publisher.java")
        .unwrap()
        .references
        .iter()
        .filter(|r| r.reference_kind == "calls" && r.reference_name == "sender.publishEvent")
        .collect();
    assert_eq!(refs.len(), 10);
    let done = FINAL_PAYLOAD_INPUTS
        .iter()
        .find(|(p, _)| *p == "model/Done.java")
        .unwrap()
        .1;
    put(p, "model/Done.java", &done.replace("final class", "class"));
    put(
        p,
        "model/Child.java",
        "package model; public final class Child extends Done {}\n",
    );
    index(&mut store, p, "fixture", &Default::default()).unwrap();
    assert_eq!(
        final_payload_facts(&store),
        final_payload_expected(false),
        "non-final class cannot select exact runtime type"
    );
    let mut fresh = Store::memory().unwrap();
    index(&mut fresh, p, "fixture", &Default::default()).unwrap();
    assert_eq!(
        store.snapshot("fixture").unwrap(),
        fresh.snapshot("fixture").unwrap()
    );
    fs::remove_file(p.join("model/Child.java")).unwrap();
    put(p, "model/Done.java", done);
    index(&mut store, p, "fixture", &Default::default()).unwrap();
    assert_eq!(store.snapshot("fixture").unwrap().unwrap(), initial);
    let again = index(&mut store, p, "fixture", &Default::default()).unwrap();
    assert_eq!(again.revision, initial.revision);
}

#[test]
fn typed_payload_refuses_ignored_foreign_and_ambiguous_source_authority() {
    let t = tempdir().unwrap();
    let p = t.path();
    final_payload_fixture(p);
    let mut st = Store::memory().unwrap();
    index(&mut st, p, "fixture", &Default::default()).unwrap();
    assert_eq!(final_payload_facts(&st), final_payload_expected(true));
    // The omission alone retracts the typed certificate; never read it.
    put(p, ".gitignore", "hidden/\n");
    put(
        p,
        "hidden/Done.java",
        "package model; public final class Done {}\n",
    );
    index(&mut st, p, "fixture", &Default::default()).unwrap();
    assert_eq!(final_payload_facts(&st), final_payload_expected(false));
    fs::remove_file(p.join(".gitignore")).unwrap();
    index(&mut st, p, "fixture", &Default::default()).unwrap();
    assert!(
        final_payload_facts(&st).is_empty(),
        "admitted duplicate type cannot be selected"
    );
    fs::remove_dir_all(p.join("hidden")).unwrap();
    // Same package-name spelling from a different declared project is not
    // authority for the publisher. Existing inline result is unchanged.
    put(p, "model/pom.xml", "<project/>\n");
    index(&mut st, p, "fixture", &Default::default()).unwrap();
    assert_eq!(final_payload_facts(&st), final_payload_expected(false));
    fs::remove_file(p.join("model/pom.xml")).unwrap();
    index(&mut st, p, "fixture", &Default::default()).unwrap();
    assert_eq!(final_payload_facts(&st), final_payload_expected(true));
}

#[test]
fn typed_payload_respects_compiler_owned_source_documents() {
    use prost::Message;
    #[derive(Clone, PartialEq, Message)]
    struct Doc {
        #[prost(string, tag = "1")]
        path: String,
        #[prost(string, tag = "5")]
        text: String,
        #[prost(int32, tag = "6")]
        encoding: i32,
    }
    #[derive(Clone, PartialEq, Message)]
    struct Idx {
        #[prost(message, repeated, tag = "2")]
        docs: Vec<Doc>,
    }
    let t = tempdir().unwrap();
    let p = t.path().join("repo");
    final_payload_fixture(&p);
    for path in [
        "app/Publisher.java",
        "model/Done.java",
        "views/Listeners.java",
        "views/Legacy.java",
    ] {
        let artifact = t.path().join("covered.scip");
        fs::write(
            &artifact,
            Idx {
                docs: vec![Doc {
                    path: path.into(),
                    text: fs::read_to_string(p.join(path)).unwrap(),
                    encoding: 1,
                }],
            }
            .encode_to_vec(),
        )
        .unwrap();
        let mut st = Store::memory().unwrap();
        let result = index(
            &mut st,
            &p,
            "fixture",
            &cg_indexer::IndexOptions {
                scip: vec![artifact],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.scip.covered_files, 1);
        let typed: Vec<_> = final_payload_facts(&st)
            .into_iter()
            .filter(|row| row.4 != "inline")
            .collect();
        match path {
            "views/Listeners.java" => assert_eq!(typed.len(), 3),
            "views/Legacy.java" => assert_eq!(typed.len(), 6),
            _ => assert!(typed.is_empty()),
        }
        assert!(typed.iter().all(|row| match path {
            "views/Listeners.java" => row.1 == "onApplicationEvent",
            "views/Legacy.java" => row.1 != "onApplicationEvent",
            _ => false,
        }));
    }
}

#[test]
fn typed_payload_declines_inherited_types_and_scalar_spelling_decoys() {
    let t = tempdir().unwrap();
    let p = t.path();
    final_payload_fixture(p);
    for (path, body) in [
        (
            "app/InheritedPayload.java",
            include_str!("fixtures/spring_final_payload_shadow/app/InheritedPayload.java"),
        ),
        (
            "app/InheritedSender.java",
            include_str!("fixtures/spring_final_payload_shadow/app/InheritedSender.java"),
        ),
        (
            "views/InheritedListener.java",
            include_str!("fixtures/spring_final_payload_shadow/views/InheritedListener.java"),
        ),
        (
            "views/InheritedTransactional.java",
            include_str!("fixtures/spring_final_payload_shadow/views/InheritedTransactional.java"),
        ),
        (
            "views/QualifiedListener.java",
            include_str!("fixtures/spring_final_payload_shadow/views/QualifiedListener.java"),
        ),
        (
            "views/ArrayListener.java",
            include_str!("fixtures/spring_final_payload_shadow/views/ArrayListener.java"),
        ),
    ] {
        put(p, path, body);
    }
    let mut store = Store::memory().unwrap();
    index(&mut store, p, "fixture", &Default::default()).unwrap();
    let typed = |st: &Store| {
        final_payload_facts(st)
            .into_iter()
            .filter(|x| x.4 != "inline")
            .collect::<BTreeSet<_>>()
    };
    let expected: BTreeSet<_> = final_payload_expected(true)
        .into_iter()
        .filter(|x| x.4 != "inline")
        .collect();
    assert_eq!(typed(&store),expected,"inherited member types, qualified-prefix shadow and array target are not exact scalar listeners or publishers");
    put(
        p,
        "app/model.java",
        include_str!("fixtures/spring_final_payload_shadow/app/model.java"),
    );
    index(&mut store, p, "fixture", &Default::default()).unwrap();
    assert_eq!(
        typed(&store),
        expected
            .into_iter()
            .filter(|x| x.0 != "qualified")
            .collect()
    );
}
