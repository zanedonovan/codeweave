//! Optional first-party HTML dashboard; everything from the database, including
//! repo IDs, snippets and file names, is escaped as text. No external resources.
use crate::rpc::Service;
use anyhow::{Context, Result};
use serde_json::json;
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn page(s: &Service, repo: Option<String>, query: Option<String>) -> Result<String> {
    let data = s.query("list_repos", &json!({}))?;
    let repos = data["repos"]
        .as_array()
        .context("unexpected registry schema")?;
    let mut options = String::new();
    let mut rows = String::new();
    for r in repos.iter().take(200) {
        let id = r["repo"].as_str().unwrap_or("");
        let label = escape(id);
        options += &format!(
            "<option value=\"{label}\" {}>{label}</option>",
            if repo.as_deref() == Some(id) {
                "selected"
            } else {
                ""
            }
        );
        rows += &format!(
            "<tr><td>{label}</td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>",
            r["files"].as_u64().unwrap_or(0),
            escape(r["revision"].as_str().unwrap_or("")),
            r["indexedAtUnix"].as_i64().unwrap_or(0)
        );
    }
    let term = query.as_deref().unwrap_or("").trim();
    let results = if !term.is_empty() {
        let mut args = json!({"query":term,"limit":20});
        if let Some(id) = &repo {
            args["repo"] = json!(id);
        }
        let v = s.query("search", &args)?;
        format!(
            "<h2>Symbols</h2><pre>{}</pre>",
            escape(&serde_json::to_string_pretty(&v)?)
        )
    } else {
        String::new()
    };
    let refresh = if term.is_empty() {
        "<meta http-equiv=\"refresh\" content=\"30\">"
    } else {
        ""
    };
    Ok(format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{refresh}<title>Code graph</title><style>body{{font:16px system-ui;max-width:76rem;margin:auto;padding:2rem;color:#17233c;background:#fafbfe}}input,select,button{{font:inherit;padding:.45rem;max-width:95%}}td,th{{text-align:left;padding:.45rem;border-bottom:1px solid #ccd}}pre,code{{white-space:pre-wrap;overflow-wrap:anywhere}}table{{display:block;overflow:auto}}</style></head><body><h1>Code graph</h1><p>Read-only snapshots in this database. Showing the first {} of {} repositories. Registry refreshes every 30 seconds; times are Unix seconds.</p><table><thead><tr><th>Repository</th><th>Files</th><th>Revision</th><th>Indexed at</th></tr></thead><tbody>{rows}</tbody></table><h2>Find a symbol</h2><form action=\"/dashboard\" method=\"get\"><label>Repository <select name=\"repo\">{options}</select></label> <label>Symbol <input name=\"q\" required maxlength=\"512\" value=\"{}\"></label> <button>Search</button></form>{results}</body></html>",repos.len().min(200),repos.len(),escape(term)))
}
