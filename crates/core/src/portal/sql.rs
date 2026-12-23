use super::*;
use anyhow::{ensure, Context};
use rusqlite::{Connection, OptionalExtension};

struct Sql<'a> {
    db: &'a Connection,
    repo: &'a str,
    incomplete: bool,
}
const SELECT: &str = "SELECT id,name,kind,path,start_line FROM node";
impl Sql<'_> {
    fn nodes(&mut self, predicate: &str, index: &str, order: &str, s: &str) -> Result<Vec<Def>> {
        let sql = format!("{SELECT} INDEXED BY {index} WHERE repo=?1 AND {predicate} ORDER BY {order},sid LIMIT 257");
        let mut stmt = self.db.prepare_cached(&sql)?;
        let mut rows = stmt.query([self.repo, s])?;
        let mut result = Vec::new();
        let mut scanned = 0;
        while let Some(row) = rows.next()? {
            scanned += 1;
            if scanned > 256 {
                self.incomplete = true;
                break;
            }
            if matches!(row.get_ref(2)?.as_str()?, "file" | "import") {
                continue;
            }
            if result.len() == 30 {
                self.incomplete = true;
                break;
            }

            for (i, cap) in [2048, 512, 80, 4096].into_iter().enumerate() {
                ensure!(
                    row.get_ref(i)?.as_bytes()?.len() <= cap,
                    "symbol metadata exceeds display limits"
                )
            }
            result.push(Def {
                id: row.get(0)?,
                name: row.get(1)?,
                kind: row.get(2)?,
                file_path: row.get(3)?,
                start_line: row.get(4)?,
            });
        }
        Ok(result)
    }
}
impl Reader for Sql<'_> {
    fn incomplete(&self) -> bool {
        self.incomplete
    }
    fn exact(&mut self, q: &str) -> Result<Vec<Def>> {
        self.nodes("name=?2", "node_name_exact", "name", q)
    }
    fn alternate(&mut self, q: &str) -> Result<Vec<Def>> {
        self.nodes(
            "name=?2 COLLATE NOCASE",
            "node_name",
            "name COLLATE NOCASE",
            q,
        )
    }
    fn prefix(&mut self, q: &str) -> Result<Vec<Def>> {
        // Filter primary case-sensitive spelling only inside the fixed index window;
        // the secondary prefix lane retains the remaining case variants.
        let mut hits = self.secondary_prefix(q)?;
        hits.retain(|d| d.name.starts_with(q));
        Ok(hits)
    }
    fn secondary_prefix(&mut self, q: &str) -> Result<Vec<Def>> {
        // A bound text parameter with escaped wildcard characters preserves
        // literal prefix semantics and SQLite's normal NOCASE prefix index.
        let escaped = q
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
            + "%";
        self.nodes(
            "name LIKE ?2 ESCAPE '\\'",
            "node_name",
            "name COLLATE NOCASE",
            &escaped,
        )
    }
    fn incoming_paths(&mut self, defs: &[Def]) -> Result<(Vec<String>, bool)> {
        let mut total = BTreeSet::new();
        let mut more = false;
        let mut stmt=self.db.prepare_cached("WITH sites AS MATERIALIZED(SELECT src FROM edge INDEXED BY edge_in WHERE repo=? AND dst=? ORDER BY kind, rowid LIMIT ?) SELECT n.path FROM sites s JOIN node n ON n.repo=? AND n.id=s.src")?;
        let mut fuel = 400usize;
        for d in defs {
            let mut rows = stmt.query(rusqlite::params![self.repo, &d.id, fuel + 1, self.repo])?;
            while let Some(r) = rows.next()? {
                if fuel == 0 {
                    more = true;
                    break;
                }
                fuel -= 1;
                ensure!(
                    r.get_ref(0)?.as_bytes()?.len() <= 4096,
                    "source path exceeds display limit"
                );
                total.insert(r.get::<_, String>(0)?);
            }
        }
        Ok((total.into_iter().collect(), more))
    }
    fn body(&mut self, path: &str, max: usize) -> Result<Body> {
        if !crate::display_source_allowed(path, "") {
            return Ok(Body::Withheld);
        }
        let Some((lang, bytes)) = self
            .db
            .query_row(
                "SELECT language,octet_length(source) FROM file WHERE repo=? AND path=?",
                [self.repo, path],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<usize>>(1)?)),
            )
            .optional()?
        else {
            return Ok(Body::NotStored);
        };
        if !crate::display_source_allowed(path, &lang) {
            return Ok(Body::Withheld);
        }
        let Some(bytes) = bytes else {
            return Ok(Body::NotStored);
        };
        if bytes > max {
            return Ok(Body::OverLimit);
        }
        Ok(Body::Stored(self.db.query_row(
            "SELECT source FROM file WHERE repo=? AND path=?",
            [self.repo, path],
            |r| r.get(0),
        )?))
    }
}
pub(crate) fn query(db: &Connection, repo: &str, rev: &str, args: &Value) -> Result<Value> {
    let obj = args.as_object().context("expected object")?;
    ensure!(
        obj.keys().all(|k| matches!(
            k.as_str(),
            "query"
                | "repo"
                | "file"
                | "suggest"
                | "offset"
                | "atRevision"
                | "graph"
                | "expand"
                | "hint"
        )),
        "unexpected argument"
    );
    let q = args["query"].as_str().context("symbol string required")?;
    ensure!(
        q.len() <= 1024 && !q.chars().any(char::is_control),
        "invalid symbol"
    );
    if let Some(pin) = obj.get("atRevision") {
        ensure!(
            pin.as_str() == Some(rev),
            "snapshot revision changed; restart from the first page"
        )
    }
    let mut store = Sql {
        db,
        repo,
        incomplete: false,
    };
    let flag = |name| -> Result<bool> {
        match obj.get(name) {
            Some(v) => v.as_bool().context("expected boolean option"),
            None => Ok(false),
        }
    };
    let modes = [
        ("graph", flag("graph")?),
        ("expand", flag("expand")?),
        ("hint", flag("hint")?),
    ];
    let active = modes.iter().filter(|(_, yes)| *yes).collect::<Vec<_>>();
    if !active.is_empty() {
        ensure!(
            active.len() == 1
                && !obj.contains_key("suggest")
                && !obj.contains_key("file")
                && !obj.contains_key("offset"),
            "incompatible navigation options"
        );
        return match active[0].0 {
            "graph" => {
                ensure!(valid_term(q), "invalid symbol");
                super::navigation::named(db, repo, q, &mut store)
            }
            "expand" => {
                ensure!(
                    obj.contains_key("atRevision"),
                    "exact expansion requires atRevision"
                );
                super::navigation::expand(db, repo, q)
            }
            _ => {
                ensure!(q.is_empty(), "hint does not accept a symbol");
                super::navigation::hint(db, repo)
            }
        };
    }
    ensure!(valid_term(q), "invalid symbol");
    let suggest = if let Some(v) = obj.get("suggest") {
        v.as_bool().context("suggest must be boolean")?
    } else {
        false
    };
    if let Some(f) = obj.get("file") {
        ensure!(
            !suggest && !obj.contains_key("offset"),
            "incompatible viewer options"
        );
        return viewer(
            &mut store,
            f.as_str().context("file must be relative path")?,
            q,
        );
    }
    if suggest {
        ensure!(
            !obj.contains_key("offset"),
            "incompatible suggestion options"
        );
        return suggestions(&mut store, q);
    }
    let offset = if let Some(v) = obj.get("offset") {
        usize::try_from(v.as_u64().context("invalid offset")?)?
    } else {
        0
    };
    uses(&mut store, q, offset)
}
