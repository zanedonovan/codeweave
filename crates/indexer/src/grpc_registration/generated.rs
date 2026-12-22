//! Validate the stable unary shapes emitted by protoc-gen-go-grpc 1.5.x. The
//! header, filename or method spellings alone are never evidence of registration.
use super::{go::*, *};
fn map<'a>(lit: Node<'a>, src: &str) -> Option<BTreeMap<String, Node<'a>>> {
    if lit.kind() != "literal_value" {
        return None;
    }
    let mut out = BTreeMap::new();
    for field in children(lit) {
        if field.kind() != "keyed_element" {
            return None;
        }
        let mut v = children(field);
        let k = atom(one(v.next()?)?, src)?;
        let value = one(v.next()?)?;
        if v.next().is_some() || out.insert(k, value).is_some() {
            return None;
        }
    }
    Some(out)
}
fn named<'a, 's>(nodes: &'s [Node<'a>], name: &str, s: &str) -> Option<Node<'a>> {
    let mut v = nodes
        .iter()
        .copied()
        .filter(|n| f(*n, "name").is_some_and(|x| text(x, s) == name));
    let n = v.next()?;
    v.next().is_none().then_some(n)
}
fn binding(im: &Imports, package: &str) -> Option<String> {
    let mut a = im.iter().filter(|(_, p)| p.as_str() == package);
    let name = a.next()?.0;
    a.next().is_none().then(|| name.clone())
}
fn descriptor<'a>(
    def: Node<'a>,
    s: &str,
    im: &Imports,
) -> Option<(String, String, BTreeMap<String, String>)> {
    let name = atom(f(def, "name")?, s)?;
    let prefix = name.strip_suffix("_ServiceDesc")?;
    let iface = format!("{prefix}Server");
    let grpc = binding(im, GRPC)?;
    let composite = one(f(def, "value")?)?;
    let t = ty(f(composite, "type")?, s, im)?;
    if t.package.as_deref() != Some(GRPC) || t.name != "ServiceDesc" || t.pointer {
        return None;
    }
    let fields = map(f(composite, "body")?, s)?;
    let service = literal(*fields.get("ServiceName")?, s)?;
    if service.rsplit('.').next() != Some(prefix)
        || !service
            .split('.')
            .all(|c| !c.is_empty() && c.chars().all(|v| v == '_' || v.is_ascii_alphanumeric()))
    {
        return None;
    }
    if tokens(*fields.get("HandlerType")?, s) != word_tokens(&format!("(*{iface})(nil)"))
        || tokens(*fields.get("Streams")?, s) != word_tokens(&format!("[]{grpc}.StreamDesc{{}}"))
    {
        return None;
    }
    let methods = fields.get("Methods")?;
    if tokens(f(*methods, "type")?, s) != word_tokens(&format!("[]{grpc}.MethodDesc")) {
        return None;
    }
    let mut out = BTreeMap::new();
    for e in children(f(*methods, "body")?) {
        let kv = map(one(e)?, s)?;
        if kv.len() != 2 {
            return None;
        }
        let m = literal(*kv.get("MethodName")?, s)?;
        let h = atom(*kv.get("Handler")?, s)?;
        if out.insert(m, h).is_some() {
            return None;
        }
    }
    (!out.is_empty()).then_some((service, iface, out))
}
fn service_for(
    def: Node,
    s: &str,
    g: &GraphFile,
    im: &Imports,
    funcs: &[Node],
    types: &[Node],
) -> Option<Service> {
    let (name, iface, table) = descriptor(def, s, im)?;
    let prefix = iface.strip_suffix("Server")?;
    let grpc = binding(im, GRPC)?;
    let ctx = binding(im, "context")?;
    let iface_type = f(named(types, &iface, s)?, "type")?;
    if iface_type.kind() != "interface_type" {
        return None;
    }
    let mut sigs = BTreeMap::new();
    let mut marker = false;
    for m in children(iface_type) {
        if m.kind() != "method_elem" && m.kind() != "method_spec" {
            return None;
        }
        let k = atom(f(m, "name")?, s)?;
        if k == format!("mustEmbedUnimplemented{iface}") {
            if marker || tokens(m, s) != word_tokens(&format!("{k}()")) {
                return None;
            }
            marker = true;
            continue;
        }
        let (req, res) = unary(m, s, im)?;
        if req.package.is_some()
            || res.package.is_some()
            || sigs.insert(k, (req.name, res.name)).is_some()
        {
            return None;
        }
    }
    if !marker || sigs.len() != table.len() {
        return None;
    }
    let reg = named(funcs, &format!("Register{iface}"), s)?;
    // Native tokens, not substring matches: comments, nested fake register
    // calls, parameter shadowing and mismatched descriptors cannot satisfy this.
    let setup=format!("func Register{iface}(s {grpc}.ServiceRegistrar, srv {iface}) {{ if t, ok := srv.(interface{{ testEmbeddedByValue() }}); ok {{ t.testEmbeddedByValue() }} s.RegisterService(&{prefix}_ServiceDesc, srv) }}");
    if tokens(reg, s) != word_tokens(&setup) {
        return None;
    }
    let descriptor_name = format!("{prefix}_ServiceDesc");
    let mut uses = each(reg).filter(|n| n.kind() == "identifier" && text(*n, s) == descriptor_name);
    let at = uses.next()?.start_byte();
    if uses.next().is_some() {
        return None;
    }
    let mut entries = vec![];
    for (rpc, handler) in table {
        let (request, response) = sigs.remove(&rpc)?;
        let fun = named(funcs, &handler, s)?;
        let vars = format!("{prefix}_{rpc}_FullMethodName");
        let expected=format!("func {handler}(srv interface{{}}, ctx {ctx}.Context, dec func(interface{{}}) error, interceptor {grpc}.UnaryServerInterceptor) (interface{{}}, error) {{
           in := new({request})
           if err := dec(in); err != nil {{ return nil,err }}
           if interceptor == nil {{ return srv.({iface}).{rpc}(ctx,in) }}
           info := &{grpc}.UnaryServerInfo{{Server:srv,FullMethod:{vars},}}
           handler := func(ctx {ctx}.Context, req interface{{}}) (interface{{}},error) {{return srv.({iface}).{rpc}(ctx,req.(*{request}))}}
           return interceptor(ctx,in,info,handler) }}");
        if tokens(fun, s) != word_tokens(&expected) {
            return None;
        }
        entries.push(Rpc {
            name: rpc,
            request,
            response,
            adapter: row(g, "function", &handler, fun)?,
        });
    }
    Some(Service {
        name,
        interface: iface,
        descriptor: descriptor_name,
        trusted_offsets: [f(def, "name")?.start_byte(), at],
        entries,
    })
}
pub(super) fn service(root: Node, s: &str, g: &GraphFile, im: &Imports) -> Vec<Service> {
    let funcs = children(root)
        .filter(|n| n.kind() == "function_declaration")
        .collect::<Vec<_>>();
    let types = children(root)
        .filter(|n| n.kind() == "type_declaration")
        .flat_map(children)
        .filter(|n| n.kind() == "type_spec")
        .collect::<Vec<_>>();
    children(root)
        .filter(|n| n.kind() == "var_declaration")
        .flat_map(children)
        .filter(|n| n.kind() == "var_spec")
        .filter_map(|def| service_for(def, s, g, im, &funcs, &types))
        .collect()
}
