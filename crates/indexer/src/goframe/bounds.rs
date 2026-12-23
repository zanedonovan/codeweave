use super::*;
#[test]
fn route_tags_reject_duplicate_malformed_or_dynamic_values_without_guessing_http_methods() {
    for (literal, m, p) in [
        (r#"`path:"/one"`"#, "ANY", "/one"),
        (r#"`method:"put,patch" path:"/two"`"#, "PUT,PATCH", "/two"),
        (
            r#"`doc:"say \"hi\"" path:"/ok" method:"get"  `"#,
            "GET",
            "/ok",
        ),
    ] {
        assert_eq!(tag(literal), Some((m.into(), p.into())));
    }
    for literal in [
        r#"path:"/forgotten""#,
        r#"`method:"get"`"#,
        r#"`path:""`"#,
        r#"`path:"/one" path:"/two"`"#,
        r#"`path:"/x" method:"get" method:"post"`"#,
        r#"`path:"/x" method:""`"#,
        r#"`path:"/x" method:",GET"`"#,
        r#"`path:"/x" method:"get,,put"`"#,
        r#"`path:"/x" method:"get,"`"#,
        r#"`path:"/x" method:"GET 2"`"#,
        r#"`path:"\u1234"`"#,
        r#"`:"a" path:"/x"`"#,
        r#"`bad key:"a" path:"/x"`"#,
        r#"`path:"/x"method:"get"`"#,
        r#"`path:"/x`"#,
    ] {
        assert!(tag(literal).is_none(), "{literal}");
    }
}
#[test]
fn nested_go_module_root_must_be_a_whole_directory() {
    let mods = GoModules(
        [
            ("apps/api".into(), "host/api".into()),
            ("apps/api/billing".into(), "internal/bill".into()),
        ]
        .into(),
    );
    for (p, want) in [
        ("apps/api/a.go", Some("host/api")),
        ("apps/api/billing/a.go", Some("internal/bill")),
        ("apps/api/billing/v2/a.go", Some("internal/bill/v2")),
        ("apps/api/billing2/a.go", Some("host/api/billing2")),
        ("apps/apiextra/a.go", None),
    ] {
        assert_eq!(
            package_scope(&mods, p).map(|(_, m)| m).as_deref(),
            want,
            "{p}"
        );
    }
}
