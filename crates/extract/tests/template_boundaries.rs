use cg_extract::{detect_language, extract};
fn at(src: &str, needle: &str) -> (u32, u32) {
    let byte = src.find(needle).unwrap();
    let prefix = &src[..byte];
    (
        1 + prefix.matches('\n').count() as u32,
        prefix.rsplit('\n').next().unwrap().encode_utf16().count() as u32,
    )
}
#[test]
fn embedded_utf16_columns_are_original_not_relative() {
    let src="🚀 <script title='x > y' lang = \"ts\">export function once() { return ping() }</script>\r\n<!-- <Ghost/> --><template><my-btn/></template>";
    let f = extract("Test.vue", src, "vue").unwrap();
    let n = f.nodes.iter().find(|n| n.name == "once").unwrap();
    let (l, c) = at(src, "function once");
    assert_eq!((n.start_line, n.start_column), (l, c));
    let r = f
        .references
        .iter()
        .find(|r| r.reference_name == "ping")
        .unwrap();
    assert_eq!((r.line, r.column), at(src, "ping()"));
    let tag = f
        .references
        .iter()
        .find(|r| r.reference_name == "MyBtn")
        .unwrap();
    assert_eq!((tag.line, tag.column), at(src, "my-btn"));
    assert!(!f.references.iter().any(|r| r.reference_name == "Ghost"));
}
#[test]
fn html_raw_blocks_comments_and_dynamic_operands_do_not_invent_symbols() {
    let s="<style>.a { content: '<Wrong/>'; }</style><!-- <Phantom/> -->\n<script>const tag='<Nope/>';</script><Real/> {format('bogus()')} {callback}";
    let f = extract("A.svelte", s, "svelte").unwrap();
    assert!(f.references.iter().any(|r| r.reference_name == "Real"));
    assert!(f.references.iter().any(|r| r.reference_name == "format"));
    for n in ["Wrong", "Phantom", "Nope", "bogus", "callback"] {
        assert!(!f.references.iter().any(|r| r.reference_name == n), "{n}");
    }
    let s="{% raw %}{% render 'raw' %}{% endraw %}{% comment %}{% section 'hidden' %}{% endcomment %}{% render variable %}{% render 'card' %}";
    let f = extract("A.liquid", s, "liquid").unwrap();
    assert_eq!(f.references.len(), 1);
    assert_eq!(f.references[0].reference_name, "snippets/card.liquid");
}
#[test]
fn identical_blocks_remain_distinct_and_all_endpoints_exist() {
    let s = "<script>function run(){probe()}</script>\n<script>function run(){probe()}</script>";
    let f = extract("A.vue", s, "vue").unwrap();
    let ids = f
        .nodes
        .iter()
        .map(|n| n.id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len(), f.nodes.len());
    let funcs = f
        .nodes
        .iter()
        .filter(|n| n.name == "run")
        .collect::<Vec<_>>();
    assert_eq!(funcs.len(), 2);
    assert_ne!(funcs[0].id, funcs[1].id);
    for e in f.edges {
        assert!(ids.contains(e.source.as_str()) && ids.contains(e.target.as_str()));
    }
    let refs = f
        .references
        .iter()
        .filter(|r| r.reference_name == "probe")
        .collect::<Vec<_>>();
    assert_eq!(refs.len(), 2);
    assert_ne!(refs[0].from_node_id, refs[1].from_node_id);
}
#[test]
fn invalid_inputs_are_bounded_and_do_not_create_phantom_links() {
    for (p, s, l) in [
        ("X.vue", "<script type='unfinished", "vue"),
        (
            "X.xml",
            "<project><![CDATA[<select id='not-a-tag'></select>]]></project>",
            "xml",
        ),
        ("templates/x.json", "{broken", "liquid"),
        ("X.razor", "@code { \"bad\": ", "razor"),
        ("X.liquid", "{% comment %}{% render 'ghost' %}", "liquid"),
    ] {
        let f = extract(p, s, l).unwrap();
        assert!(f.references.is_empty(), "{p}");
        assert!(f.nodes.len() <= 1, "{p}");
    }
    assert_eq!(detect_language("config/settings.json", "{}"), None);
    assert_eq!(
        detect_language("x/templates/customers/login.JSON", "{}"),
        Some("liquid")
    );
    assert_eq!(detect_language("nested/conf/routes", ""), Some("yaml"));
    assert_eq!(detect_language("x/blank.cfs", ""), Some("cfscript"));
}
#[test]
fn cross_scope_cf_query_literals_and_script_paths() {
    let s="<cfcomponent>\n<cffunction name='one'><cfquery>SELECT 'notACall()' WHERE id=#lookup()#</cfquery></cffunction>\n<cffunction name='two'><cfscript>record();</cfscript></cffunction>\n</cfcomponent>";
    let f = extract("x.cfc", s, "cfml").unwrap();
    let owner = |name: &str| &f.nodes.iter().find(|n| n.name == name).unwrap().id;
    let r = f
        .references
        .iter()
        .find(|r| r.reference_name == "lookup")
        .unwrap();
    assert_eq!(&r.from_node_id, owner("one"));
    assert_eq!((r.line, r.column), at(s, "lookup()"));
    let r = f
        .references
        .iter()
        .find(|r| r.reference_name == "record")
        .unwrap();
    assert_eq!(&r.from_node_id, owner("two"));
    assert!(!f.references.iter().any(|r| r.reference_name == "notACall"));
    let b = "\u{feff}/* comment */\n component { public function get() { return calc(); } }";
    let f = extract("Bills.cfm", b, "cfml").unwrap();
    assert!(f
        .nodes
        .iter()
        .any(|n| n.kind == "class" && n.name == "Bills"));
    assert!(f.references.iter().any(|r| r.reference_name == "calc"));
}
#[test]
fn module_ranges_do_not_treat_data_styles_external_files_or_comments_as_code() {
    let source="---\nimport { Price } from './prices'\n---\n<style>fake import</style><!-- <script>bad</script> --><script type='application/json'>not code</script><script src='x.js'></script><script lang=ts>import { format } from './format'</script>";
    let modules = cg_extract::embedded_modules(source, "astro");
    let values: Vec<_> = modules
        .iter()
        .map(|(l, r)| (*l, source[r.clone()].trim()))
        .collect();
    assert_eq!(
        values,
        vec![
            ("typescript", "import { Price } from './prices'"),
            ("typescript", "import { format } from './format'")
        ]
    );
    assert!(cg_extract::embedded_modules(source, "twig").is_empty());
}
#[test]
fn config_values_are_never_metadata_even_when_multiline_or_text_looks_like_a_key() {
    let conf = r#""special:key":
    leaf: true
credential: |
  private-value: other
enabled: yes
"#;
    let f = extract("bootstrap.yml", conf, "yaml").unwrap();
    let keys: Vec<_> = f.nodes.iter().map(|n| n.qualified_name.as_str()).collect();
    assert_eq!(keys, vec!["special:key.leaf", "credential", "enabled"]);
    assert!(!serde_json::to_string(&f).unwrap().contains("private-value"));
    let p = extract(
        "application.properties",
        "password=one\\\n  private-value=tail\nmode=active",
        "properties",
    )
    .unwrap();
    assert_eq!(p.nodes.len(), 2);
    assert!(!serde_json::to_string(&p).unwrap().contains("private-value"));
    let l=extract("data.liquid","{% schema %}{bad}{% endschema %}\n{% schema %}{\"name\":{\"en\":\"Translated\"},\"settings\":[\"private-value\"]}{% endschema %}","liquid").unwrap();
    assert!(l.nodes.iter().any(|n| n.name == "schema"));
    assert!(l.nodes.iter().any(|n| n.name == "Translated"));
    assert!(!serde_json::to_string(&l).unwrap().contains("private-value"));
}
#[test]
fn no_cross_scope_imports_from_invisible_components() {
    fn visible(s: &str, l: &str) -> Vec<String> {
        cg_extract::embedded_component_bindings(s, l)
            .iter()
            .map(|(_, r)| s[r.clone()].trim().to_owned())
            .collect()
    }
    let vue = "<script title='setup'>ordinary</script><script setup lang='ts'>visible</script>";
    assert_eq!(visible(vue, "vue"), ["visible"]);
    let svelte="<script context='module'>server</script><script module>shared</script><script>instance</script>";
    assert_eq!(visible(svelte, "svelte"), ["instance"]);
    let astro = "---\nfrontmatter\n---\n<script>client</script>";
    assert_eq!(visible(astro, "astro"), ["frontmatter"]);
    assert!(visible("<script>client</script>", "astro").is_empty());
}
#[test]
fn template_syntax_negatives_for_incomplete_markup_and_nondeclarations() {
    let a="\n---\n  \n---\n<Styles/><script src='external.js'></script><script lang='coffee'>outside()</script><script/><script>   </script><style></foo></style>";
    let f = extract("Test.astro", a, "astro").unwrap();
    assert!(f.references.iter().any(|r| r.reference_name == "Styles"));
    assert!(!f.references.iter().any(|r| r.reference_name == "outside"));
    assert!(f.diagnostics.is_empty());
    let f = extract(
        "Malformed.svelte",
        "<x /><script> unfinished '<Fake/>'",
        "svelte",
    )
    .unwrap();
    assert!(!f.references.iter().any(|r| r.reference_name == "Fake"));
    let s =
        "<Thing attr={ok(/*a*/ nested(\"x\\\"()\", {field: `notCall()`}))}/>{#if fictional()}{/if}";
    let f = extract("Nested.svelte", s, "svelte").unwrap();
    let names: Vec<_> = f
        .references
        .iter()
        .map(|r| r.reference_name.as_str())
        .collect();
    for n in ["Thing", "ok", "nested"] {
        assert!(names.contains(&n), "{names:?}")
    }
    for n in ["notCall", "fictional"] {
        assert!(!names.contains(&n), "{names:?}")
    }
}
#[test]
fn explicit_cf_dialects_can_express_interfaces_functions_and_hash_calls() {
    let f = extract(
        "Pay.cfs",
        "// note\ninterface { public function token(); }",
        "cfscript",
    )
    .unwrap();
    assert!(f
        .nodes
        .iter()
        .any(|n| n.name == "Pay" && n.kind == "interface"));
    let f = extract("Ops.cfs", "function build(){return run();}", "cfscript").unwrap();
    assert!(f
        .nodes
        .iter()
        .any(|n| n.name == "build" && n.kind == "function"));
    let f = extract(
        "plain.cfm",
        "<cffunction name='free'><cfquery>SELECT #run()#</cfquery></cffunction>",
        "cfml",
    )
    .unwrap();
    assert!(f
        .nodes
        .iter()
        .any(|n| n.name == "free" && n.kind == "function"));
    let f = extract("inline", "SELECT #ctx.next().read()#", "cfquery").unwrap();
    assert!(f.references.iter().any(|r| r.reference_name == "ctx.next"));
    assert!(f.references.iter().any(|r| r.reference_name == "read"));
}
#[test]
fn namespaced_mappers_do_not_interpret_either_sql_text_or_nonmapper_roots_as_calls() {
    let xml="<sqlMap><select id='local'>SELECT 'literal'</select><select id='ignored'/>\n<statement id='pkg.read' parameterType='Input' resultType='Output' databaseId='pg'><include refid='Shared.cols'/></statement></sqlMap>";
    let f = extract("new.xml", xml, "xml").unwrap();
    let node = f.nodes.iter().find(|n| n.name == "read").unwrap();
    assert_eq!(
        node.signature.as_deref(),
        Some("STATEMENT param=Input result=Output databaseId=pg")
    );
    assert!(!f.nodes.iter().any(|n| n.name == "ignored"));
    assert!(f.nodes.iter().any(|n| n.qualified_name == "local"));
    assert!(f
        .references
        .iter()
        .any(|r| r.reference_name == "Shared::cols"));
    assert_eq!(
        extract("plain.xml", "<mapper namespace='foo'/>", "xml")
            .unwrap()
            .nodes
            .len(),
        1
    );
    let s="<sqlMap><sql id='frag'>SELECT 1</sql><select id='use'><include refid='frag'/></select></sqlMap>";
    assert!(extract("n.xml", s, "xml")
        .unwrap()
        .references
        .iter()
        .any(|r| r.reference_name == "frag"));
}
#[test]
fn static_routes_reject_missing_handlers_and_config_ignores_nonkeys() {
    let routes = "GET /bad notQualified\nPOST /ok p.Home.run()\n?";
    let p = extract("conf/routes", routes, "yaml").unwrap();
    assert_eq!(p.nodes.len(), 1);
    assert_eq!(p.references[0].reference_name, "Home.run");
    let drupal = "events.home:\n path: '/e'\n _form: 'FormX'\n _entity_list: user\n";
    let p = extract("events.routing.yml", drupal, "yaml").unwrap();
    assert_eq!(p.nodes[0].name, "/e");
    assert_eq!(p.references.len(), 2);
    let f = extract(
        "application.yaml",
        "a:\n x: 1\n---\nb: 2\n- list\ninvalid\n: blank\n",
        "yaml",
    )
    .unwrap();
    assert_eq!(
        f.nodes
            .iter()
            .map(|n| &n.qualified_name)
            .collect::<Vec<_>>(),
        ["a.x", "b"]
    );
    let p = extract(
        "application.properties",
        "a\\:b=1\n! ignored\ninvalid\n=empty",
        "properties",
    )
    .unwrap();
    assert_eq!(p.nodes.len(), 1);
}
