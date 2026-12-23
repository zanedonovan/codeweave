use super::*;
fn php_class<'t>(n: Ast<'t>, s: &str) -> Option<Ast<'t>> {
    if n.kind() != "class_constant_access_expression" {
        return None;
    }
    let mut k = kids(n);
    let t = k.next()?;
    (t.kind() == "name" && text(k.next()?, s) == "class" && k.next().is_none()).then_some(t)
}
fn php<'t>(n: Ast<'t>, s: &str) -> Option<Hit<'t>> {
    if n.kind() != "scoped_call_expression" || text(n.child_by_field_name("scope")?, s) != "Route" {
        return None;
    }
    let method = text(n.child_by_field_name("name")?, s);
    let args = kids(n.child_by_field_name("arguments")?)
        .map(only)
        .collect::<Option<Vec<_>>>()?;
    let [path, h] = args.as_slice() else {
        return None;
    };
    let path = lit(*path, s)?;
    if method == "resource" {
        let cl = php_class(*h, s)?;
        return Some(Hit::new(
            n,
            cl,
            format!("RESOURCE /{}", path.trim_start_matches('/')),
            text(cl, s),
        ));
    }
    let v = http(method)?;
    if !path.starts_with('/') {
        return None;
    }
    let (t, name) = if h.kind() == "array_creation_expression" {
        let a = kids(*h).map(only).collect::<Option<Vec<_>>>()?;
        let [cls, act] = a.as_slice() else {
            return None;
        };
        let cl = php_class(*cls, s)?;
        let action = lit(*act, s)?;
        if !crate::resolution::ident(action) {
            return None;
        }
        (*act, format!("{}@{action}", text(cl, s)))
    } else {
        let name = lit(*h, s)?;
        let (c, m) = name.split_once('@')?;
        if !(crate::resolution::ident(c) && crate::resolution::ident(m)) {
            return None;
        }
        (*h, name.to_owned())
    };
    Some(Hit::new(n, t, format!("{v} {path}"), name))
}
fn rails<'t>(n: Ast<'t>, s: &str) -> Option<Hit<'t>> {
    if n.kind() != "call" || n.child_by_field_name("receiver").is_some() {
        return None;
    }
    let v = http(text(n.child_by_field_name("method")?, s))?;
    let a = kids(n.child_by_field_name("arguments")?).collect::<Vec<_>>();
    let (p, h) = match &a[..] {
        [pair] if pair.kind() == "pair" => (
            pair.child_by_field_name("key")?,
            pair.child_by_field_name("value")?,
        ),
        [p, pair] if pair.kind() == "pair" && text(pair.child_by_field_name("key")?, s) == "to" => {
            (*p, pair.child_by_field_name("value")?)
        }
        _ => return None,
    };
    let path = lit(p, s)?;
    let raw = lit(h, s)?;
    let (c, m) = raw.split_once('#')?;
    if !path.starts_with('/')
        || !c.split('/').all(crate::resolution::ident)
        || !crate::resolution::ident(m)
    {
        return None;
    }
    Some(Hit::new(n, h, format!("{v} {path}"), raw))
}
fn asp<'t>(n: Ast<'t>, s: &str) -> Option<Hit<'t>> {
    if n.kind() != "method_declaration" {
        return None;
    }
    let member = n.child_by_field_name("name")?;
    let al = child(n, "attribute_list")?;
    let a = only(al)?;
    let verb = http(text(a.child_by_field_name("name")?, s).strip_prefix("Http")?)?;
    let arg = only(only(child(a, "attribute_argument_list")?)?)?;
    let path = lit(arg, s)?;
    path.starts_with('/')
        .then(|| Hit::new(a, member, format!("{verb} {path}"), text(member, s)))
}
fn call(n: Ast<'_>) -> Option<(Ast<'_>, Vec<Ast<'_>>)> {
    if n.kind() != "call_expression" {
        return None;
    }
    Some((
        n.child_by_field_name("function")?,
        kids(n.child_by_field_name("arguments")?).collect(),
    ))
}
fn member<'t, 's>(f: Ast<'t>, s: &'s str) -> Option<(Ast<'t>, &'s str)> {
    if f.kind() != "field_expression" {
        return None;
    }
    Some((
        f.child_by_field_name("value")?,
        text(f.child_by_field_name("field")?, s),
    ))
}
fn handler(h: Ast<'_>) -> Option<Ast<'_>> {
    match h.kind() {
        "identifier" => Some(h),
        "scoped_identifier" => h.child_by_field_name("name"),
        _ => None,
    }
}
fn rust<'t>(n: Ast<'t>, s: &str) -> Option<Vec<Hit<'t>>> {
    let (f, argv) = call(n)?;
    let (rx, name) = member(f, s)?;
    let (init, args) = call(rx)?;
    let mut result = vec![];
    let as_hit = |mark, h, v: &str, p: &str| {
        let h = handler(h)?;
        Some(Hit::new(mark, h, format!("{v} {p}"), text(h, s)))
    };
    match (text(init, s), name, argv.as_slice()) {
        ("Router::new", "route", [path, methods]) if args.is_empty() => {
            let p = lit(*path, s)?;
            if !p.starts_with('/') {
                return None;
            }
            let mut cur = *methods;
            loop {
                let (c, a) = call(cur)?;
                let [h] = a.as_slice() else { return None };
                if let Some((base, m)) = member(c, s) {
                    result.push(as_hit(c.child_by_field_name("field")?, *h, http(m)?, p)?);
                    cur = base
                } else if c.kind() == "identifier" {
                    result.push(as_hit(c, *h, http(text(c, s))?, p)?);
                    break;
                } else {
                    return None;
                }
            }
            result.reverse();
        }
        ("App::new", "route", [path, route]) if args.is_empty() => {
            let p = lit(*path, s)?;
            let (m, h) = actix(*route, s)?;
            if !p.starts_with('/') {
                return None;
            }
            result.push(as_hit(f, h, m, p)?);
        }
        ("web::resource", "route", [route]) if args.len() == 1 => {
            let p = lit(args[0], s)?;
            if !p.starts_with('/') {
                return None;
            }
            let (m, h) = actix(*route, s)?;
            result.push(as_hit(f, h, m, p)?);
        }
        ("web::resource", "to", [h]) if args.len() == 1 => {
            let p = lit(args[0], s)?;
            if !p.starts_with('/') {
                return None;
            }
            result.push(as_hit(f, *h, "ANY", p)?);
        }
        _ => return None,
    }
    Some(result)
}
fn actix<'t>(r: Ast<'t>, s: &str) -> Option<(&'static str, Ast<'t>)> {
    let (f, h) = call(r)?;
    let [h] = h.as_slice() else { return None };
    let (base, m) = member(f, s)?;
    if m != "to" {
        return None;
    }
    let (httpcall, args) = call(base)?;
    if !args.is_empty() {
        return None;
    }
    Some((http(text(httpcall, s).strip_prefix("web::")?)?, *h))
}
pub(super) fn sites<'t>(fw: &str, n: Ast<'t>, s: &str) -> Vec<Hit<'t>> {
    match fw {
        "laravel" => php(n, s),
        "rails" => rails(n, s),
        "aspnet" => asp(n, s),
        "rust" => return rust(n, s).unwrap_or_default(),
        _ => None,
    }
    .into_iter()
    .collect()
}

#[cfg(test)]
mod tests {
    use crate::route_candidates::inspect;
    fn pairs(fw: &str, path: &str, src: &str) -> Vec<(String, String, u32, u32)> {
        let result = inspect(fw, path, src).unwrap();
        assert_eq!(result.references.len(), result.nodes.len());
        result
            .nodes
            .into_iter()
            .zip(result.references)
            .map(|(n, r)| {
                assert_eq!(n.id, r.from_node_id);
                assert_eq!(n.metadata["registrationVerified"], false);
                assert_eq!(r.reference_kind, "references");
                (n.name, r.reference_name, r.line, r.column)
            })
            .collect()
    }
    #[test]
    fn php_resource_and_class_array_have_distinct_source_coordinates() {
        let src="Route::resource('users', User::class);\nRoute::get('/users', [User::class, 'show']);\nRoute::put('/save', 'Admin@save');";
        assert_eq!(
            pairs("laravel", "routes/web.php", src),
            vec![
                ("RESOURCE /users".into(), "User".into(), 1, 25),
                ("GET /users".into(), "User@show".into(), 2, 35),
                ("PUT /save".into(), "Admin@save".into(), 3, 20)
            ]
        );
        for bad in [
            "Other::get('/p','C@m');",
            "Route::get('/p', [User::TOKEN, 'show']);",
            "Route::get('/p', [User::class, $dynamic]);",
            "Route::get('relative','A@b');",
            "Route::get('/p','A@b@c');",
            "Route::get('/p',[A::class,'b','c']);",
            "Route::resource($p, A::class);",
        ] {
            assert!(pairs("laravel", "routes/web.php", bad).is_empty(), "{bad}");
        }
    }
    #[test]
    fn rails_path_and_handler_literals_must_both_be_supported() {
        let src = "get '/items', to: 'api/items#show'\npost '/items' => 'items#create'";
        assert_eq!(
            pairs("rails", "config/routes.rb", src),
            vec![
                ("GET /items".into(), "api/items#show".into(), 1, 18),
                ("POST /items".into(), "items#create".into(), 2, 17)
            ]
        );
        for bad in [
            "router.get '/p', to: 'a#b'",
            "get url, to: 'a#b'",
            "get '/p', to: target",
            "get '/p', via: 'a#b'",
            "get 'relative', to: 'a#b'",
            "get '/p', to: 'bad//path#f'",
            "get '/p', to: 'app#'",
        ] {
            assert!(pairs("rails", "config/routes.rb", bad).is_empty(), "{bad}");
        }
    }
}
