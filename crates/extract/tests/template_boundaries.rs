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
    assert!(p.references.is_empty(), "handler keys must belong to defaults");
    for handler in ["_form","_entity_form","_entity_list","_entity_view","_controller"] {
        let src=format!("events.home:\n  path: '/e'\n  defaults:\n    {handler}: selected.handler\n");
        let p=extract("events.routing.yml",&src,"yaml").unwrap();
        assert_eq!(p.nodes[0].name,"/e");
        assert_eq!(p.references.len(),1);
        assert_eq!(p.references[0].reference_name,"selected.handler");
    }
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
        // Preserve the complete first document. The second mixes an invalid
        // top-level mapping and sequence; recover no keys from malformed YAML.
        ["a.x"]
    );
    let p = extract(
        "application.properties",
        "a\\:b=1\n! ignored\ninvalid\n=empty",
        "properties",
    )
    .unwrap();
    assert_eq!(p.nodes.len(), 1);
}
#[test]
fn broken_liquid_and_shopify_inputs_do_not_turn_user_data_into_paths() {
    for s in [
        "{% partial",
        "{% comment %}{%",
        "{% render 'missing %}",
        "{% include '' %}",
        "{% render %}",
        "{% assign missing %}",
        "{% if discount %}",
        "{% schema %}{bad",
    ] {
        let f = extract("a.liquid", s, "liquid").unwrap();
        assert_eq!(f.nodes.len(), 1, "{s}");
        assert!(f.references.is_empty(), "{s}");
    }
    for json in [
        "{}",
        "{\"sections\":null}",
        "{\"sections\":{\"ghost\":{\"type\":3},\"missing\":{},\"other\":42}}",
    ] {
        let f = extract("sections/group.json", json, "liquid").unwrap();
        assert_eq!(f.nodes.len(), 1);
        assert!(f.references.is_empty());
    }
    assert_eq!(
        detect_language("sections/deep/group.json", ""),
        Some("liquid")
    );
    let f = extract(
        "r.liquid",
        "{% include 'tile' %}{% include 'tile' %}{% render 'tile' %}",
        "liquid",
    )
    .unwrap();
    let imports: Vec<_> = f
        .nodes
        .iter()
        .filter(|n| n.kind == "import" && n.name == "tile")
        .collect();
    assert_eq!(imports.len(), 3);
    assert_eq!(
        imports
            .iter()
            .map(|n| &n.id)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        3
    );
    assert_eq!(f.references.len(), 3);
}
#[test]
fn rule_specific_config_and_route_malformed_shapes_fail_closed() {
    assert_eq!(detect_language("foo/billing.routes", ""), Some("yaml"));
    for p in ["nested/conf/routes", "foo/billing.routes"] {
        let f = extract(p, "# unused\nGET /ok p.Billing.list()", "yaml").unwrap();
        assert_eq!(f.references[0].reference_name, "Billing.list");
    }
    let xml="<sqlMap><unknown><ignored/></unknown><select>skip</select><select id='ok'><where>x</where><include/><include refid='shared'/></select></sqlMap>";
    let f = extract("route.xml", xml, "xml").unwrap();
    assert_eq!(f.nodes.iter().filter(|n| n.kind == "method").count(), 1);
    assert_eq!(f.references.len(), 1);
    let yaml="\n# example\nempty: # header\n  real: true\nblock: >\n\n  code: is-not-a-key\nother: ok\n\"a\\\"b:c\": leaf\n";
    let p = extract("application.yml", yaml, "yaml").unwrap();
    assert!(p.nodes.iter().any(|n| n.qualified_name == "empty.real"));
    assert!(p.nodes.iter().any(|n| n.qualified_name == "a\\\"b:c"));
    assert!(!p.nodes.iter().any(|n| n.name == "code"));
    let d="not-a-key\n# comment:\nshop:\n path: '/entity'\n _entity_form: x.a\n _entity_list: x.b\n _entity_view: x.c\n _form: x.d\n _controller: x.e\n _form: ''\n _entity_form: ''\n _entity_list: ''\n _entity_view: ''\n _controller: ''\n methods: PUT\n methods: [GET\n";
    let f = extract("shop.routing.yml", d, "yaml").unwrap();
    assert!(f.nodes.is_empty() && f.references.is_empty(), "malformed YAML is not a route");
}
#[test]
fn source_position_and_suppression_cover_directives_bare_names_and_malformed_attributes() {
    let s="@inherits List<Shop.Row>\n@typeof(Billing.Rate)\n@typeof(lowercase)\n<Grid TItem='Shop.Entry' TModel='RowModel' />\n@code { public int Get() { return Fetch(); } }\n";
    let f = extract("Rate.razor", s, "razor").unwrap();
    let names = f
        .references
        .iter()
        .map(|r| r.reference_name.as_str())
        .collect::<Vec<_>>();
    for typ in ["Rate", "List", "Row", "Entry", "RowModel", "Grid", "Fetch"] {
        assert!(names.contains(&typ), "{names:?}");
    }
    assert!(!names.contains(&"lowercase"));
    let rr = f
        .references
        .iter()
        .find(|r| r.reference_name == "Fetch")
        .unwrap();
    assert_eq!((rr.line, rr.column), at(s, "Fetch()"));
    let s="before <3 <abc<Good/> <script lang=>notModule</script><script/>\n{_root .value} {foo  (1)} { // bogus()\n real() } {notify(/* block */ 2)} {missing";
    let p = extract("Scope.svelte", s, "svelte").unwrap();
    let names = p
        .references
        .iter()
        .map(|r| r.reference_name.as_str())
        .collect::<Vec<_>>();
    for n in ["Good", "foo", "real", "notify"] {
        assert!(names.contains(&n), "{names:?}")
    }
    for n in ["bogus", "missing", "notModule"] {
        assert!(!names.contains(&n), "{names:?}")
    }
    let strange = "<script>let x='</scriptPrefix>'; let y='</style>';\n</script >\n<Good/>";
    let f = extract("X.svelte", strange, "svelte").unwrap();
    assert!(f.references.iter().any(|r| r.reference_name == "Good"));
    let q = extract(
        "NoFront.astro",
        "<X/> {name} { // unfinished comment without newline",
        "astro",
    )
    .unwrap();
    assert!(q.references.iter().any(|r| r.reference_name == "X"));
    let s = "<Thing attr={unfinished\"";
    let f = extract("b.svelte", s, "svelte").unwrap();
    assert!(f.references.is_empty());
}
#[test]
fn incomplete_cf_components_still_keep_named_scopes_without_fabricated_targets() {
    let src="<cfcomponent><cffunction returntype='string'></cffunction><cffunction name access='private'></cffunction><cfscript>missing(); arr[0]();</cfscript>";
    let p = extract("broken.cfc", src, "cfml").unwrap();
    assert_eq!(p.nodes.iter().filter(|n| n.kind == "method").count(), 0);
    assert!(p
        .nodes
        .iter()
        .any(|n| n.name == "broken" && n.kind == "class"));
    assert!(p.references.iter().any(|r| r.reference_name == "missing"));
    assert!(p.references.iter().all(|r| r.reference_name != "arr"));
}
#[test]
fn nonstandard_markup_never_widens_tag_or_import_scope() {
    let s="<script =random / title ='x' setup >visible</script> <script lang='coffee'>ignored</script><script lang='ts'/>";
    let b = cg_extract::embedded_component_bindings(s, "vue");
    assert_eq!(b.len(), 1);
    assert_eq!(&s[b[0].1.clone()], "visible");
    let r=extract("Generic.razor","<script>t()</script><Grid TKey='x + y' TView_='Wrong' Attr='TPhantom=\"WrongAgain\"' TEntry='ok.Entry'/>","razor").unwrap();
    let names = r
        .references
        .iter()
        .map(|r| r.reference_name.as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"Entry"));
    assert!(!names.contains(&"Wrong"));
    assert!(!names.contains(&"WrongAgain"));
    let f = extract("x.astro", "---\nimport Broken from './x'\n<Almost", "astro").unwrap();
    assert!(!f.nodes.iter().any(|n| n.kind == "import"));
    assert!(!f.references.iter().any(|r| r.reference_name == "Almost"));
    let f = extract(
        "x.svelte",
        "{ $effect(foo) } { if(ok) } { price$ (1) } { group.mark(6) }",
        "svelte",
    )
    .unwrap();
    let names = f
        .references
        .iter()
        .map(|r| r.reference_name.as_str())
        .collect::<Vec<_>>();
    assert!(!names.contains(&"$effect"));
    assert!(!names.contains(&"if"));
    assert!(names.contains(&"price$"));
    assert!(names.contains(&"group.mark"));
    let f=extract("x.xml","<mapper namespace='T'><procedure id='skip'>x</procedure><select id='ok'>x</select></mapper>","xml").unwrap();
    assert_eq!(f.nodes.len(), 2);
}

#[test]
fn config_identity_comes_from_keys_not_multiline_values_or_unsafe_syntax() {
    fn check(lang:&str,path:&str,src:&str,expected:&[&str]) {
        let f=extract(path,src,lang).unwrap();
        let mut keys:Vec<_>=f.nodes.iter().filter(|n|n.kind=="constant").map(|n|n.qualified_name.as_str()).collect();
        keys.sort();assert_eq!(keys,expected);
        for n in f.nodes.iter().filter(|n|n.kind=="constant"){assert_eq!(n.metadata["configKeyOrigin"],"structural-v1");}
        assert!(!serde_json::to_string(&f).unwrap().contains("CONTROL_VALUE"));
    }
    check("yaml","application.yml",
        "app:\n  token: |\n    CONTROL_VALUE: not-a-key\n  encoded: \"line one\n    CONTROL_VALUE: x\"\n  nested: {id: CONTROL_VALUE}\n  seq: [CONTROL_VALUE, {CONTROL_VALUE: value}]\n  anchored: &label CONTROL_VALUE\n  alias: *label\n---\nsecond: CONTROL_VALUE\n? [CONTROL_VALUE, complex]\n: CONTROL_VALUE\n",
        &["app.alias","app.anchored","app.encoded","app.nested.id","app.seq","app.token","second"]);
    check("yaml","bootstrap.yaml","not: [valid\nCONTROL_VALUE: nope\n",&[]);
    check("yaml","bootstrap.yml","app: |\n  ---\n  CONTROL_VALUE: here\n---\nnot: [valid\nCONTROL_VALUE: nope\n",&["app"]);
    check("yaml","application.yml","invalid: \"unterminated\n---\nCONTROL_VALUE: pretend\n",&[]);
    check("properties","application-dev.properties",
        "# comment ending in \\\r\napp.name CONTROL_VALUE=not-a-key\r\napp.key: CONTROL_VALUE\\\r\n  CONTROL_VALUE=continuation\r\nname\\:part=CONTROL_VALUE\r\ninvalid\\u003Akey=CONTROL_VALUE\r\n",
        &["app.key","app.name","name:part"]);
}

#[test]
fn cfml_literal_metadata_nested_owners_and_source_offsets() {
    let s="\u{feff}<cfcomponent name='Shown' extends='app.Base'>\r\n<cffunction name='go' access=private returntype='pkg.Type'><cfscript>function inner(){lookup();}</cfscript></cffunction>\r\n</cfcomponent>";
    let f = extract("named.cfc", s, "cfml").unwrap();
    let find = |name: &str| f.nodes.iter().find(|n| n.name == name).unwrap();
    let (class, method, helper) = (find("Shown"), find("go"), find("inner"));
    assert_eq!(method.qualified_name, "Shown::go");
    assert_eq!(
        (
            &method.metadata["visibility"],
            &method.metadata["returnType"]
        ),
        (
            &serde_json::json!("private"),
            &serde_json::json!("pkg.Type")
        )
    );
    assert_eq!(helper.kind, "function");
    for (a, b) in [(class, method), (method, helper)] {
        assert!(f
            .edges
            .iter()
            .any(|e| e.kind == "contains" && e.source == a.id && e.target == b.id));
    }
    let (l, c) = at(s, "app.Base");
    assert!(f
        .references
        .iter()
        .any(|r| r.from_node_id == class.id && (r.line, r.column) == (l, c)));
    let (l, c) = at(s, "lookup");
    assert!(f
        .references
        .iter()
        .any(|r| r.from_node_id == helper.id && (r.line, r.column) == (l, c)));
    let s="<cfcomponent extends='A' extends='B'><cffunction name='#dynamic#'><cfscript>notInComponent();</cfscript></cffunction></cfcomponent>";
    let f = extract("decoy.cfc", s, "cfml").unwrap();
    assert!(f.references.is_empty(), "{:?}", f.references);
}

#[test]
fn cfml_receiver_certificate_requires_straight_line_evidence() {
    fn hints(body: &str) -> Vec<String> {
        let s = format!("component {{ function go() {{ {body} }} }}");
        extract("Main.cfc", &s, "cfml")
            .unwrap()
            .references
            .into_iter()
            .filter(|r| r.reference_name == "x.save")
            .flat_map(|r| r.candidates)
            .collect()
    }
    assert_eq!(
        hints("var x=new svc.Service(); return x.save(1);"),
        ["cfml-component:svc.Service"]
    );
    // This previously unsupported direct literal factory is now a separate
    // source certificate; computed factories remain unsupported.
    assert_eq!(
        hints("var x=createObject('component','svc.Service'); return x.save(1);"),
        ["cfml-literal-factory:1:svc.Service"]
    );
    for s in [
        "var x=new svc.Service(); x=new decoy.Other(); return x.save(1);",
        "var x=createObject('component',componentName); return x.save(1);",
        "var x=new svc.Service(); return x.save(mutate());",
        "return x.save(1);",
    ] {
        assert!(hints(s).is_empty(), "{s}")
    }
}

#[test]
fn cfml_literal_factory_certificates_preserve_raw_shape_and_source_coordinates() {
    let source = "/* 🦀 CreateObject() */ component {\r\n /* 🐋 */ function classic(){var x=createObject(\"COMPONENT\", \"svc.One\");return x.save(1); }\r\n function modern(){var y=CreateObject('svc.Two');return y.save();} }";
    let canonical = extract("handler/Run.cfc", source, "cfml").unwrap();
    let raw = cg_extract::extract_raw("handler/Run.cfc", source, "cfml").unwrap();
    for (name, hint, owner) in [
        ("x.save", "cfml-literal-factory:1:svc.One", "classic"),
        ("y.save", "cfml-literal-factory:0:svc.Two", "modern"),
    ] {
        let r = canonical
            .references
            .iter()
            .find(|r| r.reference_name == name)
            .unwrap();
        assert_eq!(r.candidates, [hint]);
        assert_eq!((r.line, r.column), at(source, name));
        assert!(canonical
            .nodes
            .iter()
            .any(|n| n.id == r.from_node_id && n.name == owner));
        let raw_ref = raw
            .references
            .iter()
            .find(|r| r.reference_name == name)
            .unwrap();
        assert!(raw_ref.candidates.is_empty());
        assert_eq!((raw_ref.line, raw_ref.column), (r.line, r.column));
    }
    let raw_methods = raw.nodes.iter().filter(|n| n.kind == "method");
    assert!(raw_methods
        .into_iter()
        .all(|n| n.metadata["cfFactoryArity"].is_null()));
    for (body, arity) in [
        ("function work(){}", Some(0)),
        (
            "public function work(required string key, any value){}",
            Some(2),
        ),
        ("function work(any a, any A){}", None),
        ("function work(any a = 1){}", None),
        ("static function work(any a){}", None),
        ("public private function work(any a){}", None),
        ("function work(any a,/* comment */ any b){}", None),
    ] {
        let f = extract("svc/X.cfc", &format!("component {{ {body} }}"), "cfml").unwrap();
        let n = f.nodes.iter().find(|n| n.name == "work").unwrap();
        assert_eq!(n.metadata["cfFactoryArity"].as_u64(), arity, "{body}");
    }
}

#[test]
fn cfml_literal_factory_abstains_on_shadowing_dynamics_and_other_source_shapes() {
    fn hints(source: &str, path: &str) -> Vec<String> {
        extract(path, source, "cfml")
            .unwrap()
            .references
            .into_iter()
            .flat_map(|r| r.candidates)
            .filter(|c| c.starts_with("cfml-literal-factory:"))
            .collect()
    }
    let go = "function go(){ var x=CreateObject('svc.One'); return x.save(); }";
    for competing in [
        "function createOBJECT() { return 1; }",
        "function replace(){var CREATEOBJECT=other;}",
        "function replace(any CreateObject){return 1;}",
        "function replace(){var alias=createObject;}",
        "function replace(){variables[dynamicName]=other;}",
        "function replace(){var alias=variables;}",
        "function replace(){setVariable('Create' & 'Object',other);}",
        "function replace(){evaluate('dynamic');}",
        "function replace(){include 'bootstrap.cfm';}",
        "property name='createObject';",
        "variables.createObject=other;",
    ] {
        let s = format!("component {{ {competing} {go} }}");
        assert!(hints(&s, "X.cfc").is_empty(), "{s}");
    }
    for init in [
        "CreateObject('svc.' & name)",
        "CreateObject('java','svc.One')",
        "CreateObject('component','svc.One',opts)",
        "CreateObject(name='svc.One')",
        "CreateObject('#value#')",
        "CreateObject('One')",
        "CreateObject('../svc/One')",
        "CreateObject('svc..One')",
        "CreateObject('component')",
        "factory.CreateObject('svc.One')",
        "(CreateObject('svc.One'))",
    ] {
        let s = format!("component {{ function go(){{ var x={init}; return x.save(); }} }}");
        assert!(hints(&s, "X.cfc").is_empty(), "{s}");
    }
    for s in [
        format!("component extends=\"Base\" {{ {go} }}"),
        format!("interface {{ {go} }}"),
        format!("<cfcomponent><cfscript>{go}</cfscript></cfcomponent>"),
        "component {function go(){var x=CreateObject('svc.One');x=other;return x.save();}}".into(),
        "component {function go(){x=CreateObject('svc.One');return x.save();}}".into(),
        format!("component {{ function outer(){{ {go} }} }}"),
        format!("component {{ {go} "),
        format!(
            "component {{ function many() {{ {} }} {go} }}",
            "ping();".repeat(7_000)
        ),
    ] {
        assert!(
            hints(&s, "X.cfc").is_empty(),
            "unsupported authority/source shape"
        );
    }
    let yes = format!("component {{ {go} }}");
    assert_eq!(hints(&yes, "X.CFC"), ["cfml-literal-factory:0:svc.One"]);
    assert!(hints(&yes, "X.cfm").is_empty());
}

use cg_extract::certified_file_local;

#[test]
fn actual_file_local_certifiers_accept_native_tracking_and_structural_keys() {
    for (path, lang, body) in [
        ("app.yaml", "yaml", "name: test\n"),
        ("view.twig", "twig", "{{ title }}\n"),
        ("application.properties", "properties", "server.port=8080\n"),
        (
            "application-crlf.properties",
            "properties",
            "server.port=8080\r\n",
        ),
        ("application.yaml", "yaml", "service:\n  name: demo\n"),
        ("nested/view.twig", "twig", "<p>{{ item.title }}</p>\n"),
    ] {
        let graph = certified_file_local(path, body, lang).unwrap();
        assert_eq!((graph.path.as_str(), graph.language.as_str()), (path, lang));
        assert!(
            graph.source.is_none()
                && graph.references.is_empty()
                && graph.edges.is_empty()
                && graph.diagnostics.is_empty()
        );
        if path.starts_with("application") {
            assert_eq!(graph.nodes.len(), 1);
            let n = &graph.nodes[0];
            assert_eq!(n.kind, "constant");
            assert_eq!(
                n.metadata,
                serde_json::json!({"configKeyOrigin":"structural-v1"})
            );
            assert_eq!(n.signature.as_deref(), Some(n.qualified_name.as_str()));
            assert!(n.docstring.is_none() && n.scip_symbol.is_none());
        } else {
            assert!(graph.nodes.is_empty());
        }
    }
}

#[test]
fn require_actual_complete_admitted_shape_not_empty_native_output() {
    for (path, lang, body) in [
        ("app.yaml", "yaml", "x: [\n"),
        ("application.yaml", "yaml", "x: ok\n---\nx: [\n"),
        ("app.yaml", "yaml", "x: &anchor demo\ny: *anchor\n"),
        ("app.yaml", "yaml", "x: !include outside.yaml\n"),
        ("view.twig", "twig", "{% include 'outside.twig' %}\n"),
        ("view.twig", "twig", "{{ broken\n"),
        ("view.twig", "twig", "{{ item|escape }}\n"),
        ("application.properties", "properties", "x=v\\\nnext=\n"),
        ("application.properties", "properties", "ok=1\runsupported key =value\n"),
        ("conf/routes", "yaml", ""),
        ("app.routes", "yaml", ""),
        ("app.YAML", "yaml", "x: ok\n"),
        ("app.yaml", "properties", "x=y\n"),
        ("view.twig", "twig", "a\0b"),
        ("site.routing.yml", "yaml", "module.story:\n  path: '/story'\n  defaults:\n    _controller: '\\Drupal\\example\\Controller::show'\n"),
    ] {
        assert!(certified_file_local(path, body, lang).is_err(), "unexpected selected shape: {path}/{lang}");
    }
}

#[test]
fn cfml_named_import_receiver_source_certificate() {
    let body = "component { function go(required UserService svc) { return svc.save(1); } }";
    let hints = |s: &str| {
        extract("handlers/Run.cfc", s, "cfml")
            .unwrap()
            .references
            .into_iter()
            .filter(|r| r.reference_name == "svc.save")
            .flat_map(|r| r.candidates)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        hints(&format!("import svc.UserService;\n{body}")),
        ["cfml-imported-component:svc.UserService"]
    );
    assert_eq!(
        hints(&format!("IMPORT svc.UserService;\n{body}")),
        ["cfml-imported-component:svc.UserService"]
    );
    let mixed = format!("// IMPORT decoy.Fake;\n/* untouched */ iMpOrT svc.UserService;\n{body}");
    assert_eq!(hints(&mixed), ["cfml-imported-component:svc.UserService"]);
    let parsed = extract("handlers/Run.cfc", &mixed, "cfml").unwrap();
    let imports = parsed
        .nodes
        .iter()
        .filter(|n| n.kind == "import")
        .collect::<Vec<_>>();
    assert_eq!(imports.len(), 1);
    assert_eq!(
        (
            imports[0].name.as_str(),
            imports[0].start_line,
            imports[0].start_column
        ),
        ("svc.UserService", 2, 16)
    );
    assert_eq!(hints(body), ["cfml-component:UserService"]);
    assert_eq!(
        hints(&format!("import svc.Other;\n{body}")),
        ["cfml-component:UserService"]
    );
    for prefix in [
        "import svc.*;\n",
        "IMPORT svc.*;\n",
        "IMPORT svc.UserService as UserService;\n",
        "import svc.UserService;\nIMPORT other.USERSERVICE;\n",
        "import svc.UserService;\nimport other.USERSERVICE;\n",
        "import svc.UserService;\nimport svc.UserService;\n",
    ] {
        assert!(hints(&format!("{prefix}{body}")).is_empty(), "{prefix}");
    }
    let nested = format!(
        "import svc.UserService;\n{}",
        body.replace(
            "component {",
            "component { function other(){ IMPORT other.UserService; }"
        )
    );
    assert!(hints(&nested).is_empty());
    let dotted = body.replace("UserService", "svc.UserService");
    assert_eq!(hints(&dotted), ["cfml-component:svc.UserService"]);
}
