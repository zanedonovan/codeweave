//! Exact pinned upstream adaptive fixture, indexed by the ordinary CLI.
use super::*;
use sha2::{Digest, Sha256};

// Original adaptive-explore-sizing.test.ts source SHA
// 8b7683cb004e4bc296e70e188f4e8097d5ca7db5067891fdbe110b430c191438.
// Fixture literals are MIT-licensed upstream test material, with trimStart applied.
const FILES: [(&str, &str, &str); 10] = [
    (
        "auth-interceptor.ts",
        r#"import { Interceptor } from './interceptor';

export class AuthInterceptor implements Interceptor {
  authenticate(token: string): string {
    const detail = 'AUTH_BODY_MARKER';
    return 'auth:' + token + detail;
  }
  intercept(request: string): string {
    return this.authenticate(request);
  }
}
"#,
        "2e44c901c227c6dec7fda5fc2cfbb4d1a5569c3be763338e652f29bd0d8fad3f",
    ),
    (
        "bridge-interceptor.ts",
        r#"import { Interceptor } from './interceptor';

export class BridgeInterceptor implements Interceptor {
  intercept(request: string): string {
    const detail = 'BRIDGE_BODY_MARKER';
    return 'bridged:' + request + detail;
  }
}
"#,
        "9d6424394040f43a986fd2bb9afbb0c166fca610b441184942ba1dee16340e7d",
    ),
    (
        "cache-interceptor.ts",
        r#"import { Interceptor } from './interceptor';

export class CacheInterceptor implements Interceptor {
  intercept(request: string): string {
    const detail = 'CACHE_BODY_MARKER';
    return 'cached:' + request + detail;
  }
}
"#,
        "cef8d1dd5526476f43e53b9a0c58f2fba105305a04dae1c874c7fc6b49c2a8be",
    ),
    (
        "codec.ts",
        r#"export class Codec {
  encode(input: string): string {
    const detail = 'CODEC_BASE_MARKER';
    return input + detail;
  }
}
export class JsonCodec extends Codec {
  encode(input: string): string { return '{' + input + '}'; }
}
export class XmlCodec extends Codec {
  encode(input: string): string {
    const detail = 'XML_BODY_MARKER';
    return '<' + input + detail + '>';
  }
}
export class YamlCodec extends Codec {
  encode(input: string): string { return '- ' + input; }
}
"#,
        "65e54a98003afdc4beb3ac79193966c487f89306db1f94eb47a43460cc337088",
    ),
    (
        "dispatcher.ts",
        r#"import { LoggingInterceptor } from './logging-interceptor';

export class RequestDispatcher {
  dispatch(): string {
    const chain = new InterceptorChain();
    return chain.proceed();
  }
}

export class InterceptorChain {
  proceed(): string {
    const exemplar = new LoggingInterceptor();
    return exemplar.handleLogging();
  }
}
"#,
        "b469888b2664f52843b6e6f7f3d602a57f8037fee0594ecca660409ca7837cf3",
    ),
    (
        "formatter.ts",
        r#"export interface Formatter {
  format(input: string): string;
}
"#,
        "fd35f1b55f7dd5eeb89cf9ec8073edd617e6948725633afba064d41a622b806f",
    ),
    (
        "interceptor.ts",
        r#"export interface Interceptor {
  intercept(request: string): string;
}
"#,
        "dbebaee1d8247410470f36f508287e7d4df1023f0ace16c18618e7034fd418ed",
    ),
    (
        "logging-interceptor.ts",
        r#"import { Interceptor } from './interceptor';

export class LoggingInterceptor implements Interceptor {
  handleLogging(): string {
    const tag = 'LOGGING_BODY_MARKER';
    return this.intercept(tag);
  }
  intercept(request: string): string {
    return 'logged:' + request;
  }
}
"#,
        "f91f19a3e94256da39df65796d24517d7a104ad9fbbbef09a8ddedd6e17de2c2",
    ),
    (
        "response-formatter.ts",
        r#"import { Formatter } from './formatter';
import { JsonCodec } from './codec';

export class ResponseFormatter implements Formatter {
  format(input: string): string {
    const detail = 'FORMATTER_BODY_MARKER';
    // Calls into the Codec family from OFF the dispatch spine, so codec.ts is
    // gathered as relevant but stays off-spine (mirrors Django: compiler.py is
    // referenced by the flow yet off the QuerySet-iteration spine).
    return new JsonCodec().encode(input) + detail;
  }
}
"#,
        "527ac0da1bef41e653392fc62fb9799c20f34c312b0734f8481639b354a93216",
    ),
    (
        "retry-interceptor.ts",
        r#"import { Interceptor } from './interceptor';

export class RetryInterceptor implements Interceptor {
  intercept(request: string): string {
    const detail = 'RETRY_BODY_MARKER';
    return 'retried:' + request + detail;
  }
}
"#,
        "bdca3a6715609c19625c45f9b2d23377f3ae92eaad360f0c702cec100446e723",
    ),
];
const QUERY: &str = "dispatch proceed handleLogging LoggingInterceptor BridgeInterceptor CacheInterceptor RetryInterceptor ResponseFormatter";

fn section<'a>(text: &'a str, path: &str) -> &'a str {
    let start = text
        .find(&format!("**`{path}`**"))
        .expect("missing file section");
    let tail = &text[start..];
    let end = tail
        .char_indices()
        .skip(1)
        .find_map(|(i, _)| {
            let rest = &tail[i..];
            (rest.starts_with("\n**`")
                || rest.starts_with("\nIndexed symbols without displayed source:")
                || rest.starts_with("\n**Flow (call path among the symbols you queried)**")
                || rest.starts_with("\n**Relationships**")
                || rest.starts_with("\n**Blast radius")
                || rest.starts_with("\n**Flow**"))
            .then_some(i)
        })
        .unwrap_or(tail.len());
    &tail[..end]
}

fn write_fixture(root: &Path) -> Result<()> {
    fs::create_dir_all(root.join("src"))?;
    for (name, body, digest) in FILES {
        assert_eq!(format!("{:x}", Sha256::digest(body.as_bytes())), digest);
        fs::write(root.join("src").join(name), body)?;
    }
    fs::write(
        root.join("spannercg.json"),
        r#"{"include":["**/*.ts"],"exclude":[]}"#,
    )?;
    Ok(())
}

#[test]
fn actual_adaptive_markdown_exposes_only_retained_snapshot_projection() -> Result<()> {
    let t = tempdir()?;
    let root = t.path().join("repo");
    write_fixture(&root)?;
    let spare = format!("{QUERY} authenticate encode AuthInterceptor Codec JsonCodec");
    let shared = format!("{QUERY} intercept");
    let queries = [
        (QUERY, "12"),
        (spare.as_str(), "15"),
        (shared.as_str(), "12"),
    ];
    let mut unretained_off = Vec::new();
    for retain in [false, true] {
        let db = t.path().join(if retain {
            "retained.sqlite"
        } else {
            "unretained.sqlite"
        });
        let pub_result = ok(selected(t.path(), &db, "controlled")
            .arg("--json")
            .arg("index")
            .arg(&root)
            .arg(if retain {
                "--store-source"
            } else {
                "--no-store-source"
            })
            .output()?)?;
        assert_eq!(pub_result["published"], true);
        let run = |query: &str, max: &str, on: bool, markdown: bool| -> Result<Output> {
            let mut cmd = selected(t.path(), &db, "controlled");
            if on {
                cmd.env_remove("SPANNERCG_ADAPTIVE_EXPLORE");
            } else {
                cmd.env("SPANNERCG_ADAPTIVE_EXPLORE", "0");
            }
            cmd.env("SPANNERCG_EXPLORE_LINENUMS", "1");
            if !markdown {
                cmd.arg("--json");
            }
            cmd.args(["explore", query, "--max-files", max]);
            if markdown {
                cmd.arg("--markdown");
            }
            Ok(cmd.output()?)
        };
        for on in [false, true] {
            for (i, (query, max)) in queries.iter().enumerate() {
                let json = ok(run(query, max, on, false)?)?;
                let output = run(query, max, on, true)?;
                assert!(
                    output.status.success(),
                    "{}",
                    String::from_utf8_lossy(&output.stderr)
                );
                let text = String::from_utf8(output.stdout)?;
                assert!(text.len() as u64 <= json["outputByteBudget"].as_u64().unwrap());
                assert_eq!(json["revision"], pub_result["revision"]);
                if !retain || !on {
                    assert!(json.get("adaptiveSpineSites").is_none());
                    assert!(
                        !text.contains("· skeleton")
                            && !text.contains("· focused")
                            && !text.contains("**Flow (call path among the symbols you queried)**")
                    );
                    assert_eq!(text.contains("BRIDGE_BODY_MARKER"), retain);
                    if !retain {
                        assert!(
                            !text.contains("LOGGING_BODY_MARKER")
                                && !text.contains("CODEC_BASE_MARKER")
                        );
                        if on {
                            assert_eq!(unretained_off[i], (json, text));
                        } else {
                            unretained_off.push((json, text));
                        }
                    }
                    continue;
                }
                assert_eq!(json["adaptiveSpineSites"].as_array().unwrap().len(), 2);
                for path in [
                    "bridge-interceptor.ts",
                    "cache-interceptor.ts",
                    "retry-interceptor.ts",
                ] {
                    let block = section(&text, &format!("src/{path}"));
                    assert!(
                        block.contains("· skeleton (signatures only")
                            && block.contains(
                                "Indexed member: `intercept(request: string): string`"
                            ),
                        "{block}"
                    );
                }
                for marker in [
                    "BRIDGE_BODY_MARKER",
                    "CACHE_BODY_MARKER",
                    "RETRY_BODY_MARKER",
                ] {
                    assert!(!text.contains(marker));
                }
                assert!(
                    text.contains("LOGGING_BODY_MARKER") && text.contains("FORMATTER_BODY_MARKER")
                );
                assert!(text
                    .contains("**Flow (call path among the symbols you queried)** (static indexed call sites; not runtime order)"));
                for site in ["src/dispatcher\\.ts:6:11", "src/dispatcher\\.ts:13:11"] {
                    assert!(text.contains(site), "{text}");
                }
                if i == 1 {
                    let codec = section(&text, "src/codec.ts");
                    assert!(
                        codec.contains("· focused")
                            && codec.contains("CODEC_BASE_MARKER")
                            && !codec.contains("XML_BODY_MARKER"),
                        "{codec}"
                    );
                    assert!(codec.contains("Indexed member: `encode(input: string): string`"));
                    assert!(text.contains("AUTH_BODY_MARKER"));
                }
                if i == 2 {
                    let auth = section(&text, "src/auth-interceptor.ts");
                    assert!(
                        auth.contains("· skeleton")
                            && auth.contains("intercept")
                            && auth.contains(
                                "Some unselected indexed member signatures are not displayed."
                            ),
                        "{auth}"
                    );
                    assert!(!auth.contains("`authenticate`") && !auth.contains("AUTH_BODY_MARKER"));
                    let base = section(&text, "src/interceptor.ts");
                    assert!(base.contains("· focused"));
                }
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn actual_verified_adaptive_reuses_only_matched_existing_four_samples() -> Result<()> {
    use cg_core::task_context::CheckoutSample;
    use std::collections::BTreeSet;
    let t = tempdir()?;
    let root = t.path().join("repo");
    write_fixture(&root)?;
    let root = root.canonicalize()?;
    let db = t.path().join("unretained.sqlite");
    ok(selected(t.path(), &db, "controlled")
        .arg("--json").args(["index", "--no-store-source"]).arg(&root).output()?)?;
    let archive = Store::open_read_only(&db)?;
    let snapshot = archive.snapshot("controlled")?.unwrap();
    assert!(snapshot.files.iter().all(|f| f.source.is_none()));
    let binding = cg_indexer::checkout_identity(&root, &fs::File::open(&root)?)?;
    let args = json!({"query":QUERY,"maxFiles":12});
    let mut actual_reads = BTreeSet::new();
    let result = archive.query_verified_navigation_cancellable(
        "controlled", &binding, "explore", &args, || false, |path, digest| {
            assert!(actual_reads.insert(path.to_owned()), "duplicate checkout sample {path}");
            let text = fs::read_to_string(root.join(path))?;
            assert_eq!(format!("{:x}", Sha256::digest(text.as_bytes())), digest);
            Ok(CheckoutSample::Matched(text))
        },
    )?;
    assert_eq!(actual_reads.len(), 4);
    assert_eq!(result["revision"], snapshot.revision);
    assert_eq!(result["verifiedCheckoutSource"]["maxFiles"], 4);
    let nodes = result["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["code"]["origin"] == "verifiedCheckout"
        && n["code"]["text"].as_str().is_some_and(|text| text.contains("LOGGING_BODY_MARKER"))));
    // The ranker selected the logging exemplar and three siblings first in
    // this exact fixture. Their matched bodies may be elided, never re-read.
    if std::env::var("SPANNERCG_ADAPTIVE_EXPLORE").as_deref() != Ok("0") {
        assert_eq!(result["adaptiveSpineSites"].as_array().unwrap().len(), 2);
        assert!(nodes.iter().any(|n| n["filePath"] == "src/bridge-interceptor.ts"
            && n["code"]["presentation"] == "signatures"));
        assert!(!nodes.iter().filter_map(|n|n["code"]["text"].as_str())
            .any(|body|body.contains("BRIDGE_BODY_MARKER")));
    } else {
        assert!(result.get("adaptiveSpineSites").is_none());
        assert!(nodes.iter().filter_map(|n|n["code"]["text"].as_str())
            .any(|body|body.contains("BRIDGE_BODY_MARKER")));
    }
    let ordinary = archive.query(Some("controlled"), "explore", &args)?;
    assert!(ordinary.get("adaptiveSpineSites").is_none());
    let mut drift_reads = BTreeSet::new();
    let drift = archive.query_verified_navigation_cancellable(
        "controlled", &binding, "explore", &args, || false, |path, _| {
            assert!(drift_reads.insert(path.to_owned()));
            Ok(CheckoutSample::Drifted)
        },
    )?;
    assert_eq!(drift_reads, actual_reads);
    assert!(drift.get("adaptiveSpineSites").is_none());
    assert!(drift["nodes"].as_array().unwrap().iter().all(|n| n["code"]["available"] != true));
    assert!(serde_json::to_vec(&result)?.len() as u64 <= result["outputByteBudget"].as_u64().unwrap());
    assert_eq!(archive.snapshot("controlled")?.unwrap(), snapshot);
    Ok(())
}
