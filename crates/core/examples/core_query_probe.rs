//! Bounded verification transport for actual core query primitives; never a release executable.
use anyhow::{ensure, Result};
use cg_core::{context_rank::{distinctive, Ranking}, dynamic_sites, identifier_words, portal, prompt_intent, query_syntax};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, Read};
const MAX_REQUEST: usize = 262_144;
const MAX_STRING: usize = 60_000;
const MAX_PORTAL_LINES: usize = 512;
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
enum Request {
    Parse { input: String },
    Distance { input: String, other: String, budget: usize },
    Normalize { input: String },
    Segments { input: String },
    Prose { input: String },
    Word { input: String },
    Variants { input: String },
    Distinctive { query: String },
    Path { path: String, query: String, projects: Vec<String> },
    Dynamic { body: String, language: String, line: u32 },
    Keyword { input: String },
    Tokens { input: String },
    Structural { input: String },
    MatchLines { lines: Vec<String>, symbol: String },
    SnippetBlocks { lines: Vec<String>, indices: Vec<usize> },
    GeneratedPath { path: String },
    TestPath { path: String },
}
fn bounded(value: &str) -> Result<&str> {
    ensure!(value.len() <= MAX_STRING, "core query string budget exceeded");
    Ok(value)
}
fn portal_lines(lines: &[String]) -> Result<Vec<&str>> {
    ensure!(lines.len() <= MAX_PORTAL_LINES, "portal fixture line budget exceeded");
    lines.iter().map(|line| bounded(line)).collect()
}
fn classifier_path(path: &str) -> Result<&str> {
    ensure!(
        path.len() <= 4096
            && path.split('/').all(|part| {
                !part.is_empty()
                    && part != "."
                    && part != ".."
                    && part.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')
                    })
            }),
        "unproved canonical path classifier input"
    );
    Ok(path)
}

fn classify_test_path(path: &str) -> Result<bool> {
    let path = classifier_path(path)?;
    // The production affected query classifies changed paths even if absent
    // from the graph. Use an actual empty published in-memory repository so the
    // original path-only input supplies no invented nodes, edges or source.
    let mut store = cg_core::Store::memory()?;
    store.replace(&cg_core::Snapshot {
        repo: "classifier".into(),
        revision: "path-only".into(),
        files: vec![],
    })?;
    let result = store.query(Some("classifier"), "affected", &json!({"files":[path]}))?;
    let singleton = json!([path]);
    ensure!(
        result["changedFiles"] == singleton
            && result["missingFiles"] == singleton
            && result["truncated"] == false
            && result["totalDependentsTraversed"] == 0,
        "unexpected path-only affected result"
    );
    if result["affectedTests"] == singleton {
        Ok(true)
    } else {
        ensure!(
            result["affectedTests"] == json!([]),
            "unexpected affected test membership"
        );
        Ok(false)
    }
}

fn dispatch(r: Request) -> Result<Value> {
    Ok(match r {
        Request::GeneratedPath { path } => json!(cg_core::looks_generated(classifier_path(&path)?)),
        Request::TestPath { path } => json!(classify_test_path(&path)?),
        Request::Parse { input } => serde_json::to_value(query_syntax::parse_query(bounded(&input)?))?,
        Request::Distance { input,other,budget } => {
            ensure!(budget<=4096,"distance budget exceeded");
            json!(query_syntax::bounded_edit_distance(bounded(&input)?,bounded(&other)?,budget))
        }
        Request::Normalize { input } => json!(query_syntax::normalize_query_spelling(bounded(&input)?)),
        Request::Segments { input } => json!(identifier_words::segments(bounded(&input)?)),
        Request::Prose { input } => json!(identifier_words::prose(bounded(&input)?)),
        Request::Word { input } => json!(identifier_words::normalize_word(bounded(&input)?)),
        Request::Variants { input } => json!(identifier_words::variants(bounded(&input)?)),
        Request::Distinctive { query } => json!(distinctive(bounded(&query)?)),
        Request::Path { path,query,projects } => {
            ensure!(projects.len()<=32,"project token count exceeded");
            for p in &projects { ensure!(p.len()<=256,"project token size exceeded"); }
            json!(Ranking::new(bounded(&query)?, &projects.into_iter().collect()).path_score(bounded(&path)?))
        }
        Request::Keyword { input } => json!(prompt_intent::has_keyword(bounded(&input)?)),
        Request::Tokens { input } => json!(prompt_intent::code_tokens(bounded(&input)?)),
        Request::Structural { input } => json!(prompt_intent::is_structural(bounded(&input)?)),
        Request::MatchLines { lines, symbol } => {
            json!(portal::find_match_lines(&portal_lines(&lines)?, bounded(&symbol)?))
        }
        Request::SnippetBlocks { lines, indices } => {
            let lines = portal_lines(&lines)?;
            ensure!(
                indices.len() <= MAX_PORTAL_LINES
                    && indices.iter().all(|index| *index < lines.len())
                    && indices.windows(2).all(|pair| pair[0] < pair[1]),
                "portal fixture indices must be bounded, in range, unique and sorted"
            );
            json!(portal::snippets(&lines, &indices).0)
        }
        Request::Dynamic { body,language,line } => {
            ensure!(language.len()<=32 && line>0 && line<=1_000_000,"syntax coordinate/language budget exceeded");
            json!(dynamic_sites::scan(&language,bounded(&body)?,line))
        }
    })
}
fn parse(raw: &[u8]) -> Result<Value> {
    ensure!(raw.len()<=MAX_REQUEST,"core query request budget exceeded");
    dispatch(serde_json::from_slice(raw)?)
}
fn main() -> Result<()> {
    let mut raw = Vec::new();
    io::stdin().lock().take((MAX_REQUEST+1) as u64).read_to_end(&mut raw)?;
    serde_json::to_writer(io::stdout().lock(), &parse(&raw)?)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_classifiers_use_native_hint_and_actual_empty_archive_affected_query() {
        for (path, expected) in [
            ("api/bank/tx.pb.go", true),
            ("src/x.generated.tsx", true),
            ("src/x.ts", false),
        ] {
            let req=json!({"op":"generated-path","path":path});
            assert_eq!(parse(&serde_json::to_vec(&req).unwrap()).unwrap(),json!(expected));
            assert_eq!(cg_core::looks_generated(path),expected);
        }
        for (path, expected) in [
            ("src/jvmTest/kotlin/X.kt", true),
            ("Sources/FooTest.swift", true),
            ("lib/manifest.kt", false),
            ("src/ordinary.ts", false),
        ] {
            let req=json!({"op":"test-path","path":path});
            assert_eq!(parse(&serde_json::to_vec(&req).unwrap()).unwrap(),json!(expected));
        }
        for op in ["generated-path","test-path"] {
            for path in ["", "/tmp/file.js", "../file.js", "src//x.ts", "src/./x.ts", "src/with space.ts", "src\\x.ts"] {
                let req=json!({"op":op,"path":path});
                assert!(parse(&serde_json::to_vec(&req).unwrap()).is_err());
            }
            for req in [
                json!({"op":op,"path":"x".repeat(4097)}),
                json!({"op":op,"path":"x.ts","root":"/tmp"}),
                json!({"op":op,"path":1}),
            ] {
                assert!(parse(&serde_json::to_vec(&req).unwrap()).is_err());
            }
        }
    }
    #[test]
    fn portal_lexical_operations_delegate_exactly_and_reject_unbounded_or_unknown_inputs() {
        let lines = ["dictFind(d, key);", "dictFindByHash(d);", "x = mydictFind;", "  dictFind "];
        let matches = json!({"op":"match-lines","lines":lines,"symbol":"dictFind"});
        assert_eq!(parse(&serde_json::to_vec(&matches).unwrap()).unwrap(), json!(portal::find_match_lines(&lines,"dictFind")));
        assert_eq!(parse(&serde_json::to_vec(&matches).unwrap()).unwrap(), json!([0,3]));
        let numbered: Vec<_> = (1..=200).map(|i| format!("line {i}")).collect();
        let refs: Vec<_> = numbered.iter().map(String::as_str).collect();
        let indices = [10,40,70,100,130,160];
        let snippets = json!({"op":"snippet-blocks","lines":numbered,"indices":indices});
        assert_eq!(parse(&serde_json::to_vec(&snippets).unwrap()).unwrap(), json!(portal::snippets(&refs,&indices).0));
        let blocks = parse(&serde_json::to_vec(&snippets).unwrap()).unwrap();
        assert_eq!(blocks.as_array().unwrap().len(),4);
        assert_eq!(blocks[0]["matchLines"],json!([11]));
        for request in [
            json!({"op":"match-lines","lines":vec!["";MAX_PORTAL_LINES+1],"symbol":"x"}),
            json!({"op":"match-lines","lines":["x".repeat(MAX_STRING+1)],"symbol":"x"}),
            json!({"op":"match-lines","lines":["x"],"symbol":"x".repeat(MAX_STRING+1)}),
            json!({"op":"match-lines","lines":["x"],"symbol":"x","file":"/tmp/foreign"}),
            json!({"op":"snippet-blocks","lines":["x"],"indices":[1]}),
            json!({"op":"snippet-blocks","lines":["x"],"indices":[0,0]}),
            json!({"op":"snippet-blocks","lines":["x","y"],"indices":[1,0]}),
            json!({"op":"snippet-blocks","lines":["x"],"indices":[-1]}),
            json!({"op":"snippet-blocks","lines":["x"],"indices":[0],"graph":{}}),
            json!({"op":"snippet-blocks","lines":vec!["";MAX_PORTAL_LINES+1],"indices":[]}),
            json!({"op":"snippet-blocks","lines":["x"],"indices":vec![0;MAX_PORTAL_LINES+1]}),
        ] {
            assert!(parse(&serde_json::to_vec(&request).unwrap()).is_err());
        }
    }
    #[test]
    fn prompt_intent_operations_delegate_to_core_and_reject_unbounded_or_unknown_fields() {
        let prompt = "看看 get_user 这段逻辑";
        let cases = [
            ("keyword", json!(prompt_intent::has_keyword(prompt))),
            ("tokens", json!(prompt_intent::code_tokens(prompt))),
            ("structural", json!(prompt_intent::is_structural(prompt))),
        ];
        for (op, expected) in cases {
            let request = json!({"op":op,"input":prompt});
            assert_eq!(parse(&serde_json::to_vec(&request).unwrap()).unwrap(), expected);
            let large = json!({"op":op,"input":"x".repeat(MAX_STRING+1)});
            assert!(parse(&serde_json::to_vec(&large).unwrap()).is_err());
            let extra = json!({"op":op,"input":prompt,"project":"ignored"});
            assert!(parse(&serde_json::to_vec(&extra).unwrap()).is_err());
        }
        assert_eq!(parse(br#"{"op":"keyword","input":"water the flower"}"#).unwrap(), json!(false));
        assert_eq!(parse(br#"{"op":"tokens","input":"user.login"}"#).unwrap(), json!(prompt_intent::code_tokens("user.login")));
        assert_eq!(parse(br#"{"op":"structural","input":""}"#).unwrap(), json!(false));
    }
    #[test]
    fn exact_dispatch_and_bounded_input() {
        let r = parse(br#"{"op":"parse","input":"lang:rust foo"}"#).unwrap();
        assert_eq!(r,serde_json::to_value(query_syntax::parse_query("lang:rust foo")).unwrap());
        let long = json!({"op":"parse","input":"foo ".repeat(5000)});
        assert!(parse(&serde_json::to_vec(&long).unwrap()).is_ok());
        assert!(parse(br#"{"op":"parse","input":"x","path":"/tmp"}"#).is_err());
        assert!(parse(br#"{"op":"parse","input":"x","input":"y"}"#).is_err());
        assert!(parse(br#"{"op":"unknown"}"#).is_err());
        assert!(parse(&vec![0;MAX_REQUEST+1]).is_err());
        let v = parse(br#"{"op":"path","path":"SuperBizAgentFrontend/app.js","query":"SuperBizAgent backend","projects":["superbizagent"]}"#).unwrap();
        assert_eq!(v,json!(0));
    }
}
