use rusqlite_migration::{M, Migrations};

/// The ordered migrations; append only, never edit a shipped one.
pub(crate) fn migrations() -> Migrations<'static> {
    Migrations::new(vec![M::up(
        "
CREATE TABLE dictations (
    id          INTEGER PRIMARY KEY,
    started_at  INTEGER NOT NULL,
    ended_at    INTEGER,
    app         TEXT,
    engine      TEXT NOT NULL,
    audio_path  TEXT,
    duration_s  REAL NOT NULL DEFAULT 0,
    inserted    INTEGER NOT NULL DEFAULT 0,
    deleted_at  INTEGER,
    source_id   TEXT UNIQUE
);
CREATE INDEX dictations_started ON dictations(started_at DESC, id DESC);
CREATE INDEX dictations_app ON dictations(app);

CREATE TABLE segments (
    id             INTEGER PRIMARY KEY,
    dictation_id   INTEGER NOT NULL REFERENCES dictations(id) ON DELETE CASCADE,
    idx            INTEGER NOT NULL,
    start          REAL NOT NULL,
    end            REAL NOT NULL,
    raw            TEXT NOT NULL,
    text           TEXT NOT NULL,
    clean          TEXT,
    clean_rejected TEXT,
    proc_s         REAL NOT NULL DEFAULT 0,
    latency_s      REAL NOT NULL DEFAULT 0,
    engine         TEXT NOT NULL DEFAULT '',
    clean_ms       INTEGER,
    UNIQUE (dictation_id, idx)
);

CREATE VIRTUAL TABLE segments_fts USING fts5(
    best, raw, tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER segments_ai AFTER INSERT ON segments BEGIN
    INSERT INTO segments_fts(rowid, best, raw)
    VALUES (new.id, COALESCE(new.clean, new.text), new.raw);
END;
CREATE TRIGGER segments_au AFTER UPDATE ON segments BEGIN
    DELETE FROM segments_fts WHERE rowid = old.id;
    INSERT INTO segments_fts(rowid, best, raw)
    VALUES (new.id, COALESCE(new.clean, new.text), new.raw);
END;
CREATE TRIGGER segments_ad AFTER DELETE ON segments BEGIN
    DELETE FROM segments_fts WHERE rowid = old.id;
END;
",
    )])
}
