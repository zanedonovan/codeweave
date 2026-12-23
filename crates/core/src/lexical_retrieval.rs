//! Bounded second-stage lookup. FTS proposes identities; only published declaration
//! names are evidence. In particular a path containing the phrase is not a hit.
use crate::{
    display_source_allowed, identifier_words as lex, query_syntax::ParsedQuery, store::decode, Node,
};
use anyhow::Result;
use rusqlite::{params, Connection};
use std::collections::{BTreeMap, BTreeSet};

const PER_WORD: usize = 32;
const MAX_EXTRA: usize = 24;
#[derive(Default)]
pub(crate) struct Evidence {
    // id => count of independent groups of matched words.
    pub scores: BTreeMap<String, usize>,
    pub nodes: Vec<Node>,
    pub limited: bool,
}
struct Word {
    original: String,
    alternatives: Vec<Vec<String>>,
    shaped: bool,
}
fn words(q: &str) -> Vec<Word> {
    let eligible: BTreeSet<_> = lex::prose(q).into_iter().collect();
    let mut seen = BTreeSet::new();
    q.split(|c: char| !c.is_alphanumeric() && !unicode_normalization::char::is_combining_mark(c))
        .filter_map(|raw| {
            if raw.is_empty() || raw.len() > 192 {
                return None;
            }
            let key = lex::normalize_word(raw);
            if !eligible.contains(&key) || !seen.insert(key.clone()) {
                return None;
            }
            let parts = lex::sequence(raw);
            let shaped = raw.chars().any(char::is_uppercase) && parts.len() >= 2;
            let alternatives = if shaped {
                vec![parts]
            } else {
                lex::variants(&key)
                    .into_iter()
                    .map(|s| vec![s.to_owned()])
                    .collect()
            };
            Some(Word {
                original: key,
                alternatives,
                shaped,
            })
        })
        .take(lex::MAX_WORDS)
        .collect()
}
pub(crate) fn lookup(db: &Connection, repo: &str, q: &ParsedQuery) -> Result<Evidence> {
    let mut result = Evidence::default();
    if !q.kinds.is_empty()
        || !q.languages.is_empty()
        || !q.path_filters.is_empty()
        || !q.name_filters.is_empty()
        || q.text.contains(['/', ':', '"', '.'])
    {
        return Ok(result);
    }
    let (ordered, limited) = ranked(db, repo, &q.text)?;
    result.limited = limited;
    let mut read = db.prepare_cached(
        "SELECT data FROM node WHERE repo=? AND id=? AND length(CAST(data AS BLOB))<=65536",
    )?;
    for (std::cmp::Reverse(count), sid, _) in ordered {
        use rusqlite::OptionalExtension;
        if let Some(n) = read
            .query_row(params![repo, sid], |r| decode::<Node>(r.get(0)?))
            .optional()?
        {
            result.scores.insert(n.id.clone(), count);
            result.nodes.push(n);
        } else {
            result.limited = true;
        }
    }
    Ok(result)
}

/// Ranked IDs and independent original words. No source, signature or node JSON read.
type RankedWordHit = (std::cmp::Reverse<usize>, String, Vec<String>);
pub(super) fn ranked(
    db: &Connection,
    repo: &str,
    text: &str,
) -> Result<(Vec<RankedWordHit>, bool)> {
    let mut limited = false;
    let mut found = BTreeMap::<String, (bool, BTreeMap<usize, BTreeSet<String>>)>::new();
    let mut st=db.prepare_cached("SELECT n.id,n.name,n.path,f.language FROM names JOIN node n ON n.sid=names.rowid JOIN file f ON f.repo=n.repo AND f.path=n.path WHERE n.repo=? AND names MATCH ? AND lower(f.language) NOT IN ('yaml','yml','properties') AND lower(n.path) NOT GLOB '*.yaml' AND lower(n.path) NOT GLOB '*.yml' AND lower(n.path) NOT GLOB '*.properties'  AND n.kind IN ('class','interface','struct','enum','trait','function','method','property','field','constant','variable','type_alias','protocol') AND length(CAST(n.id AS BLOB)) BETWEEN 1 AND 2048 AND length(CAST(n.name AS BLOB)) BETWEEN 1 AND 512 AND length(CAST(n.path AS BLOB)) <= 4096 AND length(f.language)<=64 LIMIT ?")?;
    let words = words(text);
    let groups = lex::alias_groups(
        &words
            .iter()
            .map(|w| w.alternatives.iter().map(|a| a.join(" ")).collect())
            .collect::<Vec<_>>(),
    );
    let mut labels = BTreeMap::new();
    for (w, group) in words.iter().zip(groups) {
        labels.entry(group).or_insert(&w.original);
        let terms = w
            .alternatives
            .iter()
            .map(|parts| {
                format!(
                    "({})",
                    parts
                        .iter()
                        .map(|p| format!("\"{p}\""))
                        .collect::<Vec<_>>()
                        .join(" AND ")
                )
            })
            .collect::<Vec<_>>()
            .join(" OR ");
        let query = format!("segments : ({terms})");
        let matches = st
            .query_map(params![repo, query, PER_WORD + 1], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if matches.len() > PER_WORD {
            limited = true;
            continue;
        }
        let mut matched = Vec::new();
        let mut names = BTreeSet::new();
        for (sid, name, path, language) in matches {
            if !display_source_allowed(&path, &language) {
                continue;
            }
            let parts = lex::sequence(&name);
            let witnesses = w
                .alternatives
                .iter()
                .filter(|a| parts.windows(a.len()).any(|p| p == a.as_slice()))
                .map(|a| a.join(" "))
                .collect::<BTreeSet<_>>();
            if !witnesses.is_empty() {
                names.insert(name);
                matched.push((sid, witnesses))
            }
        }
        let rare_cluster =
            (2..=12).contains(&names.len()) && w.alternatives[0][0].encode_utf16().count() >= 5;
        for (sid, witnesses) in matched {
            let item = found.entry(sid).or_default();
            item.0 |= w.shaped || rare_cluster;
            item.1.entry(group).or_default().extend(witnesses);
        }
    }
    let mut ordered = Vec::new();
    for (sid, (qualified, terms)) in found {
        // A plural and its spelling alternative cannot masquerade as two
        // independent words. Use the actual constituents that survived.
        let mut used = BTreeSet::new();
        let mut matched_words = vec![];
        for (group, term) in terms {
            if let Some(t) = term.into_iter().find(|t| !used.contains(t)) {
                used.insert(t);
                matched_words.push(labels[&group].clone());
            }
        }
        if qualified || used.len() >= 2 {
            matched_words.sort();
            ordered.push((std::cmp::Reverse(used.len()), sid, matched_words));
        }
    }
    ordered.sort();
    limited |= ordered.len() > MAX_EXTRA;
    ordered.truncate(MAX_EXTRA);
    Ok((ordered, limited))
}

/// A bag of bare names (not a prose question) can identify its declaring
/// file. A single colliding verb, filename, or import is insufficient.
pub(crate) fn named_siblings(words: &[&str], nodes: &[Node]) -> BTreeSet<String> {
    if !(2..=lex::MAX_WORDS).contains(&words.len())
        || !words
            .iter()
            .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()))
    {
        return BTreeSet::new();
    }
    let q: BTreeSet<_> = words.iter().copied().collect();
    if q.len() < 2 {
        return BTreeSet::new();
    }
    let mut files = BTreeMap::<&str, BTreeSet<&str>>::new();
    for n in nodes {
        if q.contains(n.name.as_str())
            && matches!(
                n.kind.as_str(),
                "function" | "method" | "class" | "struct" | "trait" | "interface" | "enum"
            )
        {
            files.entry(&n.file_path).or_default().insert(&n.name);
        }
    }
    files
        .into_iter()
        .filter_map(|(f, actual)| (actual.len() == q.len()).then(|| f.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_complete_bag_of_named_declarations_can_promote_a_sibling_file() {
        let make = |file: &str, kind: &str, name: &str| Node {
            file_path: file.into(),
            kind: kind.into(),
            name: name.into(),
            ..Node::default()
        };
        let nodes = [
            make("a.ts", "method", "check"),
            make("a.ts", "method", "drain"),
            make("b.ts", "class", "drain"),
            make("b.ts", "import", "check"),
        ];
        assert_eq!(
            named_siblings(&["check", "drain"], &nodes),
            BTreeSet::from(["a.ts".to_owned()])
        );
        for q in [
            vec!["check"],
            vec!["drain", "drain"],
            vec!["check", "drain", "why"],
            vec!["check", "DRAIN"],
        ] {
            assert!(named_siblings(&q, &nodes).is_empty());
        }
    }
}
