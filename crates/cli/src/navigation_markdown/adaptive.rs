//! Render only the adaptive metadata already issued by the archive query.
//! No graph walk, source lookup, or source-authorization change.
use super::{display_text, endpoint, field, inline, key, revision, span, Group};
use serde_json::Value;
use std::{collections::BTreeSet, fmt::Write as _};

const FILE_NODES: usize = 96;
const ID_LIMIT: usize = 1024;
const NAME_LIMIT: usize = 256;
const SIGNATURE_CHARS: usize = 300;

fn bounded(value: &Value, bytes: usize) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty() && s.len() <= bytes)
}

struct Site<'a> {
    from: &'a Value,
    to: &'a Value,
    line: u64,
    column: u64,
}

pub(super) struct Spine<'a> {
    repo: &'a str,
    files: BTreeSet<&'a str>,
    sites: Vec<Site<'a>>,
    verified: bool,
}

impl<'a> Spine<'a> {
    pub(super) fn from_result(v: &'a Value, verified: bool) -> Option<Self> {
        // The verified renderer is reached only through the existing exact
        // checkout grant. An ordinary renderer must not adopt those bodies.
        if v.get("verifiedCheckoutSource").is_some() != verified {
            return None;
        }
        let repo = bounded(&v["repo"], ID_LIMIT)?;
        let rev = bounded(&v["revision"], ID_LIMIT)?;
        if revision(v, repo).ok()? != rev {
            return None;
        }
        let nodes = v["nodes"].as_array()?;
        if verified && nodes.iter().any(|n| {
            n["repo"] == repo && n["code"]["available"] == true
                && (n["code"]["origin"] != "verifiedCheckout"
                    || n["code"]["checkoutEvidence"] != "matched"
                    || display_text(&n["code"], true).is_none())
        }) {
            // A retained or unmatched primary body cannot prove a verified
            // projection, including its focused keep-body disposition.
            return None;
        }
        let rows = v["adaptiveSpineSites"]
            .as_array()
            .filter(|s| s.len() == 2)?;
        let paths = v["adaptiveSpineFiles"]
            .as_array()
            .filter(|p| (1..=3).contains(&p.len()))?;
        let files = paths
            .iter()
            .map(|p| bounded(p, ID_LIMIT))
            .collect::<Option<BTreeSet<_>>>()?;
        if files.len() != paths.len() {
            return None;
        }
        let mut sites = Vec::new();
        let mut seen = BTreeSet::new();
        let mut previous = None;
        let mut actual_paths = BTreeSet::new();
        for row in rows {
            if row.as_object()?.len() != 6 || row["repo"] != repo || row["kind"] != "calls" {
                return None;
            }
            let from = bounded(&row["from"], ID_LIMIT)?;
            let to = bounded(&row["to"], ID_LIMIT)?;
            let line = row["line"].as_u64()?;
            let column = row["column"].as_u64()?;
            if line == 0
                || from == to
                || previous.is_some_and(|p| p != from)
                || !seen.insert(from)
                || seen.contains(to)
            {
                return None;
            }
            let exact = |id: &str| {
                let mut candidates = nodes.iter().filter(|n| key(n) == (repo, id));
                let node = candidates.next()?;
                if candidates.next().is_some()
                    || !matches!(field(node, "kind"), "method" | "function")
                {
                    return None;
                }
                Some(node)
            };
            let (f, t) = (exact(from)?, exact(to)?);
            let start = f["startLine"].as_u64()?;
            let end = f["endLine"].as_u64()?;
            if start == 0 || !(start..=end).contains(&line) {
                return None;
            }
            actual_paths.insert(bounded(&f["filePath"], ID_LIMIT)?);
            actual_paths.insert(bounded(&t["filePath"], ID_LIMIT)?);
            sites.push(Site {
                from: f,
                to: t,
                line,
                column,
            });
            previous = Some(to);
        }
        if actual_paths != files {
            return None;
        }
        Some(Self { repo, files, sites, verified })
    }

    pub(super) fn render(&self, visible: &[&Value], out: &mut String) -> std::fmt::Result {
        if self.sites.iter().any(|s| {
            !visible.iter().any(|n| key(n) == key(s.from))
                || !visible.iter().any(|n| key(n) == key(s.to))
        }) {
            return Ok(());
        }
        out.push_str("\n**Flow (call path among the symbols you queried)** (static indexed call sites; not runtime order)\n");
        for site in &self.sites {
            writeln!(
                out,
                "- {} → {} @ {}:{}:{} (zero-based column)",
                endpoint(site.from),
                endpoint(site.to),
                inline(field(site.from, "filePath")),
                site.line,
                site.column
            )?;
        }
        Ok(())
    }

    pub(super) fn group(&self, v: &'a Value, group: &Group<'a>) -> Option<Projection<'a>> {
        let first = *group.first()?;
        if field(first, "repo") != self.repo
            || self.files.contains(field(first, "filePath"))
            || group.len() > FILE_NODES
        {
            return None;
        }
        let first_code = group
            .iter()
            .copied()
            .map(|n| &n["code"])
            .find(|c| c.get("presentation").is_some())?;
        let mode = Mode::parse(&first_code["presentation"])?;
        let family = bounded(&first_code["familyId"], ID_LIMIT)?;
        // A family need not be returned in this selected view. If it is
        // present, don't accept a mismatched kind or foreign-only identity.
        let mut family_nodes = v["nodes"]
            .as_array()?
            .iter()
            .filter(|n| field(n, "id") == family);
        let mut local = false;
        let mut present = false;
        for node in &mut family_nodes {
            present = true;
            if field(node, "repo") == self.repo {
                if local || !matches!(field(node, "kind"), "class" | "interface") {
                    return None;
                }
                local = true;
            }
        }
        if present && !local {
            return None;
        }
        let mut members = None;
        let mut retained_body = false;
        for node in group.iter().copied() {
            if field(node, "repo") != self.repo
                || field(node, "filePath") != field(first, "filePath")
                || !matches!(
                    field(node, "kind"),
                    "class" | "interface" | "method" | "import" | "file"
                )
            {
                return None;
            }
            let code = &node["code"];
            if code.get("presentation").is_some() {
                let object = code.as_object()?;
                if code["available"] != false
                    || Mode::parse(&code["presentation"])? != mode
                    || code["familyId"] != family
                    || !object.keys().all(|k| {
                        matches!(
                            k.as_str(),
                            "available" | "presentation" | "familyId" | "members"
                        )
                    })
                {
                    return None;
                }
                if let Some(raw) = code.get("members") {
                    if members.is_some() {
                        return None;
                    }
                    members = Some(raw.as_array().filter(|m| m.len() <= FILE_NODES)?);
                }
            } else {
                if code.get("members").is_some()
                    || code.get("familyId").is_some()
                    || code["withheld"] == true
                {
                    return None;
                }
                if code["available"] == true {
                    // A focused group can preserve actual selected method bodies.
                    // A signatures-only group cannot simultaneously claim them.
                    if mode != Mode::Focused
                        || field(node, "kind") != "method"
                        || display_text(code, self.verified).is_none()
                    {
                        return None;
                    }
                    retained_body = true;
                } else if code.get("text").is_some() {
                    return None;
                }
            }
        }
        if mode == Mode::Focused && !retained_body {
            return None;
        }
        let members = members?;
        let mut validated = Vec::new();
        for member in members {
            if member.as_object()?.len() != 2 || !member.as_object()?.contains_key("signature") {
                return None;
            }
            let name = bounded(&member["name"], NAME_LIMIT)?;
            let signature = if member["signature"].is_null() {
                None
            } else {
                let signature = bounded(&member["signature"], SIGNATURE_CHARS * 4)?;
                if signature.chars().take(SIGNATURE_CHARS + 1).count() > SIGNATURE_CHARS {
                    return None;
                }
                Some(signature)
            };
            validated.push((name, signature));
        }
        let mut used = BTreeSet::new();
        let mut selected = Vec::new();
        for node in group.iter().copied().filter(|n| {
            field(n, "kind") == "method"
                && (n["code"].get("presentation").is_some() || n["code"]["available"] == true)
        }) {
            let name = field(node, "name");
            let signature = node["signature"].as_str();
            let index = validated
                .iter()
                .enumerate()
                .find(|(i, m)| !used.contains(i) && **m == (name, signature))?
                .0;
            used.insert(index);
            if node["code"].get("presentation").is_some() {
                selected.push((field(node, "id"), validated[index].0, validated[index].1));
            }
        }
        // Unselected metadata entries can legitimately exist. Never display
        // them, infer ownership by order, or reconstruct missing signatures.
        Some(Projection {
            mode,
            selected,
            omitted: used.len() != validated.len(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Signatures,
    Focused,
}
impl Mode {
    fn parse(value: &Value) -> Option<Self> {
        match value.as_str()? {
            "signatures" => Some(Self::Signatures),
            "focused" => Some(Self::Focused),
            _ => None,
        }
    }
}

pub(super) struct Projection<'a> {
    mode: Mode,
    selected: Vec<(&'a str, &'a str, Option<&'a str>)>,
    omitted: bool,
}
impl Projection<'_> {
    pub(super) fn label(&self) -> &'static str {
        match self.mode {
            Mode::Signatures => "· skeleton (signatures only; indexed metadata)",
            Mode::Focused => "· focused (indexed signatures and selected source)",
        }
    }
    pub(super) fn omission(&self) -> bool {
        self.omitted
    }
    pub(super) fn render_member(
        &self,
        node: &Value,
        out: &mut String,
    ) -> Result<bool, std::fmt::Error> {
        if node["code"].get("presentation").is_none() {
            return Ok(false);
        }
        if let Some((_, name, signature)) = self
            .selected
            .iter()
            .find(|(id, _, _)| *id == field(node, "id"))
        {
            match signature {
                Some(signature) if signature.starts_with('(') => {
                    write!(out, "  Indexed member: {}", span(&format!("{name}{signature}")))?;
                }
                Some(signature) => {
                    write!(out, "  Indexed member: {} — {}", span(name), span(signature))?;
                }
                None => write!(out, "  Indexed member: {} (signature unavailable)", span(name))?,
            }
            out.push('\n');
        }
        out.push_str("  Source: body elided by indexed adaptive presentation.\n");
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation_markdown::{render, render_verified};
    use serde_json::json;

    fn body(text: &str) -> Value {
        json!({"available":true,"origin":"indexedSnapshot","text":text,"byteTruncated":false,
            "startLine":1,"endLine":3})
    }
    fn node(id: &str, path: &str, name: &str, kind: &str, code: Value) -> Value {
        json!({"repo":"r","id":id,"filePath":path,"name":name,"qualifiedName":name,
            "kind":kind,"language":"typescript","startLine":1,"endLine":3,"code":code})
    }
    fn fixture() -> Value {
        let mut member = node(
            "member",
            "sibling.ts",
            "run",
            "method",
            json!({"available":false,"presentation":"signatures","familyId":"family"}),
        );
        member["signature"] = json!("(input: string): string");
        json!({"repo":"r","revision":"rev","revisions":{"r":"rev","foreign":"other"},
            "outputByteBudget":19500,"sourceByteBudget":1000,"truncated":false,"edges":[],
            "nodes":[node("start","flow.ts","start","method",body("1\tSTART\n")),
                node("middle","flow.ts","middle","method",body("1\tMIDDLE\n")),
                node("end","end.ts","end","function",body("1\tEND\n")),
                node("sibling","sibling.ts","Sibling","class",
                json!({"available":false,"presentation":"signatures","familyId":"family",
                    "members":[{"name":"run","signature":"(input: string): string"}]})),
                member],
            "adaptiveSpineFiles":["end.ts","flow.ts"],"adaptiveSpineSites":[
                {"from":"start","to":"middle","line":2,"column":3,"kind":"calls","repo":"r"},
                {"from":"middle","to":"end","line":3,"column":0,"kind":"calls","repo":"r"}]})
    }

    #[test]
    fn exact_adaptive_members_and_spine_do_not_invent_source() {
        let v = fixture();
        let text = render("explore", &v, true).unwrap();
        assert!(text.contains("**`sibling.ts`** · skeleton (signatures only; indexed metadata)"));
        assert!(text.contains("Indexed member: `run(input: string): string`"));
        assert!(text.contains("**Flow (call path among the symbols you queried)** (static indexed call sites; not runtime order)"));
        assert!(text.contains("@ flow\\.ts:2:3 (zero-based column)"));
        assert!(text.contains("@ flow\\.ts:3:0 (zero-based column)"));
        assert!(text.contains("Found 3 symbols across 2 files. (Displayed source only.)"));
        assert!(text.contains("START") && text.contains("MIDDLE") && text.contains("END"));
        assert_eq!(v, fixture(), "rendering must not mutate JSON");
    }

    #[test]
    fn focused_preserves_authorized_body_and_escapes_selected_signatures() {
        let mut v = fixture();
        let signature = "(`x`): <tag> \u{202e}";
        v["nodes"][3]["code"]["presentation"] = json!("focused");
        v["nodes"][3]["code"]["members"] = json!([
            {"name":"run","signature":signature},{"name":"keep","signature":null},
            {"name":"unselected","signature":"DO_NOT_DISPLAY"}]);
        v["nodes"][4]["code"]["presentation"] = json!("focused");
        v["nodes"][4]["signature"] = json!(signature);
        v["nodes"].as_array_mut().unwrap().push(node(
            "keep",
            "sibling.ts",
            "keep",
            "method",
            body("1\tKEPT_BODY\n"),
        ));
        let text = render("explore", &v, true).unwrap();
        assert!(text.contains("· focused (indexed signatures and selected source)"));
        assert!(text.contains("``run(`x`): <tag> \\u{202e}``"));
        assert!(text.contains("KEPT_BODY"));
        assert!(text.contains("Some unselected indexed member signatures are not displayed."));
        assert!(!text.contains("DO_NOT_DISPLAY") && !text.contains("unselected`"));

        // The same focused projection can display a verified body only when
        // the explicit caller has a matching checkout grant and each visible
        // primary body is explicitly matched. Ordinary rendering stays closed.
        v["verifiedCheckoutSource"] = json!({"scope":"selectedPrimaryBodies","revision":"rev"});
        for n in v["nodes"].as_array_mut().unwrap() {
            if n["code"]["available"] == true {
                n["code"]["origin"] = json!("verifiedCheckout");
                n["code"]["checkoutEvidence"] = json!("matched");
            }
        }
        let verified = render_verified("explore", &v, true).unwrap();
        assert!(verified.contains("· focused") && verified.contains("KEPT_BODY"));
        assert!(verified.contains("verified checkout sample at the indexed digest"));
        assert!(verified.contains("**Flow (call path among the symbols you queried)**"));
        assert!(!verified.contains("DO_NOT_DISPLAY"));
        let ordinary = render("explore", &v, true).unwrap();
        assert!(!ordinary.contains("· focused") && !ordinary.contains("KEPT_BODY"));
        v["nodes"][5]["code"]["checkoutEvidence"] = json!("drifted");
        let drifted = render_verified("explore", &v, true).unwrap();
        assert!(!drifted.contains("· focused") && !drifted.contains("KEPT_BODY"));
        v["nodes"][5]["code"]["checkoutEvidence"] = json!("matched");
        v["verifiedCheckoutSource"]["revision"] = json!("wrong");
        let wrong = render_verified("explore", &v, true).unwrap();
        assert!(!wrong.contains("· focused") && !wrong.contains("KEPT_BODY"));
    }

    #[test]
    fn non_parenthesized_and_missing_signatures_keep_existing_display() {
        for (signature, expected) in [
            (json!("run(input: string): string"), "Indexed member: `run` — `run(input: string): string`"),
            (json!("<T>(x: T): T"), "Indexed member: `run` — `<T>(x: T): T`"),
            (Value::Null, "Indexed member: `run` (signature unavailable)"),
        ] {
            let mut v = fixture();
            v["nodes"][3]["code"]["members"][0]["signature"] = signature.clone();
            v["nodes"][4]["signature"] = signature;
            let text = render("explore", &v, true).unwrap();
            assert!(text.contains(expected), "{text}");
        }
    }

    #[test]
    fn malformed_adaptive_metadata_never_qualifies_as_a_projection() {
        for fault in [
            "foreign-site",
            "wrong-kind",
            "wrong-line",
            "wrong-chain",
            "spine-files",
            "revision",
            "mixed-family",
            "duplicate-members",
            "wrong-member",
            "too-many-members",
            "oversize-signature",
            "extra-code",
            "unknown-mode",
            "mixed-body",
            "foreign-family",
            "verified",
        ] {
            let mut v = fixture();
            match fault {
                "foreign-site" => v["adaptiveSpineSites"][0]["repo"] = json!("foreign"),
                "wrong-kind" => v["adaptiveSpineSites"][0]["kind"] = json!("extends"),
                "wrong-line" => v["adaptiveSpineSites"][0]["line"] = json!(4),
                "wrong-chain" => v["adaptiveSpineSites"][1]["from"] = json!("start"),
                "spine-files" => v["adaptiveSpineFiles"] = json!(["wrong.ts"]),
                "revision" => v["revision"] = json!("different"),
                "mixed-family" => v["nodes"][4]["code"]["familyId"] = json!("other"),
                "duplicate-members" => {
                    v["nodes"][4]["code"]["members"] = v["nodes"][3]["code"]["members"].clone()
                }
                "wrong-member" => {
                    v["nodes"][3]["code"]["members"][0]["signature"] = json!("FORGED_SIGNATURE")
                }
                "too-many-members" => {
                    v["nodes"][3]["code"]["members"] =
                        json!(vec![json!({"name":"run","signature":null}); 97])
                }
                "oversize-signature" => {
                    v["nodes"][3]["code"]["members"][0]["signature"] = json!("x".repeat(301))
                }
                "extra-code" => v["nodes"][4]["code"]["text"] = json!("FORGED_BODY"),
                "unknown-mode" => v["nodes"][4]["code"]["presentation"] = json!("unknown"),
                "mixed-body" => v["nodes"][4]["code"] = body("1\tAUTHORIZED_BODY\n"),
                "foreign-family" => {
                    let mut family = node(
                        "family",
                        "family.ts",
                        "Family",
                        "interface",
                        json!({"available":false}),
                    );
                    family["repo"] = json!("foreign");
                    v["nodes"].as_array_mut().unwrap().push(family);
                }
                "verified" => {
                    v["verifiedCheckoutSource"] =
                        json!({"scope":"selectedPrimaryBodies","revision":"rev"})
                }
                _ => unreachable!(),
            }
            let text = render("explore", &v, true).unwrap();
            assert!(
                !text.contains("· skeleton") && !text.contains("**Flow (call path among the symbols you queried)**"),
                "{fault}: {text}"
            );
            assert!(
                !text.contains("FORGED_SIGNATURE") && !text.contains("FORGED_BODY"),
                "{fault}"
            );
            if fault == "mixed-body" {
                assert!(
                    text.contains("AUTHORIZED_BODY"),
                    "ordinary source authorization was changed"
                );
            }
            if fault == "verified" {
                assert_eq!(render_verified("explore", &v, true).unwrap(), text);
            }
        }
    }

    #[test]
    fn adaptive_witnesses_and_signatures_respect_pruning_and_budget() {
        let mut v = fixture();
        v["outputByteBudget"] = json!(800);
        let text = render("explore", &v, true).unwrap();
        assert!(text.len() <= 800 && text.contains("Bounded result"));
        assert!(!text.contains("**Flow (call path among the symbols you queried)**"));
        let v = fixture();
        let spine = Spine::from_result(&v, false).unwrap();
        let mut out = String::new();
        spine
            .render(&[&v["nodes"][0], &v["nodes"][1]], &mut out)
            .unwrap();
        assert!(out.is_empty(), "a pruned endpoint cannot be claimed");
    }
}
