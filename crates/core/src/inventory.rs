//! Small read views used for listing, without loading node or edge data.
use crate::Store;
use anyhow::Result;
use rusqlite::OptionalExtension;

impl Store {
    /// Counts the selected repository, or the sole repository when unambiguous.
    /// No implicit selection if zero/multiple repositories are published, and
    /// the nested subqueries share one SQLite statement snapshot.
    pub fn selected_file_count(&self, repo: Option<&str>) -> Result<Option<u64>> {
        Ok(self
            .db
            .query_row(
                "SELECT (SELECT count(*) FROM file f WHERE f.repo=r.id)
            FROM repo r WHERE r.id=coalesce(?1, (SELECT min(id) FROM
              (SELECT id FROM repo LIMIT 2) HAVING count(*)=1))",
                [repo],
                |r| r.get(0),
            )
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GraphFile, Snapshot};
    #[test]
    fn zero_one_many_explicit_and_unknown_counts_are_unambiguous() {
        let mut s = Store::memory().unwrap();
        assert_eq!(s.selected_file_count(None).unwrap(), None);
        for (i, key) in ["a", "b"].into_iter().enumerate() {
            s.replace(&Snapshot {
                repo: key.into(),
                revision: "one".into(),
                files: (0..i)
                    .map(|k| GraphFile {
                        path: format!("{k}.py"),
                        language: "python".into(),
                        content_hash: k.to_string(),
                        ..Default::default()
                    })
                    .collect(),
            })
            .unwrap();
            assert_eq!(s.selected_file_count(Some(key)).unwrap(), Some(i as u64));
            assert_eq!(
                s.selected_file_count(None).unwrap(),
                if i == 0 { Some(0) } else { None }
            );
        }
        assert_eq!(s.selected_file_count(Some("unknown")).unwrap(), None);
    }
}
