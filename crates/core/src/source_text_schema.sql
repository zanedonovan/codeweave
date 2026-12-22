-- Map a stable SQLite rowid to an opted-in snapshot file. Metadata-only files
-- have no row here and no posting in text_fts. No duplicate copy of file text.
CREATE TABLE text_map (
  sid INTEGER PRIMARY KEY, repo TEXT NOT NULL, path TEXT NOT NULL,
  bytes INTEGER NOT NULL CHECK(bytes >= 0), UNIQUE(repo,path),
  FOREIGN KEY(repo,path) REFERENCES file(repo,path) ON DELETE CASCADE
);
CREATE VIRTUAL TABLE text_fts USING fts5(
  folded, tokenize='trigram case_sensitive 1', content='', contentless_delete=1
);
CREATE TRIGGER forget_text AFTER DELETE ON text_map BEGIN
    DELETE FROM text_fts WHERE rowid=old.sid;
END;
