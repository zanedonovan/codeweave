//! Bounded XML source authority for SQL maps, distinct from permissive raw
//! template extraction. No entity expansion, DTD loader or XML execution.
use super::lex::{self, Tag};
use std::collections::BTreeSet;
use std::ops::Range;

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_TAGS: usize = 32_768;
const MAX_DEPTH: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialect {
    MyBatis,
    Legacy,
}
impl Dialect {
    fn root(self) -> &'static str {
        match self {
            Self::MyBatis => "mapper",
            Self::Legacy => "sqlMap",
        }
    }
    fn statement(self, name: &str) -> bool {
        matches!(name, "select" | "insert" | "update" | "delete" | "sql")
            || (self == Self::Legacy && matches!(name, "statement" | "procedure"))
    }
}
/// Source-local, temporary declaration census, including unsupported or empty
/// IDs. All ranges refer to the unchanged UTF-8 input.
pub struct LegacyDeclaration<'s> {
    pub id: Option<&'s str>,
    pub fragment: bool,
    pub span: Range<usize>,
    pub includes: Vec<LegacyInclude<'s>>,
}
pub struct LegacyInclude<'s> {
    pub refid: &'s str,
    pub at: usize,
}
pub struct LegacySqlMap<'s> {
    pub namespace: Option<&'s str>,
    pub declarations: Vec<LegacyDeclaration<'s>>,
}
/// An apparent SQL map whose authority is not certified. Callers must not use
/// unsupported competing maps to manufacture uniqueness.
#[derive(Debug)]
pub struct UnprovenSqlMap;

fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}
fn trim(s: &str) -> &str {
    s.trim_matches(space)
}
fn xml_char(c: char) -> bool {
    matches!(c, '\t' | '\r' | '\n' | '\u{20}'..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..='\u{10ffff}')
}
fn name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || matches!(b, b'_' | b':')
}
fn name_byte(b: u8) -> bool {
    name_start(b) || b.is_ascii_digit() || matches!(b, b'.' | b'-')
}
fn xml_name(s: &str) -> bool {
    s.bytes().next().is_some_and(name_start) && s.bytes().all(name_byte)
}
fn literal_identifier(s: &str) -> bool {
    s.split('.').all(|segment| {
        !segment.is_empty()
            && segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

/// Check reference syntax, not the decoded character value. DTD definitions
/// are never consulted, so only the five XML predefined names and legal XML
/// character references can be certified.
fn text_references(mut s: &str) -> bool {
    while let Some(at) = s.find('&') {
        let Some((entity, tail)) = s[at + 1..].split_once(';') else {
            return false;
        };
        let numeric = entity
            .strip_prefix("#x")
            .map(|v| (v, 16))
            .or_else(|| entity.strip_prefix('#').map(|v| (v, 10)));
        let valid = if let Some((digits, radix)) = numeric {
            !digits.is_empty()
                && digits.bytes().all(|b| {
                    if radix == 16 {
                        b.is_ascii_hexdigit()
                    } else {
                        b.is_ascii_digit()
                    }
                })
                && u32::from_str_radix(digits, radix)
                    .ok()
                    .and_then(char::from_u32)
                    .is_some_and(xml_char)
        } else {
            matches!(entity, "amp" | "lt" | "gt" | "apos" | "quot")
        };
        if !valid {
            return false;
        }
        s = tail;
    }
    true
}
fn quoted(s: &str) -> Option<(&str, &str)> {
    let quote = s.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    s[1..].split_once(quote)
}
fn attrs(mut rest: &str) -> Option<Vec<(&str, &str)>> {
    let mut keys = BTreeSet::new();
    let mut result = Vec::new();
    while !rest.is_empty() {
        // XML attributes require a separator from the preceding name/value.
        if !rest.starts_with(space) {
            return None;
        }
        rest = rest.trim_start_matches(space);
        if rest.is_empty() {
            break;
        }
        let count = rest.bytes().take_while(|b| name_byte(*b)).count();
        let key = &rest[..count];
        if !xml_name(key) || !keys.insert(key) {
            return None;
        }
        rest = rest[count..]
            .trim_start_matches(space)
            .strip_prefix('=')?
            .trim_start_matches(space);
        let (value, tail) = quoted(rest)?;
        if value.contains('<') || !text_references(value) {
            return None;
        }
        result.push((key, value));
        rest = tail;
    }
    Some(result)
}
fn exact<'s>(attrs: &[(&str, &'s str)], key: &str) -> Option<&'s str> {
    attrs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}
fn valid_tag<'s>(tag: &Tag<'s>) -> Option<Vec<(&'s str, &'s str)>> {
    if !xml_name(tag.name) {
        return None;
    }
    if tag.closing {
        return (trim(tag.attrs).is_empty() && !tag.empty).then(Vec::new);
    }
    let raw = if tag.empty {
        tag.attrs.strip_suffix('/')?
    } else {
        tag.attrs
    };
    let attributes = attrs(raw)?;
    // The tolerant raw extractor compares attribute names case-insensitively;
    // certify only exact spellings where its output influences SQL-map links.
    if attributes.iter().any(|(key, _)| {
        ["id", "namespace", "refid", "databaseId"]
            .iter()
            .any(|expected| key.eq_ignore_ascii_case(expected) && key != expected)
    }) {
        return None;
    }
    Some(attributes)
}
fn comment(s: &str) -> Option<&str> {
    let (body, tail) = s.strip_prefix("<!--")?.split_once("-->")?;
    (!body.contains("--") && !body.ends_with('-')).then_some(tail)
}
fn gap(mut s: &str, inside: bool) -> bool {
    loop {
        let at = s.find('<').unwrap_or(s.len());
        let ordinary = &s[..at];
        if if inside {
            ordinary.contains("]]>") || !text_references(ordinary)
        } else {
            !trim(ordinary).is_empty()
        } {
            return false;
        }
        s = &s[at..];
        if s.is_empty() {
            return true;
        }
        if let Some(tail) = comment(s) {
            s = tail;
        } else if inside {
            let Some((_, tail)) = s
                .strip_prefix("<![CDATA[")
                .and_then(|v| v.split_once("]]>"))
            else {
                return false;
            };
            s = tail;
        } else {
            return false;
        }
    }
}
fn xml_decl(s: &str) -> Option<&str> {
    let (raw, tail) = s.strip_prefix("<?xml")?.split_once("?>")?;
    let attributes = attrs(raw)?;
    let mut it = attributes.into_iter();
    if it.next()? != ("version", "1.0") {
        return None;
    }
    let next = match it.next() {
        Some(("encoding", value)) if value.eq_ignore_ascii_case("UTF-8") => it.next(),
        other => other,
    };
    if !matches!(next, None | Some(("standalone", "yes" | "no"))) || it.next().is_some() {
        return None;
    }
    Some(tail)
}
fn doctype(s: &str, dialect: Dialect) -> Option<&str> {
    let s = s.strip_prefix("<!DOCTYPE")?;
    if !s.starts_with(space) {
        return None;
    }
    let s = s.trim_start_matches(space).strip_prefix(dialect.root())?;
    if !s.starts_with(space) {
        return None;
    }
    let s = s.trim_start_matches(space);
    let (public, s) = if let Some(s) = s.strip_prefix("PUBLIC") {
        if !s.starts_with(space) {
            return None;
        }
        let (public, s) = quoted(s.trim_start_matches(space))?;
        (Some(public), s)
    } else {
        (None, s.strip_prefix("SYSTEM")?)
    };
    if !s.starts_with(space) {
        return None;
    }
    let (system, tail) = quoted(s.trim_start_matches(space))?;
    let supported = match dialect {
        Dialect::MyBatis => {
            matches!(public, None | Some("-//mybatis.org//DTD Mapper 3.0//EN"))
                && matches!(
                    system,
                    "http://mybatis.org/dtd/mybatis-3-mapper.dtd"
                        | "https://mybatis.org/dtd/mybatis-3-mapper.dtd"
                )
        }
        Dialect::Legacy => {
            // Historical declaration spelling is retained as source syntax.
            // Newer iBATIS2 resolvers may reject it offline. No runtime claim.
            matches!(
                (public, system),
                (
                    None | Some("-//ibatis.apache.org//DTD SQL Map 2.0//EN"),
                    "https://ibatis.apache.org/dtd/sql-map-2.dtd"
                ) | (
                    None | Some("-//iBATIS.com//DTD SQL Map 2.0//EN"),
                    "http://ibatis.apache.org/dtd/sql-map-2.dtd"
                )
            )
        }
    };
    supported.then_some(tail.trim_start_matches(space).strip_prefix('>')?)
}
fn preamble(mut s: &str, dialect: Dialect) -> bool {
    s = s.strip_prefix('\u{feff}').unwrap_or(s);
    if s.starts_with("<?xml") {
        let Some(tail) = xml_decl(s) else {
            return false;
        };
        s = tail;
    }
    let mut seen_doctype = false;
    loop {
        s = s.trim_start_matches(space);
        if s.is_empty() {
            return true;
        }
        if let Some(tail) = comment(s) {
            s = tail;
        } else if !seen_doctype {
            let Some(tail) = doctype(s, dialect) else {
                return false;
            };
            seen_doctype = true;
            s = tail;
        } else {
            return false;
        }
    }
}

/// A quick conservative test for an apparent declaration element. Resource
/// references in a framework's configuration root are not map declarations.
fn apparent_root(src: &str, dialect: Dialect) -> bool {
    let pattern = format!("<{}", dialect.root());
    src.match_indices(&pattern).any(|(at, tag)| {
        let tail = &src[at + tag.len()..];
        tail.is_empty() || tail.starts_with(space) || tail.starts_with(['>', '/'])
    })
}
fn inspect<'s>(
    src: &'s str,
    dialect: Dialect,
    markup: lex::Markup<'s>,
) -> Option<LegacySqlMap<'s>> {
    if !src.chars().all(xml_char) {
        return None;
    }
    if markup.tags.len() > MAX_TAGS {
        return None;
    }
    let mut tags = markup.tags.into_iter();
    let root = tags.next()?;
    if root.name != dialect.root()
        || root.closing
        || root.empty
        || !preamble(&src[..root.span.start], dialect)
    {
        return None;
    }
    let root_attrs = valid_tag(&root)?;
    let namespace = exact(&root_attrs, "namespace");
    if dialect == Dialect::MyBatis && namespace.is_none_or(str::is_empty) {
        return None;
    }
    // Unknown legacy root attributes could change interpretation; preserve
    // raw facts but do not use that document as qualified authority.
    if dialect == Dialect::Legacy
        && root_attrs
            .iter()
            .any(|(k, _)| !matches!(*k, "namespace" | "xmlns:fo"))
    {
        return None;
    }
    let mut stack = vec![root.name];
    let mut end = root.span.end;
    let mut current: Option<LegacyDeclaration<'_>> = None;
    let mut declarations = Vec::new();
    for tag in tags {
        if stack.is_empty() || !gap(&src[end..tag.span.start], stack.len() > 1) {
            return None;
        }
        let at = tag.span.start;
        end = tag.span.end;
        let attributes = valid_tag(&tag)?;
        if tag.closing {
            if stack.pop() != Some(tag.name) {
                return None;
            }
            if stack.len() == 1 {
                if let Some(mut item) = current.take() {
                    item.span.end = end;
                    declarations.push(item);
                }
            }
        } else {
            if dialect.statement(tag.name) {
                if stack.len() != 1 {
                    return None;
                }
                if dialect == Dialect::Legacy {
                    let item = LegacyDeclaration {
                        id: exact(&attributes, "id"),
                        fragment: tag.name == "sql",
                        span: at..end,
                        includes: vec![],
                    };
                    if tag.empty {
                        declarations.push(item);
                    } else {
                        current = Some(item);
                    }
                }
            } else if dialect == Dialect::Legacy && stack.len() == 2 && tag.name == "include" {
                if let Some(decl) = current.as_mut().filter(|d| !d.fragment) {
                    if tag.empty && attributes.len() == 1 {
                        if let Some(refid) =
                            exact(&attributes, "refid").filter(|s| literal_identifier(s))
                        {
                            decl.includes.push(LegacyInclude { refid, at });
                        }
                    }
                }
            }
            if !tag.empty {
                if stack.len() >= MAX_DEPTH {
                    return None;
                }
                stack.push(tag.name);
            }
        }
    }
    if !stack.is_empty() || !gap(&src[end..], false) {
        return None;
    }
    Some(LegacySqlMap {
        namespace,
        declarations,
    })
}

fn authority(src: &str, dialect: Dialect) -> Result<Option<LegacySqlMap<'_>>, UnprovenSqlMap> {
    if !apparent_root(src, dialect) {
        return Ok(None);
    }
    if src.len() > MAX_BYTES {
        return Err(UnprovenSqlMap);
    }
    let markup = lex::scan(src, 0);
    // A resource reference inside the configuration root is not a fragment
    // declaration. Ordinary comments or CDATA in another observed root also
    // cannot supply a competing registration. If there is a real apparent
    // declaration tag or an incomplete possible root, fail closed.
    if let Some(first) = markup.tags.first() {
        let prefix = &src[..first.span.start];
        if first.name != dialect.root()
            && apparent_root(prefix, dialect)
            && !preamble(prefix, dialect)
        {
            return Err(UnprovenSqlMap);
        }
        let config = match dialect {
            Dialect::Legacy => "sqlMapConfig",
            Dialect::MyBatis => "configuration",
        };
        if first.name == config && !first.closing {
            return Ok(None);
        }
        if first.name != dialect.root()
            && !markup
                .tags
                .iter()
                .any(|tag| tag.name == dialect.root() && !tag.closing)
        {
            return Ok(None);
        }
    }
    inspect(src, dialect, markup)
        .map(Some)
        .ok_or(UnprovenSqlMap)
}
/// Verify one balanced, unprefixed mapper and wholly consumed source markup.
/// Err distinguishes a possible competing map whose authority is unproven.
pub fn mybatis_mapper_authority(src: &str) -> Result<Option<&str>, UnprovenSqlMap> {
    authority(src, Dialect::MyBatis).map(|map| map.and_then(|m| m.namespace))
}
pub fn mybatis_mapper_namespace(src: &str) -> Option<&str> {
    mybatis_mapper_authority(src).ok().flatten()
}

/// Certify a legacy map or retain a conservative unknown observation when
/// source could be a map but its bounded XML authority cannot be established.
pub fn legacy_sql_map(src: &str) -> Result<Option<LegacySqlMap<'_>>, UnprovenSqlMap> {
    authority(src, Dialect::Legacy)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wholly_consumed_mapper_preserves_opaque_and_character_data_only() {
        let start = "<mapper namespace='p.X'><sql id='cols'>c</sql><select id='get'><include refid='cols'/>";
        for body in [
            " x &lt; 4 &amp; &#x1f680; &#13;",
            "<![CDATA[<fake>&bad; <!-- <include refid='decoy'/> -->]]>",
            "<!-- valid fake <include refid='decoy'/> -->",
            "<where>ok</where>",
        ] {
            let src = format!("{start}{body}</select></mapper>");
            assert_eq!(mybatis_mapper_namespace(&src), Some("p.X"), "{src}");
        }
        for body in [
            "<bad <>",
            "x &unknown;",
            "x &",
            "&#xD800;",
            "&#0;",
            "&#-1;",
            "&#x;",
            "&#x110000;",
            "]]>",
            "<!-- bad -- comment -->",
            "<!-- bad --->",
            "<![CDATA[unclosed",
            "<!-- unclosed",
            "<?processing instruction?>",
            "<!DOCTYPE mapper SYSTEM 'hidden'>",
            "<include refid='cols' refid='other'/>",
            "<include REFID='cols'/>",
            "<include refid=cols/>",
            "<include refid='cols'x='bad'/>",
            "<include refid='cols' / >",
            "<include refid='literal<bad'/>",
            "<$bad/>",
            "<bad rt='\u{b}'/>",
            "<bad a='&unknown;'/>",
            "<select id='inner'/>",
            "</select attr='bad'><select id='get'>",
        ] {
            let src = format!("{start}{body}</select></mapper>");
            assert_eq!(mybatis_mapper_namespace(&src), None, "{src}");
        }
        assert_eq!(
            mybatis_mapper_namespace("<mapper namespace='p.X'>stray<sql id='x'>c</sql></mapper>"),
            None
        );
    }
    #[test]
    fn exact_prolog_and_root_boundaries() {
        let root = "<mapper namespace='p.X'><select id='get'>x</select></mapper>";
        for prefix in [
            "",
            "\u{feff}<?xml version='1.0' encoding='utf-8' standalone='no'?>\r\n<!-- before -->\n",
            "<!DOCTYPE mapper SYSTEM 'https://mybatis.org/dtd/mybatis-3-mapper.dtd'>",
            "<!DOCTYPE mapper PUBLIC '-//mybatis.org//DTD Mapper 3.0//EN' 'http://mybatis.org/dtd/mybatis-3-mapper.dtd'>\n",
        ] {
            assert_eq!(
                mybatis_mapper_namespace(&format!("{prefix}{root}<!-- end -->")),
                Some("p.X")
            );
        }
        for prefix in [
            " <?xml version='1.0'?>",
            "<?xmlversion='1.0'?>",
            "<?xml version='1.1'?>",
            "<?xml encoding='UTF-8' version='1.0'?>",
            "<?xml version='1.0' encoding='ASCII'?>",
            "<?xml version='1.0' standalone='maybe'?>",
            "<?xml version='1.0' version='1.0'?>",
            "<?xml version='1.0'?><?xml version='1.0'?>",
            "<!DOCTYPE mapper SYSTEM 'arbitrary.dtd'>",
            "<!DOCTYPE mapper SYSTEM 'https://mybatis.org/dtd/mybatis-3-mapper.dtd' [<!ENTITY x 'bad'>]>",
            "<!DOCTYPE mapper PUBLIC '-//mybatis.org//DTD Mapper 3.0//EN''http://mybatis.org/dtd/mybatis-3-mapper.dtd'>",
            "<!DOCTYPE mapper SYSTEM 'http://mybatis.org/dtd/mybatis-3-mapper.dtd'><!DOCTYPE mapper SYSTEM 'http://mybatis.org/dtd/mybatis-3-mapper.dtd'>",
            "<!DOCTYPE sqlMap SYSTEM 'https://ibatis.apache.org/dtd/sql-map-2.dtd'>",
            "not a document ",
        ] {
            assert_eq!(
                mybatis_mapper_namespace(&format!("{prefix}{root}")),
                None,
                "{prefix}"
            );
        }
        for tail in [
            "<extra/>",
            "<!--",
            "<bad <>",
            "<![CDATA[x]]>",
            "stray",
            "<?xml version='1.0'?>",
        ] {
            assert_eq!(
                mybatis_mapper_namespace(&format!("{root}{tail}")),
                None,
                "{tail}"
            );
        }
        let nested = format!(
            "<mapper namespace='X'><sql id='x'>{}{}</sql></mapper>",
            "<x>".repeat(MAX_DEPTH),
            "</x>".repeat(MAX_DEPTH)
        );
        assert_eq!(mybatis_mapper_namespace(&nested), None);
        let many = format!(
            "<mapper namespace='X'>{}</mapper>",
            "<sql id='x'/>".repeat(MAX_TAGS)
        );
        assert_eq!(mybatis_mapper_namespace(&many), None);
    }
    #[test]
    fn legacy_declares_actual_direct_sites_and_preserves_original_byte_ranges() {
        let src = "<?xml version='1.0'?><!DOCTYPE sqlMap PUBLIC '-//iBATIS.com//DTD SQL Map 2.0//EN' 'http://ibatis.apache.org/dtd/sql-map-2.dtd'>\r\n<sqlMap namespace='Account'><sql id='cols'>c</sql><sql id='empty'/><select id='get'>🚀 <include refid='cols'/><!-- <include refid='ghost'/> --><![CDATA[<include refid='ghost'/>]]><dynamic><include refid='nested'/></dynamic><include refid='${x}'/></select></sqlMap>";
        let map = legacy_sql_map(src).unwrap().unwrap();
        assert_eq!(map.namespace, Some("Account"));
        assert_eq!(map.declarations.len(), 3);
        let [cols, empty, stmt] = map.declarations.as_slice() else {
            unreachable!()
        };
        assert_eq!(&src[cols.span.clone()], "<sql id='cols'>c</sql>");
        assert!(cols.fragment);
        assert!(empty.fragment);
        assert_eq!(&src[empty.span.clone()], "<sql id='empty'/>");
        assert!(!stmt.fragment);
        assert_eq!(stmt.includes.len(), 1);
        assert_eq!(stmt.includes[0].refid, "cols");
        assert!(src[stmt.includes[0].at..].starts_with("<include refid='cols'/>"));
        assert!(
            legacy_sql_map("<sqlMapConfig><sqlMap resource='x.xml'/></sqlMapConfig>")
                .unwrap()
                .is_none()
        );
        assert!(
            legacy_sql_map("<mapper namespace='X'><sql id='x'><![CDATA[<sqlMap>]]></sql></mapper>")
                .unwrap()
                .is_none()
        );
        assert!(
            legacy_sql_map(
                "<sqlMap namespace='A' unverified='true'><sql id='cols'>c</sql></sqlMap>"
            )
            .is_err()
        );
        assert!(legacy_sql_map("<sqlMap namespace='A'>").is_err());
    }
}
