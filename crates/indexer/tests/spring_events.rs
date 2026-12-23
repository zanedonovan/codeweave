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
