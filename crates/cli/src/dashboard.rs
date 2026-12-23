//! Optional first-party HTML dashboard; everything from the database, including
//! repo IDs, snippets and file names, is escaped as text. No external resources.
use crate::rpc::Service;
use anyhow::{Context, Result};
use serde_json::json;
pub(super) fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub(crate) fn page(
    access: &crate::archive_access::ReadAccess,
    s: &Service,
    repo: Option<String>,
    query: Option<String>,
    content: bool,
) -> Result<String> {
    let data = s.query_maybe_cancel("list_repos", &json!({}), None, access)?;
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
    let term = query.as_deref().unwrap_or("");
    let results = if !term.is_empty() {
        let mut args = json!({"query":term,"limit":20});
        if let Some(id) = &repo {
            args["repo"] = json!(id);
        }
        let v = if content {
            // Fixed server DB: a browser cannot choose another file or force a filesystem fallback.
            access.run(&s.db, |store| {
                store.query(repo.as_deref().or(s.repo.as_deref()), "text_search", &args)
            })?
        } else {
            s.query_maybe_cancel("search", &args, None, access)?
        };
        let heading = if content {
            "Matching indexed source lines"
        } else {
            "Symbols"
        };
        format!(
            "<h2>{heading}</h2><pre>{}</pre>",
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
    let sym_sel = if content { "" } else { "selected" };
    let txt_sel = if content { "selected" } else { "" };
    Ok(format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">{refresh}<title>Codeweave</title><style>body{{font:16px system-ui;max-width:76rem;margin:auto;padding:2rem;color:#17233c;background:#fafbfe}}input,select,button{{font:inherit;padding:.45rem;max-width:95%}}td,th{{text-align:left;padding:.45rem;border-bottom:1px solid #ccd}}pre,code{{white-space:pre-wrap;overflow-wrap:anywhere}}table{{display:block;overflow:auto}}</style></head><body><h1>Codeweave</h1><p>Read-only snapshots in this database. Showing the first {} of {} repositories. Registry refreshes every 30 seconds; times are Unix seconds.</p><table><thead><tr><th>Repository</th><th>Files</th><th>Revision</th><th>Indexed at</th></tr></thead><tbody>{rows}</tbody></table><h2>Search the snapshot</h2><form action=\"/dashboard\" method=\"get\"><label>Repository <select name=\"repo\">{options}</select></label> <label>Mode <select name=\"mode\"><option value=\"symbol\" {sym_sel}>Symbols</option><option value=\"content\" {txt_sel}>Stored source</option><option value=\"uses\">Symbol uses</option></select></label> <label>Query <input name=\"q\" required maxlength=\"512\" value=\"{}\"></label> <button>Search</button></form>{results}</body></html>",repos.len().min(200),repos.len(),escape(term)))
}
