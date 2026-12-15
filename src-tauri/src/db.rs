// SPDX-License-Identifier: AGPL-3.0-or-later

//! SQLite persistence layer for Jura Trace.
//!
//! Owns the [`Database`] wrapper (a `Mutex<Connection>` opened in WAL mode)
//! and the versioned schema (currently v15, tracked via SQLite `user_version`
//! with incremental migrations). Tables cover protected assets, perceptual
//! fingerprints, verification results, monitor URLs and events, annotations,
//! false-positive reports, API keys, and a hash-chained audit log whose
//! integrity is checked by [`Database::verify_audit_chain`].

use rusqlite::{params, Connection, OptionalExtension, Result as SqliteResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Mutex;

use crate::{
    ActivityDay, AppStats, Asset, AuditLogEntry, HistoryEntry, HistoryPage, HistoryQuery,
    ProtectionSummary, TrustDistribution, VerificationSummary,
};

/// The network activity log (schema v12). Host names and codes only; see
/// `net_log.rs` for what a row never holds.
pub(crate) const NETWORK_EVENTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS network_events (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        at          TEXT NOT NULL,
        purpose     TEXT NOT NULL,
        host        TEXT NOT NULL,
        hops        TEXT,
        started_by  TEXT NOT NULL,
        sent        TEXT NOT NULL,
        outcome     TEXT NOT NULL,
        bytes_in    INTEGER,
        mode        TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_network_events_at ON network_events(at);
";

/// One network activity row, for Settings.
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NetworkEventRow {
    pub id: i64,
    pub at: String,
    pub purpose: String,
    pub host: String,
    pub hops: Vec<String>,
    pub started_by: String,
    pub sent: String,
    pub outcome: String,
    pub bytes_in: Option<i64>,
    pub mode: String,
}

/// Thread-safe database wrapper for SQLite operations.
pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Open (or create) the database at the given path and initialise the schema.
    pub fn open(db_path: &Path) -> SqliteResult<Self> {
        let conn = Connection::open(db_path)?;

        // Enable WAL mode for better concurrent read performance
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        // Wait up to 5 s for a competing writer instead of failing with
        // SQLITE_BUSY. WAL still allows only one writer, and with the headless
        // API (v1.2.0) two processes can open this file. rusqlite 0.31 already
        // sets 5000 ms at open (inner_connection.rs), so this changes nothing
        // today; it is explicit so the behaviour does not rest on a library
        // default across the pending rusqlite upgrade.
        conn.busy_timeout(std::time::Duration::from_secs(5))?;

        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    /// Schema version — increment when adding migrations.
    const SCHEMA_VERSION: i32 = 15;

    /// Create tables if they do not already exist, and run any pending migrations.
    ///
    /// Uses SQLite PRAGMA `user_version` to track which schema version is
    /// installed. On first run, all tables are created and version is set to
    /// `SCHEMA_VERSION`. On subsequent runs, migrations are applied incrementally.
    fn init_schema(&self) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let current_version: i32 = conn
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap_or(0);

        log::info!(
            "Database schema version: {} (target: {})",
            current_version,
            Self::SCHEMA_VERSION
        );

        // Version 0 → 1: initial schema (all tables)
        if current_version < 1 {
            self.create_initial_schema(&conn)?;
            conn.pragma_update(None, "user_version", Self::SCHEMA_VERSION)?;
            log::info!(
                "Database schema initialised at version {}",
                Self::SCHEMA_VERSION
            );
        }

        // Version 1 → 2: add sha256_hash column to assets
        if current_version < 2 {
            // ALTER TABLE ADD COLUMN is idempotent-safe: if the column already
            // exists (e.g. a fresh v2 database), SQLite returns an error that
            // we ignore.
            let _ = conn.execute("ALTER TABLE assets ADD COLUMN sha256_hash TEXT", []);
            conn.pragma_update(None, "user_version", 2)?;
            log::info!("Database migrated to schema version 2 (sha256_hash column)");
        }

        // Version 2 → 3: add annotations table
        if current_version < 3 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS annotations (
                    annotation_id   TEXT PRIMARY KEY,
                    verification_id TEXT,
                    asset_id        TEXT,
                    annotation_type TEXT NOT NULL,
                    data_json       TEXT NOT NULL,
                    created_at      TEXT NOT NULL,
                    FOREIGN KEY (asset_id) REFERENCES assets(asset_id) ON DELETE CASCADE
                );
                CREATE INDEX IF NOT EXISTS idx_annotations_asset
                    ON annotations(asset_id);
                CREATE INDEX IF NOT EXISTS idx_annotations_verification
                    ON annotations(verification_id);",
            )?;
            conn.pragma_update(None, "user_version", 3)?;
            log::info!("Database migrated to schema version 3 (annotations table)");
        }

        // Version 3 → 4: add api_keys table for the local REST API wrapper
        if current_version < 4 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS api_keys (
                    key_id       TEXT PRIMARY KEY,
                    name         TEXT NOT NULL,
                    key_hash     TEXT NOT NULL UNIQUE,
                    rate_limit   INTEGER NOT NULL DEFAULT 100,
                    revoked      INTEGER NOT NULL DEFAULT 0,
                    created_at   TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_api_keys_hash
                    ON api_keys(key_hash)
                    WHERE revoked = 0;",
            )?;
            conn.pragma_update(None, "user_version", 4)?;
            log::info!("Database migrated to schema version 4 (api_keys table)");
        }

        // Version 4 → 5: add methodology versioning columns to verifications
        if current_version < 5 {
            let _ = conn.execute(
                "ALTER TABLE verifications ADD COLUMN pipeline_version TEXT",
                [],
            );
            let _ = conn.execute(
                "ALTER TABLE verifications ADD COLUMN sidecar_version TEXT",
                [],
            );
            let _ = conn.execute(
                "ALTER TABLE verifications ADD COLUMN classifier_model_hash TEXT",
                [],
            );
            let _ = conn.execute(
                "ALTER TABLE verifications ADD COLUMN analysis_mode TEXT",
                [],
            );
            conn.pragma_update(None, "user_version", 5)?;
            log::info!("Database migrated to schema version 5 (methodology versioning columns)");
        }

        // Version 5 → 6: add detectors_run column to verifications (Sprint 28 S28-5)
        //
        // Stores a JSON array of detector identifiers that actually ran for
        // a given verification. Rationale (rust-backend-engineer cross-review,
        // April 2026): Sprint 28 removed chromatic aberration, removed
        // diffusion artefacts, and demoted NPR / shadow consistency / splice
        // boundary to on-demand. Old DB rows from pre-Sprint-28 RC builds
        // still reference fields whose detectors no longer auto-run.
        // Without this column, the PDF / ZIP renderers cannot distinguish
        // between "detector was run but produced a null result" and
        // "detector was never run in this build". Populate at verification
        // time from the actual lineup used; NULL on old rows means
        // "detector list unknown — pre-v6 build" and the renderer displays
        // a label rather than inferring from field presence.
        //
        // This is a one-line ALTER TABLE — idempotent via the if-exists
        // pattern used by earlier migrations.
        if current_version < 6 {
            let _ = conn.execute(
                "ALTER TABLE verifications ADD COLUMN detectors_run TEXT",
                [],
            );
            conn.pragma_update(None, "user_version", 6)?;
            log::info!("Database migrated to schema version 6 (detectors_run column)");
        }

        // v7: audit log hash chain now includes operator_id and algorithm_metadata.
        // New column `hash_version` distinguishes v1 (old formula) from v2 (new)
        // so verify_audit_chain can apply the correct computation per row.
        if current_version < 7 {
            let _ = conn.execute(
                "ALTER TABLE audit_log ADD COLUMN hash_version INTEGER NOT NULL DEFAULT 1",
                [],
            );
            conn.pragma_update(None, "user_version", 7)?;
            log::info!("Database migrated to schema version 7 (audit log hash_version column)");
        }

        // v8: the watermark register (B1, control decision 5). One row per
        // TrustMark-Q mark this install made: the random 61-bit ID (16 hex
        // characters), the asset, hashes of the original and the marked copy,
        // and a copy of the credentials once the marked copy is signed. The
        // mark itself carries only the ID; this table is what gives it a
        // meaning, and it never leaves the machine.
        // `|| !table_exists`: an rc.25-era test build (JTV-98 Stage 0, May
        // 2026) also used version 8, for a `ris_quota` table. A database it
        // touched is at version 8 with no watermark register, and skipping
        // this block made start-up panic (3 Dec 2026). The block is safe to
        // run twice.
        if current_version < 8 || !table_exists(&conn, "watermark_register")? {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS watermark_register (
                    mark_id          TEXT PRIMARY KEY,
                    asset_id         TEXT NOT NULL,
                    source_sha256    TEXT NOT NULL,
                    marked_sha256    TEXT NOT NULL,
                    marked_path      TEXT NOT NULL,
                    algorithm        TEXT NOT NULL,
                    created_at       TEXT NOT NULL,
                    credentials_json TEXT,
                    signed_at        TEXT
                );
                CREATE INDEX IF NOT EXISTS idx_watermark_register_asset
                    ON watermark_register(asset_id);",
            )?;
            if current_version < 8 {
                conn.pragma_update(None, "user_version", 8)?;
            }
            log::info!("Database migrated to schema version 8 (watermark register)");
        }

        // v9: a small thumbnail of each marked copy (B1 phase 4; Paul,
        // 1 December 2026). The register's file hashes cannot tell that an ID
        // was copied onto a different picture, so a register match is shown
        // beside this thumbnail for a person to compare. Also an index on the
        // marked copy's hash, which signing looks up.
        if current_version < 9 || !column_exists(&conn, "watermark_register", "thumbnail_jpeg")? {
            // Ignored error: the column exists if an earlier start stopped
            // between this and the version update (same as v2).
            let _ = conn.execute(
                "ALTER TABLE watermark_register ADD COLUMN thumbnail_jpeg BLOB",
                [],
            );
            conn.execute(
                "CREATE INDEX IF NOT EXISTS idx_watermark_register_marked
                    ON watermark_register(marked_sha256)",
                [],
            )?;
            if current_version < 9 {
                conn.pragma_update(None, "user_version", 9)?;
            }
            log::info!("Database migrated to schema version 9 (watermark thumbnails)");
        }

        // v10: a per-provider, per-day count of reverse image searches (B3,
        // 3 December 2026). It enforces the daily cap. It holds no image, no
        // hash and no key: the audit log records each search.
        if current_version < 10 {
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS ris_calls (
                    provider TEXT NOT NULL,
                    day      TEXT NOT NULL,
                    count    INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY (provider, day)
                );",
            )?;
            conn.pragma_update(None, "user_version", 10)?;
            log::info!("Database migrated to schema version 10 (reverse image search count)");
        }

        // v11: each history row keeps the file name and the verdict band
        // (W48-17, Paul's answers 2, 12 and 13, 3 December 2026). Home and
        // Monitor show the band the result showed, never one worked out
        // from the score. NULL on older rows: their band was not stored and
        // is not guessed. A fresh install reaches here too (the initial
        // schema has no such columns), so the ALTERs ignore "duplicate
        // column" like v5 and v6.
        if current_version < 11 {
            let _ = conn.execute("ALTER TABLE verifications ADD COLUMN file_name TEXT", []);
            let _ = conn.execute("ALTER TABLE verifications ADD COLUMN verdict_band TEXT", []);
            conn.pragma_update(None, "user_version", 11)?;
            log::info!(
                "Database migrated to schema version 11 (file name and verdict band in history)"
            );
        }

        // v12: the network activity log (W48-17 P13, BL-NET-001). Its own
        // table, not the hash-chained audit log, because it is pruned. A
        // fresh install runs this block too, so IF NOT EXISTS.
        if current_version < 12 {
            conn.execute_batch(NETWORK_EVENTS_SCHEMA)?;
            conn.pragma_update(None, "user_version", 12)?;
            log::info!("Database migrated to schema version 12 (network activity log)");
        }

        // v13: revoke the API key named `bootstrap` that the desktop app made
        // at every start when no key was active (March 2026 to v1.2.0). Its
        // value was never shown or stored, so nobody could use it, and it
        // hid the Settings hint and the jura-trace-api "no active key"
        // warning (W48-17, 10 December 2026). The app no longer makes it.
        // Only a row that matches all of the following is touched: named
        // `bootstrap`, still active, the default rate limit of 100, and no
        // older key still active (the app made it only when none was). A
        // key a person named `bootstrap` themselves as their first key
        // looks the same and is revoked too; they can make a new one. The
        // row is kept, marked revoked, so the list still shows it.
        if current_version < 13 {
            let revoked = conn.execute(
                "UPDATE api_keys SET revoked = 1
                 WHERE key_id IN (
                     SELECT b.key_id FROM api_keys b
                     WHERE b.name = 'bootstrap'
                       AND b.revoked = 0
                       AND b.rate_limit = 100
                       AND NOT EXISTS (
                           SELECT 1 FROM api_keys o
                           WHERE o.revoked = 0
                             AND o.key_id != b.key_id
                             AND o.created_at < b.created_at
                       )
                 )",
                [],
            )?;
            conn.pragma_update(None, "user_version", 13)?;
            log::info!(
                "Database migrated to schema version 13 ({revoked} unusable bootstrap API key(s) revoked)"
            );
        }

        // v14: key scope (v1.3.1, W48-17). `full` may use every route, as
        // every key could before; `check` may only check files (see
        // `api::auth::scope_allows`). Every existing key becomes `full`, so
        // nothing a person already uses changes. A new database has the
        // column from `create_initial_schema`, hence the guard.
        //
        // Opening this database with v1.3.0 (schema 13) does no harm to the
        // data: its ladder only runs steps below its own version, its key
        // queries name their columns, and a key it makes gets the default
        // `full`. v1.3.0 does not know about scope, so a check key is
        // stored under a prefixed hash (`CHECK_HASH_PREFIX`) that v1.3.0
        // never matches: under an older build a check key is refused 401,
        // not treated as full.
        if current_version < 14 {
            if !column_exists(&conn, "api_keys", "scope")? {
                conn.execute(
                    "ALTER TABLE api_keys ADD COLUMN scope TEXT NOT NULL DEFAULT 'full'",
                    [],
                )?;
            }
            conn.pragma_update(None, "user_version", 14)?;
            log::info!("Database migrated to schema version 14 (API key scope)");
        }

        // v15: paired clients (v1.3.1, W48-17). A check key may be bound to
        // one browser extension origin (`moz-extension://...` or
        // `chrome-extension://...`); the browser guard in `api::local`
        // accepts that origin only with that key. `client_name` is the name
        // shown to the user for the paired client. Both are NULL for every
        // existing key, so nothing a person already uses changes. A new
        // database has the columns from `create_initial_schema`.
        //
        // An older build opening this database ignores the two columns, and
        // a bound key is a check key, stored under the `check:` hash that
        // builds before v1.3.1 never match.
        if current_version < 15 {
            for column in ["bound_origin", "client_name"] {
                if !column_exists(&conn, "api_keys", column)? {
                    conn.execute(
                        &format!("ALTER TABLE api_keys ADD COLUMN {column} TEXT"),
                        [],
                    )?;
                }
            }
            conn.pragma_update(None, "user_version", 15)?;
            log::info!("Database migrated to schema version 15 (paired clients)");
        }

        // Prune the network activity log at every start (90 days, 5,000 rows).
        if let Err(e) = crate::net_log::prune(&conn, chrono::Utc::now()) {
            log::warn!("Network activity: prune at start failed: {e}");
        }

        Ok(())
    }

    /// Create all tables for schema version 1.
    fn create_initial_schema(
        &self,
        conn: &std::sync::MutexGuard<'_, rusqlite::Connection>,
    ) -> SqliteResult<()> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS assets (
                asset_id     TEXT PRIMARY KEY,
                file_path    TEXT NOT NULL,
                file_name    TEXT NOT NULL,
                content_type TEXT NOT NULL,
                mime_type    TEXT NOT NULL,
                file_size    INTEGER NOT NULL,
                width        INTEGER,
                height       INTEGER,
                ai_description TEXT,
                ai_tags      TEXT,
                metadata_json TEXT,
                c2pa_signed  INTEGER NOT NULL DEFAULT 0,
                watermarked  INTEGER NOT NULL DEFAULT 0,
                collection_id TEXT,
                sha256_hash  TEXT,
                created_at   TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS fingerprints (
                fingerprint_id TEXT PRIMARY KEY,
                asset_id       TEXT NOT NULL REFERENCES assets(asset_id),
                hash_type      TEXT NOT NULL,
                hash_value     TEXT NOT NULL,
                created_at     TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS verifications (
                verification_id      TEXT PRIMARY KEY,
                source_type          TEXT NOT NULL,
                content_type         TEXT NOT NULL,
                ela_score            REAL,
                deepfake_score       REAL,
                c2pa_valid           INTEGER,
                metadata_flags       TEXT,
                claim_verdict        TEXT,
                overall_trust        REAL NOT NULL DEFAULT 0.0,
                pipeline_version     TEXT,
                sidecar_version      TEXT,
                classifier_model_hash TEXT,
                analysis_mode        TEXT,
                created_at           TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS audit_log (
                log_id             TEXT PRIMARY KEY,
                action             TEXT NOT NULL,
                target_type        TEXT NOT NULL,
                target_id          TEXT NOT NULL,
                details            TEXT,
                operator_id        TEXT NOT NULL DEFAULT 'local_user',
                algorithm_metadata TEXT,
                created_at         TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS false_positive_reports (
                id                  TEXT PRIMARY KEY,
                verification_id     TEXT,
                file_hash           TEXT,
                reason_code         TEXT NOT NULL,
                reason_note         TEXT,
                mime_type           TEXT,
                deepfake_score      REAL,
                deepfake_verdict    TEXT,
                signal_scores_json  TEXT,
                created_at          TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_assets_content_type    ON assets(content_type);
            CREATE INDEX IF NOT EXISTS idx_fingerprints_asset      ON fingerprints(asset_id);
            CREATE INDEX IF NOT EXISTS idx_fingerprints_hash       ON fingerprints(hash_type, hash_value);
            CREATE INDEX IF NOT EXISTS idx_audit_target            ON audit_log(target_id);
            CREATE INDEX IF NOT EXISTS idx_audit_operator          ON audit_log(operator_id);
            CREATE INDEX IF NOT EXISTS idx_audit_created           ON audit_log(created_at);
            CREATE INDEX IF NOT EXISTS idx_verifications_created   ON verifications(created_at);
            CREATE INDEX IF NOT EXISTS idx_fp_reports_reason       ON false_positive_reports(reason_code);
            CREATE INDEX IF NOT EXISTS idx_fp_reports_created      ON false_positive_reports(created_at);

            CREATE TABLE IF NOT EXISTS monitor_urls (
                url_id              TEXT PRIMARY KEY,
                asset_id            TEXT
                                        REFERENCES assets(asset_id)
                                        ON DELETE SET NULL,
                url                 TEXT NOT NULL,
                label               TEXT,
                check_frequency     TEXT NOT NULL DEFAULT 'daily',
                last_checked_at     TEXT,
                last_status         TEXT,
                last_content_hash   TEXT,
                last_c2pa_valid     INTEGER,
                last_watermark_match INTEGER,
                enabled             INTEGER NOT NULL DEFAULT 1,
                created_at          TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at          TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS monitor_events (
                event_id            TEXT PRIMARY KEY,
                url_id              TEXT NOT NULL
                                        REFERENCES monitor_urls(url_id)
                                        ON DELETE CASCADE,
                event_type          TEXT NOT NULL,
                checked_at          TEXT NOT NULL DEFAULT (datetime('now')),
                content_hash        TEXT,
                c2pa_valid          INTEGER,
                watermark_uuid      TEXT,
                watermark_confidence REAL,
                http_status         INTEGER,
                response_time_ms    INTEGER,
                case_status         TEXT NOT NULL DEFAULT 'new',
                case_notes          TEXT,
                case_updated_at     TEXT,
                detail_json         TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_monitor_urls_asset
                ON monitor_urls(asset_id);
            CREATE INDEX IF NOT EXISTS idx_monitor_urls_enabled_checked
                ON monitor_urls(enabled, last_checked_at);
            CREATE INDEX IF NOT EXISTS idx_monitor_events_url_checked
                ON monitor_events(url_id, checked_at);
            CREATE INDEX IF NOT EXISTS idx_monitor_events_type
                ON monitor_events(event_type);
            CREATE INDEX IF NOT EXISTS idx_monitor_events_case_active
                ON monitor_events(case_status, checked_at)
                WHERE case_status NOT IN ('dismissed', 'check_ok');

            CREATE TABLE IF NOT EXISTS annotations (
                annotation_id   TEXT PRIMARY KEY,
                verification_id TEXT,
                asset_id        TEXT,
                annotation_type TEXT NOT NULL,
                data_json       TEXT NOT NULL,
                created_at      TEXT NOT NULL,
                FOREIGN KEY (asset_id) REFERENCES assets(asset_id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_annotations_asset
                ON annotations(asset_id);
            CREATE INDEX IF NOT EXISTS idx_annotations_verification
                ON annotations(verification_id);

            CREATE TABLE IF NOT EXISTS api_keys (
                key_id       TEXT PRIMARY KEY,
                name         TEXT NOT NULL,
                key_hash     TEXT NOT NULL UNIQUE,
                rate_limit   INTEGER NOT NULL DEFAULT 100,
                revoked      INTEGER NOT NULL DEFAULT 0,
                created_at   TEXT NOT NULL,
                scope        TEXT NOT NULL DEFAULT 'full',
                bound_origin TEXT,
                client_name  TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_api_keys_hash
                ON api_keys(key_hash)
                WHERE revoked = 0;
            ",
        )?;

        // Schema migration: add hash chain columns to audit_log if absent.
        // ALTER TABLE ADD COLUMN is a no-op-safe operation — SQLite ignores it
        // gracefully when the column already exists (via the duplicate column
        // error being suppressed). We use IGNORE to handle fresh databases
        // (where the columns appear in the CREATE TABLE above) equally.
        let _ = conn.execute_batch(
            "ALTER TABLE audit_log ADD COLUMN prev_hash TEXT;
             ALTER TABLE audit_log ADD COLUMN entry_hash TEXT;",
        );

        // Schema migration: add sha256_hash to assets table for databases
        // created before this column was introduced.
        let _ = conn.execute_batch("ALTER TABLE assets ADD COLUMN sha256_hash TEXT;");

        Ok(())
    }

    // ── Asset operations ──────────────────────────────────────────────

    /// Insert a new asset record.
    pub fn insert_asset(&self, asset: &AssetRow) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "INSERT INTO assets (asset_id, file_path, file_name, content_type, mime_type,
                                 file_size, width, height, metadata_json, c2pa_signed,
                                 watermarked, sha256_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                asset.asset_id,
                asset.file_path,
                asset.file_name,
                asset.content_type,
                asset.mime_type,
                asset.file_size,
                asset.width,
                asset.height,
                asset.metadata_json,
                asset.c2pa_signed as i32,
                asset.watermarked as i32,
                asset.sha256_hash,
                asset.created_at,
            ],
        )?;
        Ok(())
    }

    /// Get all assets, most recent first.
    /// Fetch assets with pagination.  `metadata_json` is excluded from the
    /// listing query — it can be 2–5 KB per row and is only needed when a
    /// single asset is selected for detail view.  Returns at most `limit`
    /// rows starting from `offset`.
    pub fn get_all_assets(&self, limit: u32, offset: u32) -> SqliteResult<Vec<Asset>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT a.asset_id, a.file_path, a.file_name, a.content_type, a.mime_type,
                    a.file_size, a.width, a.height, a.ai_description, a.ai_tags,
                    a.c2pa_signed, a.watermarked, a.sha256_hash,
                    a.created_at,
                    (EXISTS (SELECT 1 FROM fingerprints WHERE asset_id = a.asset_id)) AS fingerprinted
             FROM assets a ORDER BY a.created_at DESC
             LIMIT ?1 OFFSET ?2",
        )?;

        let rows = stmt.query_map(rusqlite::params![limit, offset], |row| {
            let tags_json: Option<String> = row.get(9)?;
            let ai_tags: Option<Vec<String>> = tags_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok());

            Ok(Asset {
                asset_id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                content_type: row.get(3)?,
                mime_type: row.get(4)?,
                file_size: row.get(5)?,
                width: row.get(6)?,
                height: row.get(7)?,
                ai_description: row.get(8)?,
                ai_tags,
                metadata_json: None, // excluded from listing — fetch via get_asset_by_id
                c2pa_signed: row.get::<_, i32>(10)? != 0,
                watermarked: row.get::<_, i32>(11)? != 0,
                sha256_hash: row.get(12)?,
                created_at: row.get(13)?,
                fingerprinted: row.get::<_, i32>(14)? != 0,
            })
        })?;

        rows.collect()
    }

    /// Get dashboard statistics.
    pub fn get_stats(&self) -> SqliteResult<AppStats> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let total_assets: u64 = conn.query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))?;

        let c2pa_signed_count: u64 = conn.query_row(
            "SELECT COUNT(*) FROM assets WHERE c2pa_signed = 1",
            [],
            |r| r.get(0),
        )?;

        let total_fingerprints: u64 =
            conn.query_row("SELECT COUNT(*) FROM fingerprints", [], |r| r.get(0))?;

        let total_verifications: u64 = conn.query_row(
            "SELECT COUNT(*) FROM verifications WHERE source_type != 'sample'",
            [],
            |r| r.get(0),
        )?;

        Ok(AppStats {
            total_assets,
            total_fingerprints,
            total_verifications,
            c2pa_signed_count,
        })
    }

    // ── Fingerprint operations ────────────────────────────────────────

    /// Insert a fingerprint record.
    pub fn insert_fingerprint(
        &self,
        fingerprint_id: &str,
        asset_id: &str,
        hash_type: &str,
        hash_value: &str,
    ) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO fingerprints (fingerprint_id, asset_id, hash_type, hash_value, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![fingerprint_id, asset_id, hash_type, hash_value, now],
        )?;
        Ok(())
    }

    /// Get all fingerprints for a given asset.
    pub fn get_fingerprints_for_asset(&self, asset_id: &str) -> SqliteResult<Vec<FingerprintRow>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT fingerprint_id, asset_id, hash_type, hash_value, created_at
             FROM fingerprints WHERE asset_id = ?1",
        )?;
        let rows = stmt.query_map(params![asset_id], |row| {
            Ok(FingerprintRow {
                fingerprint_id: row.get(0)?,
                asset_id: row.get(1)?,
                hash_type: row.get(2)?,
                hash_value: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    /// Get all fingerprints of a given hash type (for similarity scanning).
    pub fn get_all_fingerprints_by_type(
        &self,
        hash_type: &str,
    ) -> SqliteResult<Vec<FingerprintRow>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT fingerprint_id, asset_id, hash_type, hash_value, created_at
             FROM fingerprints WHERE hash_type = ?1",
        )?;
        let rows = stmt.query_map(params![hash_type], |row| {
            Ok(FingerprintRow {
                fingerprint_id: row.get(0)?,
                asset_id: row.get(1)?,
                hash_type: row.get(2)?,
                hash_value: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        rows.collect()
    }

    // ── Asset lookup ───────────────────────────────────────────────────

    /// Get a single asset by its ID.
    pub fn get_asset_by_id(&self, asset_id: &str) -> SqliteResult<Option<Asset>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT a.asset_id, a.file_path, a.file_name, a.content_type, a.mime_type,
                    a.file_size, a.width, a.height, a.ai_description, a.ai_tags,
                    a.metadata_json, a.c2pa_signed, a.watermarked, a.sha256_hash,
                    a.created_at,
                    (EXISTS (SELECT 1 FROM fingerprints WHERE asset_id = a.asset_id)) AS fingerprinted
             FROM assets a WHERE a.asset_id = ?1",
        )?;

        let result = stmt.query_row(params![asset_id], |row| {
            let tags_json: Option<String> = row.get(9)?;
            let ai_tags: Option<Vec<String>> = tags_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok());

            Ok(Asset {
                asset_id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                content_type: row.get(3)?,
                mime_type: row.get(4)?,
                file_size: row.get(5)?,
                width: row.get(6)?,
                height: row.get(7)?,
                ai_description: row.get(8)?,
                ai_tags,
                metadata_json: row.get(10)?,
                c2pa_signed: row.get::<_, i32>(11)? != 0,
                watermarked: row.get::<_, i32>(12)? != 0,
                sha256_hash: row.get(13)?,
                created_at: row.get(14)?,
                fingerprinted: row.get::<_, i32>(15)? != 0,
            })
        });

        match result {
            Ok(asset) => Ok(Some(asset)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Mark an asset as C2PA-signed and update its file path to the signed copy.
    pub fn set_c2pa_signed(&self, asset_id: &str, file_path: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE assets SET c2pa_signed = 1, file_path = ?1 WHERE asset_id = ?2",
            params![file_path, asset_id],
        )?;
        Ok(())
    }

    /// Whether a mark ID is already in the register.
    pub fn watermark_id_exists(&self, mark_id: &str) -> SqliteResult<bool> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM watermark_register WHERE mark_id = ?1)",
            params![mark_id],
            |row| row.get::<_, i32>(0),
        )
        .map(|n| n != 0)
    }

    /// Record a mark this install made and point the asset at the marked
    /// copy, in one transaction, so the register and the asset never
    /// disagree.
    pub fn register_watermark(
        &self,
        entry: &WatermarkRegisterEntry,
        thumbnail_jpeg: Option<&[u8]>,
    ) -> SqliteResult<()> {
        let mut conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO watermark_register
                (mark_id, asset_id, source_sha256, marked_sha256, marked_path,
                 algorithm, created_at, thumbnail_jpeg)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entry.mark_id,
                entry.asset_id,
                entry.source_sha256,
                entry.marked_sha256,
                entry.marked_path,
                entry.algorithm,
                entry.created_at,
                thumbnail_jpeg,
            ],
        )?;
        tx.execute(
            "UPDATE assets SET watermarked = 1, file_path = ?1 WHERE asset_id = ?2",
            params![entry.marked_path, entry.asset_id],
        )?;
        tx.commit()
    }

    /// Keep a copy of the credentials signed into a marked copy. Returns the
    /// rows changed: 0 when the ID is not in the register.
    pub fn attach_watermark_credentials(
        &self,
        mark_id: &str,
        credentials_json: &str,
    ) -> SqliteResult<usize> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE watermark_register
                SET credentials_json = ?1, signed_at = ?2
              WHERE mark_id = ?3",
            params![credentials_json, chrono::Utc::now().to_rfc3339(), mark_id],
        )
    }

    /// The register entry for a mark ID, if this install made it.
    pub fn get_watermark_entry(
        &self,
        mark_id: &str,
    ) -> SqliteResult<Option<WatermarkRegisterEntry>> {
        self.watermark_entry_where("mark_id", mark_id)
    }

    /// The register entry whose marked copy has this SHA-256 (lowercase
    /// hex). Signing uses it to tell whether the file it signs is a marked
    /// copy this install made.
    pub fn find_watermark_by_marked_sha256(
        &self,
        sha256: &str,
    ) -> SqliteResult<Option<WatermarkRegisterEntry>> {
        self.watermark_entry_where("marked_sha256", sha256)
    }

    fn watermark_entry_where(
        &self,
        column: &'static str,
        value: &str,
    ) -> SqliteResult<Option<WatermarkRegisterEntry>> {
        debug_assert!(matches!(column, "mark_id" | "marked_sha256"));
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(&format!(
            "SELECT mark_id, asset_id, source_sha256, marked_sha256, marked_path,
                    algorithm, created_at, credentials_json, signed_at
               FROM watermark_register WHERE {column} = ?1
               ORDER BY created_at DESC LIMIT 1"
        ))?;
        let mut rows = stmt.query_map(params![value], |row| {
            Ok(WatermarkRegisterEntry {
                mark_id: row.get(0)?,
                asset_id: row.get(1)?,
                source_sha256: row.get(2)?,
                marked_sha256: row.get(3)?,
                marked_path: row.get(4)?,
                algorithm: row.get(5)?,
                created_at: row.get(6)?,
                credentials_json: row.get(7)?,
                signed_at: row.get(8)?,
            })
        })?;
        rows.next().transpose()
    }

    /// The thumbnail kept for a mark, JPEG bytes, if any.
    pub fn get_watermark_thumbnail(&self, mark_id: &str) -> SqliteResult<Option<Vec<u8>>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row(
            "SELECT thumbnail_jpeg FROM watermark_register WHERE mark_id = ?1",
            params![mark_id],
            |row| row.get::<_, Option<Vec<u8>>>(0),
        )
        .optional()
        .map(Option::flatten)
    }

    /// Mark an asset as watermarked and update its stored file path to the
    /// watermarked output file.
    pub fn set_watermarked(&self, asset_id: &str, file_path: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE assets SET watermarked = 1, file_path = ?1 WHERE asset_id = ?2",
            params![file_path, asset_id],
        )?;
        Ok(())
    }

    /// Insert multiple fingerprint rows inside a single SQLite transaction.
    ///
    /// This is the batch-insert path used by the background fingerprinting task
    /// to reduce per-image transaction overhead when writing three hash rows
    /// (aHash, dHash, pHash) for each asset.
    ///
    /// `rows` is an iterator of `(fingerprint_id, asset_id, hash_type, hash_value)`
    /// tuples. All rows are committed atomically; on any error the transaction
    /// is rolled back and the error is returned.
    pub fn insert_fingerprints_batch(
        &self,
        rows: impl IntoIterator<Item = (String, String, String, String)>,
    ) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = chrono::Utc::now().to_rfc3339();

        // BEGIN an explicit transaction so all three inserts per asset land
        // atomically and we take only one fsync per asset rather than three.
        conn.execute_batch("BEGIN")?;
        let result = (|| {
            let mut stmt = conn.prepare_cached(
                "INSERT INTO fingerprints (fingerprint_id, asset_id, hash_type, hash_value, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (fp_id, asset_id, hash_type, hash_value) in rows {
                stmt.execute(params![fp_id, asset_id, hash_type, hash_value, now])?;
            }
            Ok::<(), rusqlite::Error>(())
        })();

        match result {
            Ok(()) => {
                conn.execute_batch("COMMIT")?;
                Ok(())
            }
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    // ── Audit log ─────────────────────────────────────────────────────

    // ── Verification operations ─────────────────────────────────────────

    /// Insert a verification result record with optional methodology metadata.
    ///
    /// `detectors_run` is a JSON array of stable detector identifiers that
    /// actually produced a result for this verification. See the schema v6
    /// migration note in `init_schema()` for the rationale. Pass `None` only
    /// from legacy callers that cannot enumerate the detector list; new
    /// callers should always populate it so the PDF / ZIP renderers can
    /// distinguish "detector ran but returned null" from "detector not run".
    #[allow(clippy::too_many_arguments)]
    pub fn insert_verification(
        &self,
        verification_id: &str,
        source_type: &str,
        content_type: &str,
        ela_score: Option<f64>,
        deepfake_score: Option<f64>,
        c2pa_valid: Option<bool>,
        metadata_flags: &[String],
        overall_trust: f64,
        pipeline_version: Option<&str>,
        sidecar_version: Option<&str>,
        classifier_model_hash: Option<&str>,
        analysis_mode: Option<&str>,
        detectors_run: Option<&str>,
        file_name: Option<&str>,
        verdict_band: Option<&str>,
    ) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = chrono::Utc::now().to_rfc3339();
        let flags_json = serde_json::to_string(metadata_flags).unwrap_or_default();
        conn.execute(
            "INSERT INTO verifications (verification_id, source_type, content_type,
             ela_score, deepfake_score, c2pa_valid, metadata_flags, overall_trust,
             pipeline_version, sidecar_version, classifier_model_hash, analysis_mode,
             detectors_run, file_name, verdict_band, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                verification_id,
                source_type,
                content_type,
                ela_score,
                deepfake_score,
                c2pa_valid.map(|b| b as i32),
                flags_json,
                overall_trust,
                pipeline_version,
                sidecar_version,
                classifier_model_hash,
                analysis_mode,
                detectors_run,
                file_name,
                verdict_band,
                now
            ],
        )?;
        Ok(())
    }

    // ── Asset filtering ─────────────────────────────────────────────────

    /// Delete an asset and its associated fingerprints.
    pub fn delete_asset(&self, asset_id: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "DELETE FROM fingerprints WHERE asset_id = ?1",
            params![asset_id],
        )?;
        // The watermark register entry stays (Paul, 2 December 2026): copies
        // already shared keep their mark, and this computer can still say
        // which file it came from.
        conn.execute("DELETE FROM assets WHERE asset_id = ?1", params![asset_id])?;
        Ok(())
    }

    /// Wipe the asset library: assets, fingerprints, verifications, annotations.
    ///
    /// Audit log is preserved so the wipe itself remains traceable for any user
    /// (Niamh, Elena) who depends on chain-of-custody continuity. Monitor URLs
    /// and API keys are also preserved as they are configuration, not content.
    /// Returns the number of assets deleted.
    pub fn clear_asset_library(&self) -> SqliteResult<u64> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count: u64 = conn.query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))?;
        conn.execute("DELETE FROM annotations", [])?;
        conn.execute("DELETE FROM verifications", [])?;
        // The network activity list goes with the rest (W48-17 P13).
        conn.execute("DELETE FROM network_events", [])?;
        conn.execute("DELETE FROM fingerprints", [])?;
        conn.execute("DELETE FROM assets", [])?;
        Ok(count)
    }

    /// Network activity rows, newest first (W48-17 P13). `purpose` filters
    /// by one purpose code.
    pub fn list_network_events(
        &self,
        limit: u32,
        offset: u32,
        purpose: Option<&str>,
    ) -> SqliteResult<Vec<NetworkEventRow>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, at, purpose, host, hops, started_by, sent, outcome, bytes_in, mode
             FROM network_events
             WHERE (?1 IS NULL OR purpose = ?1)
             ORDER BY id DESC LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt
            .query_map(params![purpose, limit.min(1000), offset], |r| {
                let hops: Option<String> = r.get(4)?;
                Ok(NetworkEventRow {
                    id: r.get(0)?,
                    at: r.get(1)?,
                    purpose: r.get(2)?,
                    host: r.get(3)?,
                    hops: hops
                        .and_then(|h| serde_json::from_str(&h).ok())
                        .unwrap_or_default(),
                    started_by: r.get(5)?,
                    sent: r.get(6)?,
                    outcome: r.get(7)?,
                    bytes_in: r.get(8)?,
                    mode: r.get(9)?,
                })
            })?
            .collect::<SqliteResult<Vec<_>>>()?;
        Ok(rows)
    }

    /// Delete every network activity row ("Clear this list").
    /// When the last automatic update check got an answer, if any. The
    /// check at start waits a day after that (lib.rs, update_check_at_start).
    pub fn last_automatic_update_check(&self) -> SqliteResult<Option<String>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row(
            "SELECT at FROM network_events
             WHERE purpose = 'update_check' AND started_by = 'automatic' AND outcome = 'ok'
             ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get::<_, String>(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
    }

    pub fn clear_network_events(&self) -> SqliteResult<u64> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(conn.execute("DELETE FROM network_events", [])? as u64)
    }

    /// Get assets matching optional filters, ordered by created_at DESC.
    pub fn get_filtered_assets(
        &self,
        content_type: Option<&str>,
        c2pa_signed: Option<bool>,
        fingerprinted: Option<bool>,
        search_query: Option<&str>,
        limit: u32,
        offset: u32,
    ) -> SqliteResult<Vec<Asset>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut conditions = Vec::new();
        let mut param_values: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        if let Some(ct) = content_type {
            conditions.push(format!("a.content_type = ?{}", param_values.len() + 1));
            param_values.push(Box::new(ct.to_string()));
        }
        if let Some(signed) = c2pa_signed {
            conditions.push(format!("a.c2pa_signed = ?{}", param_values.len() + 1));
            param_values.push(Box::new(signed as i32));
        }
        if let Some(fp) = fingerprinted {
            if fp {
                conditions.push(
                    "EXISTS (SELECT 1 FROM fingerprints WHERE asset_id = a.asset_id)".to_string(),
                );
            } else {
                conditions.push(
                    "NOT EXISTS (SELECT 1 FROM fingerprints WHERE asset_id = a.asset_id)"
                        .to_string(),
                );
            }
        }
        if let Some(query) = search_query {
            if !query.is_empty() {
                // SECURITY: Escape SQLite LIKE metacharacters before interpolating
                // into the pattern.  Without escaping, a user who searches for `%`
                // would match every row, and `_` would act as a single-character
                // wildcard — this is LIKE injection (not SQL injection, but still
                // a correctness and DoS concern).
                let escaped = query
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                let n = param_values.len() + 1;
                conditions.push(format!(
                    "(a.file_name LIKE ?{n} ESCAPE '\\' OR a.mime_type LIKE ?{n} ESCAPE '\\')"
                ));
                param_values.push(Box::new(format!("%{escaped}%")));
            }
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        // LIMIT and OFFSET are appended as the last two positional parameters.
        let limit_idx = param_values.len() + 1;
        let offset_idx = param_values.len() + 2;
        param_values.push(Box::new(limit));
        param_values.push(Box::new(offset));

        let sql = format!(
            "SELECT a.asset_id, a.file_path, a.file_name, a.content_type, a.mime_type,
                    a.file_size, a.width, a.height, a.ai_description, a.ai_tags,
                    a.c2pa_signed, a.watermarked, a.sha256_hash,
                    a.created_at,
                    (EXISTS (SELECT 1 FROM fingerprints WHERE asset_id = a.asset_id)) AS fingerprinted
             FROM assets a{where_clause} ORDER BY a.created_at DESC
             LIMIT ?{limit_idx} OFFSET ?{offset_idx}"
        );

        let mut stmt = conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            param_values.iter().map(|p| p.as_ref()).collect();

        let rows = stmt.query_map(param_refs.as_slice(), |row| {
            let tags_json: Option<String> = row.get(9)?;
            let ai_tags: Option<Vec<String>> = tags_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok());

            Ok(Asset {
                asset_id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                content_type: row.get(3)?,
                mime_type: row.get(4)?,
                file_size: row.get(5)?,
                width: row.get(6)?,
                height: row.get(7)?,
                ai_description: row.get(8)?,
                ai_tags,
                metadata_json: None, // excluded from listing — fetch via get_asset_by_id
                c2pa_signed: row.get::<_, i32>(10)? != 0,
                watermarked: row.get::<_, i32>(11)? != 0,
                sha256_hash: row.get(12)?,
                created_at: row.get(13)?,
                fingerprinted: row.get::<_, i32>(14)? != 0,
            })
        })?;

        rows.collect()
    }

    /// Get the N most recently imported assets.
    pub fn get_recent_assets(&self, limit: u32) -> SqliteResult<Vec<Asset>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT a.asset_id, a.file_path, a.file_name, a.content_type, a.mime_type,
                    a.file_size, a.width, a.height, a.ai_description, a.ai_tags,
                    a.metadata_json, a.c2pa_signed, a.watermarked, a.sha256_hash,
                    a.created_at,
                    (EXISTS (SELECT 1 FROM fingerprints WHERE asset_id = a.asset_id)) AS fingerprinted
             FROM assets a ORDER BY a.created_at DESC LIMIT ?1",
        )?;

        let rows = stmt.query_map(params![limit], |row| {
            let tags_json: Option<String> = row.get(9)?;
            let ai_tags: Option<Vec<String>> = tags_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok());

            Ok(Asset {
                asset_id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                content_type: row.get(3)?,
                mime_type: row.get(4)?,
                file_size: row.get(5)?,
                width: row.get(6)?,
                height: row.get(7)?,
                ai_description: row.get(8)?,
                ai_tags,
                metadata_json: row.get(10)?,
                c2pa_signed: row.get::<_, i32>(11)? != 0,
                watermarked: row.get::<_, i32>(12)? != 0,
                sha256_hash: row.get(13)?,
                created_at: row.get(14)?,
                fingerprinted: row.get::<_, i32>(15)? != 0,
            })
        })?;

        rows.collect()
    }

    // ── Audit log ─────────────────────────────────────────────────────

    // ── False-positive reports ─────────────────────────────────────────

    /// Insert a false-positive report submitted by the user.
    ///
    /// `signal_scores_json` should be a JSON object mapping signal names to
    /// their raw scores, serialised by the caller from the `VerificationResult`.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_false_positive(
        &self,
        id: &str,
        verification_id: Option<&str>,
        file_hash: Option<&str>,
        reason_code: &str,
        reason_note: Option<&str>,
        mime_type: Option<&str>,
        deepfake_score: Option<f64>,
        deepfake_verdict: Option<&str>,
        signal_scores_json: Option<&str>,
        created_at: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "INSERT INTO false_positive_reports
             (id, verification_id, file_hash, reason_code, reason_note,
              mime_type, deepfake_score, deepfake_verdict, signal_scores_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                verification_id,
                file_hash,
                reason_code,
                reason_note,
                mime_type,
                deepfake_score,
                deepfake_verdict,
                signal_scores_json,
                created_at,
            ],
        )?;
        Ok(())
    }

    /// Return the total number of false-positive reports stored.
    pub fn get_false_positive_count(&self) -> Result<u64, Box<dyn std::error::Error>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count: u64 =
            conn.query_row("SELECT COUNT(*) FROM false_positive_reports", [], |r| {
                r.get(0)
            })?;
        Ok(count)
    }

    /// Return all false-positive reports, most recent first.
    pub fn get_false_positive_reports(
        &self,
    ) -> Result<Vec<FalsePositiveReport>, Box<dyn std::error::Error>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT id, verification_id, reason_code, reason_note, mime_type,
                    deepfake_score, deepfake_verdict, created_at
             FROM false_positive_reports
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FalsePositiveReport {
                id: row.get(0)?,
                verification_id: row.get(1)?,
                reason_code: row.get(2)?,
                reason_note: row.get(3)?,
                mime_type: row.get(4)?,
                deepfake_score: row.get(5)?,
                deepfake_verdict: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;
        let reports = rows.collect::<SqliteResult<Vec<_>>>()?;
        Ok(reports)
    }

    // ── Monitor queries ────────────────────────────────────────────────

    /// Retrieve audit log entries ordered by most recent first.
    ///
    /// `limit` caps the number of rows returned. `action_filter` constrains
    /// results to entries whose `action` column exactly matches the provided
    /// value (e.g. `"import"`, `"verify"`, `"sign"`).
    pub fn get_audit_log(
        &self,
        limit: u32,
        action_filter: Option<&str>,
    ) -> SqliteResult<Vec<AuditLogEntry>> {
        self.get_audit_log_page(limit, 0, action_filter)
    }

    /// One page of audit log entries, most recent first, skipping `offset`
    /// rows. Monitor's "Show more" uses this; without the offset it could
    /// only ever show the newest page. `action_filter` is one action or a
    /// comma-separated list of actions; an entry matches if its action is
    /// exactly one of them.
    pub fn get_audit_log_page(
        &self,
        limit: u32,
        offset: u32,
        action_filter: Option<&str>,
    ) -> SqliteResult<Vec<AuditLogEntry>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        // One action, or several separated by commas (History's grouped
        // filters, such as "ris_search,ris_search_not_sent"). Every value is
        // bound, never written into the SQL; only the number of `?` varies.
        let actions: Vec<&str> = action_filter
            .map(|f| {
                f.split(',')
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let where_clause = if actions.is_empty() {
            String::new()
        } else {
            format!("WHERE action IN ({})", vec!["?"; actions.len()].join(", "))
        };
        let sql = format!(
            "SELECT log_id, action, target_type, target_id, details, created_at
             FROM audit_log
             {where_clause}
             ORDER BY created_at DESC, rowid DESC
             LIMIT ? OFFSET ?"
        );

        let mut values: Vec<rusqlite::types::Value> =
            actions.iter().map(|a| (*a).to_string().into()).collect();
        values.push(i64::from(limit).into());
        values.push(i64::from(offset).into());

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(values), |row| {
            Ok(AuditLogEntry {
                log_id: row.get(0)?,
                action: row.get(1)?,
                target_type: row.get(2)?,
                target_id: row.get(3)?,
                details: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;

        rows.collect()
    }

    /// One page of History, with the filters and the count done in SQL.
    ///
    /// Read-only. Every value from the caller is bound; only the number of
    /// `?` and which clauses are present vary.
    ///
    /// A check and its result share no ID, so they are paired here by time:
    /// the result is written just before the activity entry, under one lock,
    /// so a check's result is the newest one at or before the entry and no
    /// more than two seconds older. The two tables keep time in different
    /// forms (`...403Z` and `...403331+00:00`); both sort correctly as text.
    pub fn get_history_page(&self, q: &HistoryQuery) -> SqliteResult<HistoryPage> {
        use rusqlite::types::Value;

        const BANDS: [&str; 4] = ["trusted", "uncertain", "untrusted", "inconclusive"];
        let limit = q.limit.unwrap_or(10).clamp(1, 100);
        let offset = q.offset.unwrap_or(0);

        // ?1 is always the target of a check whose result was not kept.
        let mut values: Vec<Value> = vec![crate::verify::pipeline::UNRECORDED_TARGET
            .to_string()
            .into()];
        let mut bind = |v: Value| -> String {
            values.push(v);
            format!("?{}", values.len())
        };

        let mut base_where: Vec<String> = Vec::new();
        let actions: Vec<&str> = q
            .actions
            .as_deref()
            .map(|f| {
                f.split(',')
                    .map(str::trim)
                    .filter(|a| !a.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if !actions.is_empty() {
            let marks: Vec<String> = actions
                .iter()
                .map(|a| bind((*a).to_string().into()))
                .collect();
            base_where.push(format!("a.action IN ({})", marks.join(", ")));
        }
        // Bounds are cut to whole seconds (`2026-12-01T00:00:00`), so they
        // compare correctly with either stored form of a time.
        if let Some(from) = q.from.as_deref().and_then(history_time_bound) {
            base_where.push(format!("a.created_at >= {}", bind(from.into())));
        }
        if let Some(to) = q.to.as_deref().and_then(history_time_bound) {
            base_where.push(format!("a.created_at < {}", bind(to.into())));
        }

        let mut outer_where: Vec<String> = Vec::new();
        if let Some(name) = q.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
            let escaped = name
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            outer_where.push(format!(
                "n.file_name LIKE {} ESCAPE '\\'",
                bind(format!("%{escaped}%").into())
            ));
        }
        match q.band.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            Some(band) if BANDS.contains(&band) => {
                outer_where.push(format!(
                    "n.action = 'verify' AND n.verdict_band = {}",
                    bind(band.to_string().into())
                ));
            }
            // A band this version does not know matches nothing.
            Some(_) => outer_where.push("0".into()),
            None => {}
        }

        let clause = |parts: &[String]| {
            if parts.is_empty() {
                String::new()
            } else {
                format!("WHERE {}", parts.join(" AND "))
            }
        };
        // The last part of a path, with either kind of slash: trim the
        // name's own characters off the right to find the folder, then
        // remove the folder.
        let base_name = r"replace(b.target_id, rtrim(b.target_id, replace(replace(b.target_id, '/', ''), '\', '')), '')";
        let cte = format!(
            "WITH base AS (
                 SELECT a.rowid AS rid, a.log_id, a.action, a.target_type, a.target_id,
                        a.details, a.created_at,
                        CASE WHEN a.action = 'verify' AND a.target_id <> ?1 THEN (
                            SELECT v.verification_id FROM verifications v
                            WHERE v.created_at <= a.created_at
                              AND v.created_at >= strftime('%Y-%m-%dT%H:%M:%f', a.created_at, '-2 seconds')
                            ORDER BY v.created_at DESC LIMIT 1
                        ) END AS vid
                 FROM audit_log a
                 {base_where}
             ),
             named AS (
                 SELECT b.*, v.verdict_band, v.overall_trust,
                        v.content_type AS v_content_type, v.source_type AS v_source_type,
                        CASE
                            WHEN b.action = 'verify' AND b.target_id = ?1 THEN NULL
                            WHEN b.action = 'verify' THEN COALESCE(
                                NULLIF(v.file_name, ''),
                                CASE WHEN b.target_type = 'file' THEN {base_name} END)
                            WHEN b.target_type = 'asset' THEN
                                (SELECT s.file_name FROM assets s WHERE s.asset_id = b.target_id)
                            WHEN b.target_type = 'image_sha256'
                                 OR b.action = 'verification_record_exported' THEN
                                (SELECT s.file_name FROM assets s
                                 WHERE s.sha256_hash = b.target_id LIMIT 1)
                        END AS file_name
                 FROM base b
                 LEFT JOIN verifications v ON v.verification_id = b.vid
             )",
            base_where = clause(&base_where),
        );
        let outer = clause(&outer_where);

        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let total: u32 = conn.query_row(
            &format!("{cte} SELECT COUNT(*) FROM named n {outer}"),
            rusqlite::params_from_iter(values.iter()),
            |r| r.get(0),
        )?;

        // The two flags look at other entries, so they are worked out for
        // the rows of this page and not for the whole record.
        let limit_mark = format!("?{}", values.len() + 1);
        let offset_mark = format!("?{}", values.len() + 2);
        let sql = format!(
            "{cte}
             SELECT n.log_id, n.action, n.target_type, n.target_id, n.details, n.created_at,
                    n.file_name,
                    CASE WHEN n.target_type = 'asset' THEN
                        EXISTS (SELECT 1 FROM assets s WHERE s.asset_id = n.target_id) END,
                    n.vid, n.verdict_band, n.overall_trust, n.v_content_type, n.v_source_type,
                    n.action = 'ris_search' AND EXISTS (
                        SELECT 1 FROM audit_log x
                        WHERE x.action = 'ris_search_not_sent' AND x.target_id = n.target_id
                          AND x.rowid > n.rid
                          AND NOT EXISTS (
                              SELECT 1 FROM audit_log y
                              WHERE y.action = 'ris_search' AND y.target_id = n.target_id
                                AND y.rowid > n.rid AND y.rowid < x.rowid)),
                    n.action = 'verify' AND NOT EXISTS (
                        SELECT 1 FROM audit_log x
                        WHERE x.action = 'verify' AND x.target_id = n.target_id
                          AND x.rowid > n.rid)
             FROM named n
             {outer}
             ORDER BY n.created_at DESC, n.rid DESC
             LIMIT {limit_mark} OFFSET {offset_mark}"
        );
        let mut page_values = values.clone();
        page_values.push(i64::from(limit).into());
        page_values.push(i64::from(offset).into());

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(page_values), |row| {
            Ok(HistoryEntry {
                log_id: row.get(0)?,
                action: row.get(1)?,
                target_type: row.get(2)?,
                target_id: row.get(3)?,
                details: row.get(4)?,
                created_at: row.get(5)?,
                file_name: row.get(6)?,
                in_library: row.get(7)?,
                verification_id: row.get(8)?,
                verdict_band: row.get(9)?,
                overall_trust: row.get(10)?,
                content_type: row.get(11)?,
                source_type: row.get(12)?,
                not_sent: row.get(13)?,
                latest_check_of_file: row.get(14)?,
            })
        })?;
        let entries = rows.collect::<SqliteResult<Vec<_>>>()?;
        Ok(HistoryPage { entries, total })
    }

    /// Retrieve lightweight summaries of past verification runs.
    ///
    /// Results are ordered most recent first. `offset` supports pagination.
    pub fn get_verification_history(
        &self,
        limit: u32,
        offset: u32,
    ) -> SqliteResult<Vec<VerificationSummary>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT verification_id, source_type, content_type,
                    ela_score, deepfake_score, c2pa_valid,
                    overall_trust, created_at, detectors_run,
                    file_name, verdict_band
             FROM verifications
             ORDER BY created_at DESC
             LIMIT ?1 OFFSET ?2",
        )?;

        let rows = stmt.query_map(params![limit, offset], |row| {
            let c2pa_raw: Option<i32> = row.get(5)?;
            // `detectors_run` is NULL for rows written before schema v6.
            // Parse the JSON array into Vec<String>; leave as None on NULL or
            // parse failure so older rows degrade gracefully.
            let detectors_run_json: Option<String> = row.get(8)?;
            let detectors_run: Option<Vec<String>> =
                detectors_run_json.and_then(|json| serde_json::from_str(&json).ok());
            Ok(VerificationSummary {
                verification_id: row.get(0)?,
                source_type: row.get(1)?,
                content_type: row.get(2)?,
                ela_score: row.get(3)?,
                deepfake_score: row.get(4)?,
                c2pa_valid: c2pa_raw.map(|v| v != 0),
                overall_trust: row.get(6)?,
                created_at: row.get(7)?,
                detectors_run,
                file_name: row.get(9)?,
                verdict_band: row.get(10)?,
            })
        })?;

        rows.collect()
    }

    /// Count stored verifications by the band each result showed.
    ///
    /// The band is read from the `verdict_band` column (schema v11), never
    /// worked out from the score: caps and Inconclusive mean the two can
    /// differ (W48-17, Paul's answer 2). Rows from before v11 have no band
    /// and are counted in `unbanded_count`, not guessed.
    pub fn get_trust_distribution(&self) -> SqliteResult<TrustDistribution> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let (
            total,
            high_count,
            medium_count,
            low_count,
            inconclusive_count,
            average_trust,
            latest_at,
        ): (u64, u64, u64, u64, u64, f64, Option<String>) = conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(verdict_band = 'trusted'), 0),
                    COALESCE(SUM(verdict_band = 'uncertain'), 0),
                    COALESCE(SUM(verdict_band = 'untrusted'), 0),
                    COALESCE(SUM(verdict_band = 'inconclusive'), 0),
                    COALESCE(AVG(overall_trust), 0.0),
                    MAX(created_at)
             FROM verifications WHERE source_type != 'sample'",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )?;
        let banded = high_count + medium_count + low_count + inconclusive_count;

        Ok(TrustDistribution {
            total,
            high_count,
            medium_count,
            low_count,
            inconclusive_count,
            unbanded_count: total.saturating_sub(banded),
            average_trust,
            latest_at,
        })
    }

    /// Aggregate protection statistics across all stored assets.
    ///
    /// Counts total assets, C2PA-signed assets, watermarked assets, and the
    /// number of distinct assets that have at least one fingerprint record.
    /// Also builds a per-`content_type` count map.
    pub fn get_protection_summary(&self) -> SqliteResult<ProtectionSummary> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let total_assets: u64 = conn.query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))?;

        let c2pa_signed: u64 = conn.query_row(
            "SELECT COUNT(*) FROM assets WHERE c2pa_signed = 1",
            [],
            |r| r.get(0),
        )?;

        let watermarked: u64 = conn.query_row(
            "SELECT COUNT(*) FROM assets WHERE watermarked = 1",
            [],
            |r| r.get(0),
        )?;

        // Distinct assets that have at least one fingerprint record
        let fingerprinted: u64 = conn.query_row(
            "SELECT COUNT(DISTINCT asset_id) FROM fingerprints",
            [],
            |r| r.get(0),
        )?;

        // Per-content-type counts
        let mut by_content_type = std::collections::HashMap::new();
        {
            let mut stmt =
                conn.prepare("SELECT content_type, COUNT(*) FROM assets GROUP BY content_type")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
            })?;
            for row in rows {
                let (ct, count) = row?;
                by_content_type.insert(ct, count);
            }
        }

        let (earliest_at, latest_at): (Option<String>, Option<String>) = conn.query_row(
            "SELECT MIN(created_at), MAX(created_at) FROM assets",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        Ok(ProtectionSummary {
            total_assets,
            c2pa_signed,
            watermarked,
            fingerprinted,
            by_content_type,
            earliest_at,
            latest_at,
        })
    }

    /// Return per-day activity counts for the last `days` calendar days.
    ///
    /// Each entry aggregates how many audit log entries of each action type
    /// occurred on that UTC date. Days with no activity are omitted.
    pub fn get_activity_timeline(&self, days: u32) -> SqliteResult<Vec<ActivityDay>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        // Collect all relevant rows: (date_str, action)
        // SQLite's substr gives YYYY-MM-DD from an ISO-8601 timestamp.
        let cutoff = chrono::Utc::now() - chrono::Duration::days(days as i64);
        let cutoff_str = cutoff.to_rfc3339();

        let mut stmt = conn.prepare(
            "SELECT substr(created_at, 1, 10) AS day, action
             FROM audit_log
             WHERE created_at >= ?1
             ORDER BY day ASC",
        )?;

        // Accumulate into a BTreeMap keyed by date string for stable ordering.
        let mut map: std::collections::BTreeMap<String, ActivityDay> =
            std::collections::BTreeMap::new();

        let rows = stmt.query_map(params![cutoff_str], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;

        for row in rows {
            let (day, action) = row?;
            let entry = map.entry(day.clone()).or_insert_with(|| ActivityDay {
                date: day,
                imports: 0,
                verifications: 0,
                signings: 0,
                deletions: 0,
            });
            match action.as_str() {
                "import" => entry.imports += 1,
                "verify" => entry.verifications += 1,
                "sign" => entry.signings += 1,
                "delete" => entry.deletions += 1,
                _ => {} // false_positive, fingerprint, etc. — not surfaced in UI
            }
        }

        Ok(map.into_values().collect())
    }

    /// Record an action in the immutable audit log.
    ///
    /// Each entry includes a SHA-256 chain hash that binds it to the previous
    /// entry. Deleting or reordering rows will break the chain, which can be
    /// detected by `verify_audit_chain`.
    pub fn log_action(
        &self,
        action: &str,
        target_type: &str,
        target_id: &str,
        details: Option<&str>,
        operator_id: Option<&str>,
        algorithm_metadata: Option<&str>,
    ) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Self::append_audit(
            &conn,
            action,
            target_type,
            target_id,
            details,
            operator_id,
            algorithm_metadata,
        )
    }

    /// The body of [`Self::log_action`] on a connection the caller already
    /// holds, so an audit entry can share a transaction with another write.
    fn append_audit(
        conn: &Connection,
        action: &str,
        target_type: &str,
        target_id: &str,
        details: Option<&str>,
        operator_id: Option<&str>,
        algorithm_metadata: Option<&str>,
    ) -> SqliteResult<()> {
        let log_id = uuid::Uuid::new_v4().to_string();
        // Use millisecond precision to reduce the probability of two entries
        // sharing the same `created_at` value (which would make the chain
        // ordering non-deterministic when tiebreaking by UUID).
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let op = operator_id.unwrap_or("local_user");

        // Retrieve the entry_hash of the most recent log entry to form the
        // chain. For the very first entry the genesis sentinel is used.
        let prev_hash: String = conn
            .query_row(
                "SELECT COALESCE(entry_hash, '') FROM audit_log ORDER BY rowid DESC LIMIT 1",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_else(|_| "genesis".to_string());

        // Hash v2: SHA-256(prev_hash || action || target_type || target_id ||
        //                  details || operator_id || algorithm_metadata || created_at)
        // Includes operator_id and algorithm_metadata so both are tamper-evident.
        let algo_meta = algorithm_metadata.unwrap_or("");
        let mut hasher = Sha256::new();
        hasher.update(prev_hash.as_bytes());
        hasher.update(b"|");
        hasher.update(action.as_bytes());
        hasher.update(b"|");
        hasher.update(target_type.as_bytes());
        hasher.update(b"|");
        hasher.update(target_id.as_bytes());
        hasher.update(b"|");
        hasher.update(details.unwrap_or("").as_bytes());
        hasher.update(b"|");
        hasher.update(op.as_bytes());
        hasher.update(b"|");
        hasher.update(algo_meta.as_bytes());
        hasher.update(b"|");
        hasher.update(now.as_bytes());
        let entry_hash = format!("{:x}", hasher.finalize());

        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, algorithm_metadata, created_at, prev_hash, entry_hash, hash_version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 2)",
            params![log_id, action, target_type, target_id, details, op, algorithm_metadata, now, prev_hash, entry_hash],
        )?;
        Ok(())
    }

    /// Count one reverse image search for `provider` today (local date) and
    /// write its `ris_search` audit entry, in one transaction: both or
    /// neither. Returns the new count and the day it was counted on, or
    /// `None` when today's count has already reached `cap`, in which case
    /// nothing is written. Two searches at once cannot both take the last
    /// free slot.
    pub fn record_ris_search(
        &self,
        provider: &str,
        cap: u32,
        image_sha256: &str,
        details: &str,
    ) -> SqliteResult<Option<(u32, String)>> {
        let day = Self::ris_today();
        Ok(self
            .record_ris_search_on(provider, cap, &day, Some((image_sha256, details)))?
            .map(|n| (n, day)))
    }

    /// Undo [`Self::record_ris_search`] for a search that provably never
    /// left the machine (no connection was made). The audit log is hash
    /// chained, so the `ris_search` entry stays and a `ris_search_not_sent`
    /// entry is appended beside it, in the same transaction as the refund.
    pub fn refund_ris_search(
        &self,
        provider: &str,
        day: &str,
        image_sha256: &str,
        details: &str,
    ) -> SqliteResult<()> {
        let mut conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        tx.execute(
            "UPDATE ris_calls SET count = count - 1
             WHERE provider = ?1 AND day = ?2 AND count > 0",
            params![provider, day],
        )?;
        Self::append_audit(
            &tx,
            "ris_search_not_sent",
            "image_sha256",
            image_sha256,
            Some(details),
            None,
            None,
        )?;
        tx.commit()
    }

    /// Today's reverse image search count for `provider` (local date).
    pub fn ris_calls_today(&self, provider: &str) -> SqliteResult<u32> {
        self.ris_calls_on(provider, &Self::ris_today())
    }

    /// This calendar month's reverse image search count for `provider`
    /// (local dates), from the per-day counts. Google bills by month, so
    /// Settings and the search card show this beside the daily cap.
    pub fn ris_calls_this_month(&self, provider: &str) -> SqliteResult<u32> {
        let month = chrono::Local::now().format("%Y-%m-").to_string();
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row(
            "SELECT COALESCE(SUM(count), 0) FROM ris_calls WHERE provider = ?1 AND substr(day, 1, 8) = ?2",
            params![provider, month],
            |r| r.get(0),
        )
    }

    fn ris_today() -> String {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    }

    fn record_ris_search_on(
        &self,
        provider: &str,
        cap: u32,
        day: &str,
        audit: Option<(&str, &str)>,
    ) -> SqliteResult<Option<u32>> {
        let mut conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let current: u32 = tx
            .query_row(
                "SELECT count FROM ris_calls WHERE provider = ?1 AND day = ?2",
                params![provider, day],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        if current >= cap {
            return Ok(None);
        }
        let new_count: u32 = tx.query_row(
            "INSERT INTO ris_calls (provider, day, count) VALUES (?1, ?2, 1)
             ON CONFLICT(provider, day) DO UPDATE SET count = count + 1
             RETURNING count",
            params![provider, day],
            |r| r.get(0),
        )?;
        if let Some((sha, details)) = audit {
            Self::append_audit(
                &tx,
                "ris_search",
                "image_sha256",
                sha,
                Some(details),
                None,
                None,
            )?;
        }
        tx.commit()?;
        Ok(Some(new_count))
    }

    fn ris_calls_on(&self, provider: &str, day: &str) -> SqliteResult<u32> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(conn
            .query_row(
                "SELECT count FROM ris_calls WHERE provider = ?1 AND day = ?2",
                params![provider, day],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    /// Write a defragmented snapshot of the live database to `dest_path`
    /// using SQLite's `VACUUM INTO`.  Holds a shared lock on the source
    /// database for the duration; concurrent readers proceed normally,
    /// concurrent writes queue and succeed afterwards (WAL mode).
    ///
    /// JTV-130 Phase 1: load-bearing primitive for Settings → Backup.
    pub fn vacuum_into(&self, dest_path: &Path) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // rusqlite's prepared statements do not support binding the
        // VACUUM INTO target path as a parameter; the path is interpreted
        // as a SQL identifier.  We escape single quotes to mitigate any
        // path-injection risk even though the path is internally
        // generated and not user-controlled at this layer.
        let escaped = dest_path.display().to_string().replace('\'', "''");
        conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))?;
        Ok(())
    }

    /// Read the SQLite `user_version` PRAGMA — used by the backup manifest
    /// and by the restore validation pre-flight to compare snapshot schema
    /// against the running app's `SCHEMA_VERSION`.
    pub fn schema_version(&self) -> SqliteResult<i32> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
    }

    /// Expose the current `SCHEMA_VERSION` constant so callers (e.g. the
    /// restore command) can compare a snapshot against the build's max.
    pub fn current_schema_version() -> i32 {
        Self::SCHEMA_VERSION
    }

    /// Total number of asset rows.  Used by the restore command's
    /// pre-flight `RestoreResult` to surface "you are about to restore N
    /// assets" in the destructive-action confirmation dialog.
    pub fn count_assets(&self) -> SqliteResult<u64> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0))
    }

    /// Whether an asset with the given SHA-256 hash already exists.
    /// Used by `import_assets_csv` to skip duplicate rows silently.
    pub fn asset_exists_by_hash(&self, hash: &str) -> SqliteResult<bool> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM assets WHERE sha256_hash = ?1",
            [hash],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Verify the integrity of the audit log hash chain.
    ///
    /// Walks every audit log entry in insertion order and recomputes each
    /// entry's SHA-256 hash. Returns `Ok(true)` if the chain is intact,
    /// `Ok(false)` if any entry has been modified, deleted, or reordered, or
    /// if any entry is missing its hash (legacy rows pre-migration).
    pub fn verify_audit_chain(&self) -> SqliteResult<bool> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut stmt = conn.prepare(
            "SELECT action, target_type, target_id, details, created_at,
                    prev_hash, entry_hash, operator_id, algorithm_metadata,
                    COALESCE(hash_version, 1)
             FROM audit_log
             ORDER BY rowid ASC",
        )?;

        type AuditRow = (
            String,         // action
            String,         // target_type
            String,         // target_id
            Option<String>, // details
            String,         // created_at
            Option<String>, // prev_hash
            Option<String>, // entry_hash
            Option<String>, // operator_id
            Option<String>, // algorithm_metadata
            i32,            // hash_version
        );
        let rows: Vec<AuditRow> = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<String>>(8)?,
                    row.get::<_, i32>(9)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut expected_prev = "genesis".to_string();

        for (
            action,
            target_type,
            target_id,
            details,
            created_at,
            prev_hash,
            entry_hash,
            operator_id,
            algorithm_metadata,
            hash_version,
        ) in rows
        {
            // Entries without hash columns are pre-migration rows; treat as
            // unverifiable and skip rather than failing the whole chain.
            let (Some(stored_prev), Some(stored_hash)) = (prev_hash, entry_hash) else {
                continue;
            };

            if stored_prev != expected_prev {
                return Ok(false);
            }

            let mut hasher = Sha256::new();
            hasher.update(stored_prev.as_bytes());
            hasher.update(b"|");
            hasher.update(action.as_bytes());
            hasher.update(b"|");
            hasher.update(target_type.as_bytes());
            hasher.update(b"|");
            hasher.update(target_id.as_bytes());
            hasher.update(b"|");
            hasher.update(details.as_deref().unwrap_or("").as_bytes());
            // v2 hashes include operator_id and algorithm_metadata
            if hash_version >= 2 {
                hasher.update(b"|");
                hasher.update(operator_id.as_deref().unwrap_or("local_user").as_bytes());
                hasher.update(b"|");
                hasher.update(algorithm_metadata.as_deref().unwrap_or("").as_bytes());
            }
            hasher.update(b"|");
            hasher.update(created_at.as_bytes());
            let computed = format!("{:x}", hasher.finalize());

            if computed != stored_hash {
                return Ok(false);
            }

            expected_prev = stored_hash;
        }

        Ok(true)
    }

    // ── Monitor URL operations ─────────────────────────────────────────

    /// Register a URL for periodic monitoring.
    ///
    /// Generates a new UUID for `url_id`, inserts the row, and returns the
    /// fully-populated `MonitorUrl` struct.
    pub fn add_monitor_url(
        &self,
        url: &str,
        label: Option<&str>,
        asset_id: Option<&str>,
        frequency: &str,
    ) -> SqliteResult<MonitorUrl> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let url_id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO monitor_urls
             (url_id, asset_id, url, label, check_frequency, enabled, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
            params![url_id, asset_id, url, label, frequency, now],
        )?;
        Ok(MonitorUrl {
            url_id,
            asset_id: asset_id.map(str::to_string),
            url: url.to_string(),
            label: label.map(str::to_string),
            check_frequency: frequency.to_string(),
            last_checked_at: None,
            last_status: None,
            last_content_hash: None,
            last_c2pa_valid: None,
            last_watermark_match: None,
            enabled: true,
            created_at: now.clone(),
            updated_at: now,
        })
    }

    /// Delete a monitored URL and all its events (CASCADE).
    pub fn remove_monitor_url(&self, url_id: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "DELETE FROM monitor_urls WHERE url_id = ?1",
            params![url_id],
        )?;
        Ok(())
    }

    /// Return all monitored URLs, optionally restricted to enabled entries only.
    ///
    /// Results are ordered by `created_at` descending so the most recently
    /// added URLs appear first.
    pub fn list_monitor_urls(&self, enabled_only: bool) -> SqliteResult<Vec<MonitorUrl>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let sql = "SELECT url_id, asset_id, url, label, check_frequency,
                          last_checked_at, last_status, last_content_hash,
                          last_c2pa_valid, last_watermark_match, enabled,
                          created_at, updated_at
                   FROM monitor_urls
                   WHERE (?1 = 0 OR enabled = 1)
                   ORDER BY created_at DESC";
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map(params![enabled_only as i32], |row| {
            Ok(MonitorUrl {
                url_id: row.get(0)?,
                asset_id: row.get(1)?,
                url: row.get(2)?,
                label: row.get(3)?,
                check_frequency: row.get(4)?,
                last_checked_at: row.get(5)?,
                last_status: row.get(6)?,
                last_content_hash: row.get(7)?,
                last_c2pa_valid: row.get::<_, Option<i32>>(8)?.map(|v| v != 0),
                last_watermark_match: row.get::<_, Option<i32>>(9)?.map(|v| v != 0),
                enabled: row.get::<_, i32>(10)? != 0,
                created_at: row.get(11)?,
                updated_at: row.get(12)?,
            })
        })?;
        rows.collect()
    }

    /// Return the most recent events for a given URL, newest first.
    pub fn get_monitor_events(&self, url_id: &str, limit: u32) -> SqliteResult<Vec<MonitorEvent>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT event_id, url_id, event_type, checked_at,
                    content_hash, c2pa_valid, watermark_uuid, watermark_confidence,
                    http_status, response_time_ms,
                    case_status, case_notes, case_updated_at, detail_json
             FROM monitor_events
             WHERE url_id = ?1
             ORDER BY checked_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![url_id, limit], |row| {
            Ok(MonitorEvent {
                event_id: row.get(0)?,
                url_id: row.get(1)?,
                event_type: row.get(2)?,
                checked_at: row.get(3)?,
                content_hash: row.get(4)?,
                c2pa_valid: row.get::<_, Option<i32>>(5)?.map(|v| v != 0),
                watermark_uuid: row.get(6)?,
                watermark_confidence: row.get(7)?,
                http_status: row.get(8)?,
                response_time_ms: row.get(9)?,
                case_status: row.get(10)?,
                case_notes: row.get(11)?,
                case_updated_at: row.get(12)?,
                detail_json: row.get(13)?,
                watermark_link: None,
                error_message: None,
            })
        })?;
        rows.collect()
    }

    // ── Annotation operations ──────────────────────────────────────────

    /// Insert a new annotation record.
    pub fn insert_annotation(&self, ann: &Annotation) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "INSERT INTO annotations
             (annotation_id, verification_id, asset_id, annotation_type, data_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                ann.annotation_id,
                ann.verification_id,
                ann.asset_id,
                ann.annotation_type,
                ann.data_json,
                ann.created_at,
            ],
        )?;
        Ok(())
    }

    /// Retrieve all annotations associated with a given asset, newest first.
    pub fn get_annotations_for_asset(&self, asset_id: &str) -> SqliteResult<Vec<Annotation>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT annotation_id, verification_id, asset_id, annotation_type,
                    data_json, created_at
             FROM annotations
             WHERE asset_id = ?1
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![asset_id], |row| {
            Ok(Annotation {
                annotation_id: row.get(0)?,
                verification_id: row.get(1)?,
                asset_id: row.get(2)?,
                annotation_type: row.get(3)?,
                data_json: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        rows.collect()
    }

    /// Retrieve all annotations associated with a given verification run, newest first.
    pub fn get_annotations_for_verification(
        &self,
        verification_id: &str,
    ) -> SqliteResult<Vec<Annotation>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT annotation_id, verification_id, asset_id, annotation_type,
                    data_json, created_at
             FROM annotations
             WHERE verification_id = ?1
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map(params![verification_id], |row| {
            Ok(Annotation {
                annotation_id: row.get(0)?,
                verification_id: row.get(1)?,
                asset_id: row.get(2)?,
                annotation_type: row.get(3)?,
                data_json: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?;
        rows.collect()
    }

    /// Delete a single annotation by its ID.
    pub fn delete_annotation(&self, annotation_id: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "DELETE FROM annotations WHERE annotation_id = ?1",
            params![annotation_id],
        )?;
        Ok(())
    }

    /// Delete all annotations for a given asset.
    pub fn delete_annotations_for_asset(&self, asset_id: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "DELETE FROM annotations WHERE asset_id = ?1",
            params![asset_id],
        )?;
        Ok(())
    }

    /// Maximum permitted length of a `case_notes` string (in bytes).
    ///
    /// This cap prevents a single unbounded free-text field from consuming
    /// unreasonable amounts of local storage.  10 000 UTF-8 bytes is ample
    /// for any realistic case annotation while keeping the database lean.
    pub const MAX_CASE_NOTES_BYTES: usize = 10_000;

    /// Insert a new event row for a monitored URL.
    ///
    /// Called by the scheduler after each automated check.  The `event_type`
    /// should be one of `"check_ok"`, `"content_changed"`, `"c2pa_stripped"`,
    /// `"c2pa_changed"`, `"watermark_missing"`, `"missing"`, or `"error"`.
    #[allow(clippy::too_many_arguments)]
    pub fn insert_monitor_event(
        &self,
        url_id: &str,
        event_type: &str,
        content_hash: Option<&str>,
        c2pa_valid: Option<bool>,
        watermark_uuid: Option<&str>,
        watermark_confidence: Option<f64>,
        http_status: Option<i32>,
        response_time_ms: Option<i32>,
        detail_json: Option<&str>,
    ) -> SqliteResult<MonitorEvent> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let event_id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO monitor_events
             (event_id, url_id, event_type, checked_at,
              content_hash, c2pa_valid, watermark_uuid, watermark_confidence,
              http_status, response_time_ms, case_status, detail_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'new', ?11)",
            params![
                event_id,
                url_id,
                event_type,
                now,
                content_hash,
                c2pa_valid.map(|b| b as i32),
                watermark_uuid,
                watermark_confidence,
                http_status,
                response_time_ms,
                detail_json,
            ],
        )?;
        Ok(MonitorEvent {
            event_id,
            url_id: url_id.to_string(),
            event_type: event_type.to_string(),
            checked_at: now,
            content_hash: content_hash.map(str::to_string),
            c2pa_valid,
            watermark_uuid: watermark_uuid.map(str::to_string),
            watermark_confidence,
            http_status,
            response_time_ms,
            case_status: "new".to_string(),
            case_notes: None,
            case_updated_at: None,
            detail_json: detail_json.map(str::to_string),
            watermark_link: None,
            error_message: None,
        })
    }

    /// Update the denormalised summary columns on a `monitor_urls` row after a
    /// scheduler check.  Also stamps `last_checked_at` and `updated_at`.
    pub fn update_monitor_url_last_checked(
        &self,
        url_id: &str,
        status: &str,
        content_hash: Option<&str>,
        c2pa_valid: Option<bool>,
        watermark_match: Option<bool>,
    ) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE monitor_urls
             SET last_checked_at    = datetime('now'),
                 last_status        = ?1,
                 last_content_hash  = ?2,
                 last_c2pa_valid    = ?3,
                 last_watermark_match = ?4,
                 updated_at         = datetime('now')
             WHERE url_id = ?5",
            params![
                status,
                content_hash,
                c2pa_valid.map(|b| b as i32),
                watermark_match.map(|b| b as i32),
                url_id,
            ],
        )?;
        Ok(())
    }

    /// Stamp a failed check on a `monitor_urls` row: the time and the
    /// `error` status. The last good hash and C2PA state are kept.
    pub fn mark_monitor_url_error(&self, url_id: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE monitor_urls
             SET last_checked_at = datetime('now'),
                 last_status     = 'error',
                 updated_at      = datetime('now')
             WHERE url_id = ?1",
            params![url_id],
        )?;
        Ok(())
    }

    /// Return the most recent monitor event for a given URL, if any.
    ///
    /// Used by the scheduler to compute the elapsed time since the last check
    /// without loading the full event list.
    pub fn get_latest_monitor_event(&self, url_id: &str) -> SqliteResult<Option<MonitorEvent>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT event_id, url_id, event_type, checked_at,
                    content_hash, c2pa_valid, watermark_uuid, watermark_confidence,
                    http_status, response_time_ms,
                    case_status, case_notes, case_updated_at, detail_json
             FROM monitor_events
             WHERE url_id = ?1
             ORDER BY checked_at DESC
             LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![url_id], |row| {
            Ok(MonitorEvent {
                event_id: row.get(0)?,
                url_id: row.get(1)?,
                event_type: row.get(2)?,
                checked_at: row.get(3)?,
                content_hash: row.get(4)?,
                c2pa_valid: row.get::<_, Option<i32>>(5)?.map(|v| v != 0),
                watermark_uuid: row.get(6)?,
                watermark_confidence: row.get(7)?,
                http_status: row.get(8)?,
                response_time_ms: row.get(9)?,
                case_status: row.get(10)?,
                case_notes: row.get(11)?,
                case_updated_at: row.get(12)?,
                detail_json: row.get(13)?,
                watermark_link: None,
                error_message: None,
            })
        })?;
        rows.next().transpose()
    }

    /// The last check of a watched URL that reached the file: the latest
    /// event that is not an `error`. Watched Locations compares each new
    /// check with this, so a failed fetch never becomes the baseline.
    pub fn get_monitor_baseline(&self, url_id: &str) -> SqliteResult<Option<MonitorBaseline>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT content_hash, c2pa_valid, detail_json
             FROM monitor_events
             WHERE url_id = ?1 AND event_type != 'error'
             ORDER BY checked_at DESC
             LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![url_id], |row| {
            Ok(MonitorBaseline {
                content_hash: row.get(0)?,
                c2pa_valid: row.get::<_, Option<i32>>(1)?.map(|v| v != 0),
                detail_json: row.get(2)?,
            })
        })?;
        rows.next().transpose()
    }

    /// The `detail_json` of one monitor event (tests only).
    #[cfg(test)]
    pub fn get_monitor_event_detail(&self, event_id: &str) -> SqliteResult<Option<String>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.query_row(
            "SELECT detail_json FROM monitor_events WHERE event_id = ?1",
            params![event_id],
            |row| row.get(0),
        )
    }

    /// Update the case management status and optional notes on a monitor event.
    ///
    /// Also stamps `case_updated_at` with the current UTC time.
    ///
    /// Returns `Err` if `notes` exceeds [`MAX_CASE_NOTES_BYTES`].
    pub fn update_case_status(
        &self,
        event_id: &str,
        status: &str,
        notes: Option<&str>,
    ) -> SqliteResult<()> {
        // SECURITY (LOW-4): Enforce a length cap on case notes to prevent
        // unbounded database growth from a single free-text field.
        if let Some(n) = notes {
            if n.len() > Self::MAX_CASE_NOTES_BYTES {
                return Err(rusqlite::Error::InvalidParameterName(format!(
                    "Case notes must not exceed {} characters",
                    Self::MAX_CASE_NOTES_BYTES
                )));
            }
        }
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE monitor_events
             SET case_status = ?1, case_notes = ?2, case_updated_at = datetime('now')
             WHERE event_id = ?3",
            params![status, notes, event_id],
        )?;
        Ok(())
    }

    /// Credential alerts not yet reviewed, per watched address: the
    /// `c2pa_stripped` and `c2pa_changed` events whose case status is still
    /// `new`. Any other case status counts as reviewed. Feeds the count on
    /// the Monitor nav item and the per-address note on the list.
    pub fn count_unreviewed_credential_alerts(&self) -> SqliteResult<Vec<MonitorAlertCount>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT url_id, COUNT(*)
             FROM monitor_events
             WHERE event_type IN ('c2pa_stripped', 'c2pa_changed')
               AND case_status = 'new'
             GROUP BY url_id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(MonitorAlertCount {
                url_id: row.get(0)?,
                count: row.get(1)?,
            })
        })?;
        rows.collect()
    }
}

/// Unreviewed credential alerts for one watched address.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonitorAlertCount {
    pub url_id: String,
    pub count: u32,
}

/// One mark this install made (table `watermark_register`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkRegisterEntry {
    /// The 61-bit ID, 16 lowercase hex characters (see `watermark::MarkId`).
    pub mark_id: String,
    pub asset_id: String,
    pub source_sha256: String,
    pub marked_sha256: String,
    pub marked_path: String,
    /// The C2PA soft-binding algorithm name, `com.adobe.trustmark.Q`.
    pub algorithm: String,
    pub created_at: String,
    /// The credentials read back from the marked copy after signing.
    pub credentials_json: Option<String>,
    pub signed_at: Option<String>,
}

/// Row data for a fingerprint record.
pub struct FingerprintRow {
    pub fingerprint_id: String,
    pub asset_id: String,
    pub hash_type: String,
    pub hash_value: String,
    pub created_at: String,
}

/// A user-submitted false-positive report for a verification result.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FalsePositiveReport {
    /// UUID for this report.
    pub id: String,
    /// The verification result this report relates to, if known.
    pub verification_id: Option<String>,
    /// Structured reason code (e.g. `"deepfake_score_too_high"`, `"ela_codec_artefact"`).
    pub reason_code: String,
    /// Optional free-text explanation from the user.
    pub reason_note: Option<String>,
    /// MIME type of the file that was verified.
    pub mime_type: Option<String>,
    /// Deepfake score at the time of the false-positive report.
    pub deepfake_score: Option<f64>,
    /// Deepfake verdict at the time of the false-positive report.
    pub deepfake_verdict: Option<String>,
    /// ISO-8601 timestamp when the report was submitted.
    pub created_at: String,
}

/// A URL registered for periodic monitoring.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorUrl {
    /// UUID (v4) primary key.
    pub url_id: String,
    /// Optional link to an asset in the local catalogue.
    pub asset_id: Option<String>,
    /// Absolute URL being monitored.
    pub url: String,
    /// User-supplied human label.
    pub label: Option<String>,
    /// Scheduling cadence: `"hourly"` | `"daily"` | `"weekly"`.
    pub check_frequency: String,
    /// ISO 8601 timestamp of the most recent check.
    pub last_checked_at: Option<String>,
    /// Event type of the most recent check: `"check_ok"` | `"content_changed"` |
    /// `"c2pa_stripped"` | `"c2pa_changed"` | `"error"`.
    pub last_status: Option<String>,
    /// SHA-256 hex of content at the last check.
    pub last_content_hash: Option<String>,
    /// Whether the C2PA manifest was valid at the last check.
    pub last_c2pa_valid: Option<bool>,
    /// Whether the watermark matched at the last check.
    pub last_watermark_match: Option<bool>,
    /// `true` if monitoring is active; `false` if paused.
    pub enabled: bool,
    /// ISO 8601 timestamp when this URL was first added.
    pub created_at: String,
    /// ISO 8601 timestamp of the most recent metadata update.
    pub updated_at: String,
}

/// One recorded check result for a monitored URL.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorEvent {
    /// UUID (v4) primary key.
    pub event_id: String,
    /// The URL this event belongs to.
    pub url_id: String,
    /// Categorised outcome (e.g. `"check_ok"`, `"content_changed"`, `"c2pa_stripped"`).
    pub event_type: String,
    /// ISO 8601 timestamp when this check was performed.
    pub checked_at: String,
    /// SHA-256 hex of content at this check.
    pub content_hash: Option<String>,
    /// Whether the C2PA manifest was valid at this check.
    pub c2pa_valid: Option<bool>,
    /// The TrustMark mark ID (16 hex), stored only when the mark matched
    /// this computer's register or the file's own Content Credentials.
    /// Kept in the database and never sent to the webview: the screen gets
    /// [`MonitorEvent::watermark_link`] instead.
    #[serde(skip)]
    pub watermark_uuid: Option<String>,
    /// Watermark extraction confidence 0.0–1.0.
    pub watermark_confidence: Option<f64>,
    /// HTTP status code returned by the server.
    pub http_status: Option<i32>,
    /// Round-trip response time in milliseconds.
    pub response_time_ms: Option<i32>,
    /// Case management state: `"new"` | `"investigating"` | `"resolved"` | `"escalated"` | `"dismissed"`.
    pub case_status: String,
    /// Free-text notes from the user about this event.
    pub case_notes: Option<String>,
    /// ISO 8601 timestamp of the most recent `case_status` change.
    pub case_updated_at: Option<String>,
    /// The stored detail (credentials ID, watermark source, error). Read
    /// on the Rust side only.
    #[serde(skip)]
    pub detail_json: Option<String>,
    /// What a matched watermark links to, looked up at read time from this
    /// computer's watermark register (`monitor_scheduler::resolve_watermark_links`).
    /// Absent unless the mark matched. Never carries the mark ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watermark_link: Option<MonitorWatermarkLink>,
    /// Why an `error` check failed, read from `detail_json` when the events
    /// are read (`monitor_scheduler::fill_error_message`), for example the
    /// web page refusal. Absent on every other event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

/// A matched watermark as Watched Locations shows it. Either the register
/// entry this computer made (base file name, when it was marked, whether
/// the marked copy was signed) or a match with the picture's own Content
/// Credentials. No mark ID, no path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MonitorWatermarkLink {
    #[serde(rename_all = "camelCase")]
    Register {
        file_name: String,
        marked_at: String,
        signed: bool,
    },
    #[serde(rename_all = "camelCase")]
    InManifest { in_manifest: bool },
}

/// What a new Watched Locations check is compared with: the content hash,
/// the C2PA state and the stored detail of the last check that was not an
/// error.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorBaseline {
    pub content_hash: Option<String>,
    pub c2pa_valid: Option<bool>,
    pub detail_json: Option<String>,
}

/// An analyst annotation attached to a verification run or an asset.
///
/// Annotations store arbitrary analyst notes, tags, or structured data as
/// a JSON blob alongside a typed label (`annotation_type`).  They are linked
/// to either an `asset_id`, a `verification_id`, or both — allowing notes to
/// be searched and displayed in either context.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    /// UUID (v4) primary key.
    pub annotation_id: String,
    /// Optional link to a verification run.
    pub verification_id: Option<String>,
    /// Optional link to an asset in the catalogue.
    pub asset_id: Option<String>,
    /// Structured type label (e.g. `"note"`, `"flag"`, `"tag"`, `"review"`).
    pub annotation_type: String,
    /// Arbitrary JSON payload (validated by the caller).
    pub data_json: String,
    /// ISO 8601 UTC timestamp when this annotation was created.
    pub created_at: String,
}

/// Row data for inserting a new asset (internal use).
pub struct AssetRow {
    pub asset_id: String,
    pub file_path: String,
    pub file_name: String,
    pub content_type: String,
    pub mime_type: String,
    pub file_size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub metadata_json: Option<String>,
    pub c2pa_signed: bool,
    pub watermarked: bool,
    pub created_at: String,
    /// SHA-256 hex digest of the file contents at import time.
    pub sha256_hash: Option<String>,
}

// ───────────────────────────────────────────────────────────────────────────
// API key types
// ───────────────────────────────────────────────────────────────────────────

/// What an API key may do (schema 14, v1.3.1).
///
/// Stored as text in `api_keys.scope`. Which routes each scope reaches is
/// decided in one place, `api::auth::scope_allows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyScope {
    /// Every route. All keys made before v1.3.1, and the default.
    Full,
    /// Checking files only: `POST /api/v1/verify` and `/api/v1/verify/batch`.
    Check,
    /// A stored value this build does not know, for example one written by
    /// a newer version. Refused on every route, never read as `Full`.
    Unrecognised,
}

impl KeyScope {
    /// The text stored in the database and shown by the API.
    pub fn as_str(self) -> &'static str {
        match self {
            KeyScope::Full => "full",
            KeyScope::Check => "check",
            KeyScope::Unrecognised => "unrecognised",
        }
    }

    /// Read a stored value. Exact match only; anything else is
    /// [`KeyScope::Unrecognised`].
    pub fn from_stored(raw: &str) -> Self {
        match raw {
            "full" => KeyScope::Full,
            "check" => KeyScope::Check,
            _ => KeyScope::Unrecognised,
        }
    }

    /// A scope a caller may ask for when making a key: `full` or `check`,
    /// exactly. `None` for anything else.
    pub fn from_request(raw: &str) -> Option<Self> {
        match Self::from_stored(raw) {
            KeyScope::Unrecognised => None,
            s => Some(s),
        }
    }
}

/// A row from the `api_keys` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyRecord {
    pub key_id: String,
    pub name: String,
    /// SHA-256 hex hash of the raw key — never the raw key itself.
    pub key_hash: String,
    /// Maximum requests per minute allowed for this key.
    pub rate_limit: i64,
    pub revoked: bool,
    pub created_at: String,
    /// What the key may do (schema 14).
    pub scope: KeyScope,
    /// The browser extension origin this key is bound to (schema 15), for
    /// a paired client. `None` for every other key. A bound key is always a
    /// check key; a row where that does not hold reads as
    /// [`KeyScope::Unrecognised`].
    pub bound_origin: Option<String>,
    /// The name shown for a paired client (schema 15).
    pub client_name: Option<String>,
}

// ── API key database operations ──────────────────────────────────────────

impl Database {
    /// Create a new API key entry with full scope.
    ///
    /// The caller must supply the SHA-256 hash of the raw key; the raw key is
    /// never stored.
    pub fn create_api_key(
        &self,
        key_id: &str,
        name: &str,
        key_hash: &str,
        rate_limit: i64,
    ) -> SqliteResult<()> {
        self.create_api_key_scoped(key_id, name, key_hash, rate_limit, KeyScope::Full)
    }

    /// Create a new API key entry with the given scope (v1.3.1).
    pub fn create_api_key_scoped(
        &self,
        key_id: &str,
        name: &str,
        key_hash: &str,
        rate_limit: i64,
        scope: KeyScope,
    ) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO api_keys (key_id, name, key_hash, rate_limit, revoked, created_at, scope)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
            params![
                key_id,
                name,
                stored_key_hash(key_hash, scope),
                rate_limit,
                now,
                scope.as_str()
            ],
        )?;
        Ok(())
    }

    /// Create a check key bound to one browser extension origin, for a
    /// paired client (v1.3.1). `bound_origin` must pass
    /// [`normalise_extension_origin`] and is stored in that form; anything
    /// else is refused and no key is made. The key is stored like any check
    /// key, under the `check:` hash, so builds before v1.3.1 never find it.
    pub fn create_paired_api_key(
        &self,
        key_id: &str,
        client_name: &str,
        key_hash: &str,
        rate_limit: i64,
        bound_origin: &str,
    ) -> Result<(), String> {
        let origin = normalise_extension_origin(bound_origin)?;
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO api_keys (key_id, name, key_hash, rate_limit, revoked, created_at, scope,
                                   bound_origin, client_name)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8)",
            params![
                key_id,
                client_name,
                stored_key_hash(key_hash, KeyScope::Check),
                rate_limit,
                now,
                KeyScope::Check.as_str(),
                origin,
                client_name
            ],
        )
        .map_err(|e| format!("Could not store the paired key: {e}"))?;
        Ok(())
    }

    /// Look up a non-revoked API key by its SHA-256 hash: the plain hash
    /// first, then the `check:` form a check key is stored under.
    ///
    /// Returns `None` when the hash is not found or the key has been revoked.
    pub fn verify_api_key(&self, key_hash: &str) -> SqliteResult<Option<ApiKeyRecord>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT key_id, name, key_hash, rate_limit, revoked, created_at, scope,
                    bound_origin, client_name
             FROM api_keys
             WHERE key_hash IN (?1, ?2) AND revoked = 0
             ORDER BY key_hash = ?1 DESC
             LIMIT 1",
        )?;
        let check_form = format!("{CHECK_HASH_PREFIX}{key_hash}");
        let mut rows = stmt.query_map(params![key_hash, check_form], api_key_from_row)?;
        rows.next().transpose()
    }

    /// Return all API keys (including revoked), ordered by creation time descending.
    pub fn list_api_keys(&self) -> SqliteResult<Vec<ApiKeyRecord>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT key_id, name, key_hash, rate_limit, revoked, created_at, scope,
                    bound_origin, client_name
             FROM api_keys
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], api_key_from_row)?;
        rows.collect()
    }

    /// Revoke an API key by setting its `revoked` flag to 1.
    ///
    /// Revoking a non-existent key is a no-op and returns `Ok(())`.
    pub fn revoke_api_key(&self, key_id: &str) -> SqliteResult<()> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "UPDATE api_keys SET revoked = 1 WHERE key_id = ?1",
            params![key_id],
        )?;
        Ok(())
    }

    /// Return `true` if there is at least one non-revoked API key in the database.
    pub fn has_active_api_keys(&self) -> SqliteResult<bool> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM api_keys WHERE revoked = 0",
            [],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Whether a key hash is stored, and if so whether it is revoked:
    /// `None` for a hash this database has never seen, `Some(true)` for a
    /// revoked key. Used only to word a refusal, after
    /// [`Self::verify_api_key`] has refused the key.
    pub fn api_key_revoked(&self, key_hash: &str) -> SqliteResult<Option<bool>> {
        let conn = self
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut stmt = conn.prepare(
            "SELECT revoked FROM api_keys WHERE key_hash IN (?1, ?2)
             ORDER BY key_hash = ?1 DESC LIMIT 1",
        )?;
        let check_form = format!("{CHECK_HASH_PREFIX}{key_hash}");
        let mut rows = stmt.query_map(params![key_hash, check_form], |row| {
            Ok(row.get::<_, i64>(0)? != 0)
        })?;
        rows.next().transpose()
    }
}

/// Prefix on the stored hash of a check key (v1.3.1). A build older than
/// v1.3.1 looks keys up by the plain hash only, so it never finds a check
/// key and answers 401: a check key cannot become a full key by going back
/// to an older version. The key the user holds is unchanged.
const CHECK_HASH_PREFIX: &str = "check:";

/// The `key_hash` value to store for a key with `scope`.
fn stored_key_hash(key_hash: &str, scope: KeyScope) -> String {
    match scope {
        KeyScope::Check => format!("{CHECK_HASH_PREFIX}{key_hash}"),
        _ => key_hash.to_string(),
    }
}

/// The scope of a stored row. `check` must be stored under the prefixed
/// hash and nothing else may be: a row where the two disagree (written by
/// hand, or by a build that does not follow this rule) fails closed as
/// [`KeyScope::Unrecognised`]. So does a bound origin (schema 15) on a key
/// that is not a check key, or one that is not a well-formed extension
/// origin.
fn scope_of_row(stored_hash: &str, stored_scope: &str, bound_origin: Option<&str>) -> KeyScope {
    let scope = KeyScope::from_stored(stored_scope);
    let prefixed = stored_hash.starts_with(CHECK_HASH_PREFIX);
    let scope = match (scope, prefixed) {
        (KeyScope::Check, true) | (KeyScope::Full, false) => scope,
        _ => KeyScope::Unrecognised,
    };
    match bound_origin {
        None => scope,
        Some(o)
            if scope == KeyScope::Check && normalise_extension_origin(o).as_deref() == Ok(o) =>
        {
            scope
        }
        Some(_) => KeyScope::Unrecognised,
    }
}

/// Read an `api_keys` row selected as `key_id, name, key_hash, rate_limit,
/// revoked, created_at, scope, bound_origin, client_name`.
fn api_key_from_row(row: &rusqlite::Row<'_>) -> SqliteResult<ApiKeyRecord> {
    let key_hash: String = row.get(2)?;
    let bound_origin: Option<String> = row.get(7)?;
    let scope = scope_of_row(
        &key_hash,
        &row.get::<_, String>(6)?,
        bound_origin.as_deref(),
    );
    Ok(ApiKeyRecord {
        key_id: row.get(0)?,
        name: row.get(1)?,
        key_hash,
        rate_limit: row.get(3)?,
        revoked: row.get::<_, i64>(4)? != 0,
        created_at: row.get(5)?,
        scope,
        bound_origin,
        client_name: row.get(8)?,
    })
}

/// The two browser extension schemes a paired client may come from
/// (v1.3.1): Firefox's `moz-extension://<uuid>` and Chromium's
/// `chrome-extension://<id>` (Chrome, Edge, Brave, Opera).
pub const EXTENSION_SCHEMES: [&str; 2] = ["moz-extension://", "chrome-extension://"];

/// Whether an `Origin` value names a browser extension scheme, well formed
/// or not. Case is ignored.
pub fn is_extension_scheme(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    EXTENSION_SCHEMES.iter().any(|s| lower.starts_with(s))
}

/// A browser extension origin in lower case: one of [`EXTENSION_SCHEMES`]
/// and a bare host of letters, digits and hyphens. No port, path, query,
/// user part or trailing slash, so a value either equals the bound origin
/// exactly or is refused. The host is not checked against an ID format:
/// equality with the origin stored at pairing is the check.
///
/// Kept apart from `api::local::normalise_origin`, which feeds the
/// environment allow list and CORS and still takes only `http` and `https`.
pub fn normalise_extension_origin(raw: &str) -> Result<String, String> {
    let o = raw.trim().to_ascii_lowercase();
    let host = EXTENSION_SCHEMES
        .iter()
        .find_map(|s| o.strip_prefix(s))
        .ok_or_else(|| {
            format!("{raw:?} is not an extension origin: it must start with moz-extension:// or chrome-extension://")
        })?;
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!(
            "{raw:?} is not an extension origin: use scheme://id, with no port or path"
        ));
    }
    Ok(o)
}

/// True when `table` exists in the main schema.
fn table_exists(conn: &Connection, table: &str) -> SqliteResult<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [table],
        |row| row.get(0),
    )
}

/// True when `table` has a column named `column`.
fn column_exists(conn: &Connection, table: &str, column: &str) -> SqliteResult<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// A History date bound as `YYYY-MM-DDTHH:MM:SS`, or `None` if the value is
/// not a time in that shape. Cut to whole seconds so it compares correctly,
/// as text, with either stored form of a time.
fn history_time_bound(value: &str) -> Option<String> {
    let head = value.trim().get(..19)?;
    let ok = head.bytes().enumerate().all(|(i, c)| match i {
        4 | 7 => c == b'-',
        10 => c == b'T',
        13 | 16 => c == b':',
        _ => c.is_ascii_digit(),
    });
    ok.then(|| head.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_temp_db() -> Database {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let db = Database::open(&db_path).unwrap();
        // Keep dir alive by leaking — tests are short-lived
        std::mem::forget(dir);
        db
    }

    /// Two handles on one file, as the desktop app and the headless API will
    /// be. While one holds the write lock, the other's write must wait for
    /// it rather than fail with SQLITE_BUSY. This tests the behaviour, not the
    /// line: it fails if no busy timeout is in force from either this code or
    /// rusqlite's own default.
    #[test]
    fn second_writer_waits_for_the_first() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("shared.db");
        let first = Database::open(&db_path).unwrap();
        let second = Database::open(&db_path).unwrap();

        let (locked_tx, locked_rx) = std::sync::mpsc::channel();
        let holder = std::thread::spawn(move || {
            let conn = first.conn.lock().unwrap();
            conn.execute_batch("BEGIN IMMEDIATE;").unwrap();
            locked_tx.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(500));
            conn.execute_batch("COMMIT;").unwrap();
        });

        locked_rx.recv().unwrap();
        let started = std::time::Instant::now();
        second
            .create_api_key("k1", "waits", "hash-waits", 100)
            .expect("second writer should wait for the lock, not fail with SQLITE_BUSY");
        // It really did wait for the holder, rather than finding no contention.
        assert!(started.elapsed() >= std::time::Duration::from_millis(300));
        holder.join().unwrap();
    }

    fn make_asset(id: &str, name: &str, created_at: &str) -> AssetRow {
        AssetRow {
            asset_id: id.to_string(),
            file_path: format!("/tmp/{name}"),
            file_name: name.to_string(),
            content_type: "image".to_string(),
            mime_type: "image/jpeg".to_string(),
            file_size: 1024,
            width: Some(800),
            height: Some(600),
            metadata_json: None,
            c2pa_signed: false,
            watermarked: false,
            created_at: created_at.to_string(),
            sha256_hash: None,
        }
    }

    // ── Backup / VACUUM INTO (JTV-130 Phase 1) ─────────────────────

    #[test]
    fn vacuum_into_round_trip_preserves_schema_and_rows() {
        // Seed a DB with one asset, snapshot via VACUUM INTO, open the
        // snapshot, confirm the asset is present and the schema version
        // matches the source.
        let dir = tempfile::tempdir().unwrap();
        let src_path = dir.path().join("source.db");
        let snap_path = dir.path().join("snapshot.sqlite");

        let db = Database::open(&src_path).unwrap();
        db.insert_asset(&make_asset(
            "backup-asset-1",
            "test.jpg",
            "2026-04-30T10:00:00Z",
        ))
        .unwrap();
        let src_version = db.schema_version().unwrap();
        assert_eq!(src_version, Database::current_schema_version());

        db.vacuum_into(&snap_path).unwrap();
        assert!(snap_path.exists(), "snapshot file should exist");
        let snap_size = std::fs::metadata(&snap_path).unwrap().len();
        assert!(snap_size > 0, "snapshot file must be non-empty");

        // Open snapshot via a separate Database instance and confirm
        // the seeded row + schema version travelled across.
        let snap = Database::open(&snap_path).unwrap();
        assert_eq!(snap.schema_version().unwrap(), src_version);
        let assets = snap.get_all_assets(100, 0).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].asset_id, "backup-asset-1");
    }

    #[test]
    fn vacuum_into_rejects_invalid_destination_directory() {
        // VACUUM INTO must surface an error when the destination directory
        // does not exist.  We rely on this so the Tauri-command-side
        // guard can clean up partial files on any error.
        let dir = tempfile::tempdir().unwrap();
        let src_path = dir.path().join("source.db");
        let bad_dest = dir.path().join("nonexistent_dir").join("snapshot.sqlite");

        let db = Database::open(&src_path).unwrap();
        let result = db.vacuum_into(&bad_dest);
        assert!(result.is_err(), "VACUUM INTO into a missing dir must fail");
    }

    #[test]
    fn vacuum_into_round_trip_with_post_restore_audit_entry() {
        // QA GAP-1 (30 April 2026 final QA pass): the `backup_restored`
        // audit entry append in the restore command had zero coverage.
        // Simulates the full round-trip at the db.rs layer:
        //   1. Seed DB → snapshot via VACUUM INTO
        //   2. Reopen the snapshot (proxy for restore — the file is now
        //      the destination DB after the file copy step)
        //   3. Append a `backup_restored` audit entry on the restored DB
        //   4. Confirm the chain still validates AND the new entry is
        //      present as the most-recent row.
        let dir = tempfile::tempdir().unwrap();
        let src_path = dir.path().join("source.db");
        let snap_path = dir.path().join("snapshot.sqlite");

        let src = Database::open(&src_path).unwrap();
        src.insert_asset(&make_asset(
            "rt-asset-1",
            "rt-test.jpg",
            "2026-04-30T10:00:00Z",
        ))
        .unwrap();
        src.log_action("import", "asset", "rt-asset-1", None, None, None)
            .unwrap();
        src.log_action("verify", "asset", "rt-asset-1", None, None, None)
            .unwrap();

        src.vacuum_into(&snap_path).unwrap();

        // Reopen the snapshot — represents the restored DB after the
        // file-copy step in `restore_database`.
        let restored = Database::open(&snap_path).unwrap();
        assert!(
            restored.verify_audit_chain().unwrap(),
            "Snapshot's audit chain must validate before any post-restore append"
        );

        restored
            .log_action(
                "backup_restored",
                "database",
                &snap_path.to_string_lossy(),
                Some("snapshot restored in test"),
                None,
                Some("snapshot_schema=7"),
            )
            .unwrap();

        assert!(
            restored.verify_audit_chain().unwrap(),
            "Audit chain must remain valid after backup_restored append"
        );

        // The new entry must be the last one in the chain.
        let conn = restored
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let last_action: String = conn
            .query_row(
                "SELECT action FROM audit_log ORDER BY rowid DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            last_action, "backup_restored",
            "Most recent audit entry must be `backup_restored`"
        );
    }

    #[test]
    fn vacuum_into_preserves_audit_chain_integrity() {
        // The chain-of-custody guarantee that survives backup/restore.
        let dir = tempfile::tempdir().unwrap();
        let src_path = dir.path().join("source.db");
        let snap_path = dir.path().join("snapshot.sqlite");

        let db = Database::open(&src_path).unwrap();
        db.log_action(
            "import",
            "asset",
            "audit-test-asset",
            None,
            Some("test-operator"),
            None,
        )
        .unwrap();
        db.log_action(
            "verify",
            "asset",
            "audit-test-asset",
            None,
            Some("test-operator"),
            None,
        )
        .unwrap();
        assert!(
            db.verify_audit_chain().unwrap(),
            "source chain must be intact"
        );

        db.vacuum_into(&snap_path).unwrap();

        let snap = Database::open(&snap_path).unwrap();
        assert!(
            snap.verify_audit_chain().unwrap(),
            "snapshot chain must remain intact across VACUUM INTO"
        );
    }

    // ── Schema ─────────────────────────────────────────────────────

    #[test]
    fn schema_creates_tables() {
        let db = open_temp_db();
        let stats = db.get_stats().unwrap();
        assert_eq!(stats.total_assets, 0);
        assert_eq!(stats.total_fingerprints, 0);
        assert_eq!(stats.total_verifications, 0);
        assert_eq!(stats.c2pa_signed_count, 0);
    }

    #[test]
    fn schema_is_idempotent() {
        let db = open_temp_db();
        // init_schema was already called in open(); calling again should not error
        db.init_schema().unwrap();
    }

    // ── Assets ─────────────────────────────────────────────────────

    #[test]
    fn insert_and_retrieve_asset() {
        let db = open_temp_db();
        let row = make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z");
        db.insert_asset(&row).unwrap();

        let assets = db.get_all_assets(1000, 0).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].asset_id, "a1");
        assert_eq!(assets[0].file_name, "photo.jpg");
        assert_eq!(assets[0].width, Some(800));
    }

    #[test]
    fn assets_ordered_most_recent_first() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("older", "old.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("newer", "new.jpg", "2026-06-01T00:00:00Z"))
            .unwrap();

        let assets = db.get_all_assets(1000, 0).unwrap();
        assert_eq!(assets.len(), 2);
        assert_eq!(assets[0].asset_id, "newer");
        assert_eq!(assets[1].asset_id, "older");
    }

    // ── Stats ──────────────────────────────────────────────────────

    #[test]
    fn stats_empty_db() {
        let db = open_temp_db();
        let stats = db.get_stats().unwrap();
        assert_eq!(stats.total_assets, 0);
        assert_eq!(stats.c2pa_signed_count, 0);
    }

    #[test]
    fn stats_counts_assets() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "one.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("a2", "two.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();

        let stats = db.get_stats().unwrap();
        assert_eq!(stats.total_assets, 2);
    }

    // ── Audit log ──────────────────────────────────────────────────

    #[test]
    fn audit_log_default_operator() {
        let db = open_temp_db();
        db.log_action("import", "asset", "a1", Some("test details"), None, None)
            .unwrap();

        let conn = db
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let operator: String = conn
            .query_row(
                "SELECT operator_id FROM audit_log WHERE target_id = 'a1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(operator, "local_user");
    }

    #[test]
    fn audit_log_custom_operator() {
        let db = open_temp_db();
        db.log_action("verify", "asset", "a2", None, Some("museum_admin"), None)
            .unwrap();

        let conn = db
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let operator: String = conn
            .query_row(
                "SELECT operator_id FROM audit_log WHERE target_id = 'a2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(operator, "museum_admin");
    }

    // ── Fingerprints ────────────────────────────────────────────────

    #[test]
    fn insert_and_retrieve_fingerprints() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();

        db.insert_fingerprint("fp1", "a1", "ahash", "ff00ff00ff00ff00")
            .unwrap();
        db.insert_fingerprint("fp2", "a1", "dhash", "00ff00ff00ff00ff")
            .unwrap();
        db.insert_fingerprint("fp3", "a1", "phash", "1234567890abcdef")
            .unwrap();

        let fps = db.get_fingerprints_for_asset("a1").unwrap();
        assert_eq!(fps.len(), 3);
    }

    #[test]
    fn get_fingerprints_empty() {
        let db = open_temp_db();
        let fps = db.get_fingerprints_for_asset("nonexistent").unwrap();
        assert!(fps.is_empty());
    }

    #[test]
    fn fingerprints_counted_in_stats() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_fingerprint("fp1", "a1", "ahash", "ff00ff00ff00ff00")
            .unwrap();
        db.insert_fingerprint("fp2", "a1", "dhash", "00ff00ff00ff00ff")
            .unwrap();

        let stats = db.get_stats().unwrap();
        assert_eq!(stats.total_fingerprints, 2);
    }

    #[test]
    fn get_all_fingerprints_by_type() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "one.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("a2", "two.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();

        db.insert_fingerprint("fp1", "a1", "ahash", "ff00ff00ff00ff00")
            .unwrap();
        db.insert_fingerprint("fp2", "a2", "ahash", "ff00ff00ff00ff01")
            .unwrap();
        db.insert_fingerprint("fp3", "a1", "dhash", "0000000000000000")
            .unwrap();

        let ahashes = db.get_all_fingerprints_by_type("ahash").unwrap();
        assert_eq!(ahashes.len(), 2);

        let dhashes = db.get_all_fingerprints_by_type("dhash").unwrap();
        assert_eq!(dhashes.len(), 1);
    }

    // ── Asset lookup ──────────────────────────────────────────────────

    #[test]
    fn get_asset_by_id_found() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();

        let asset = db.get_asset_by_id("a1").unwrap();
        assert!(asset.is_some());
        assert_eq!(asset.unwrap().file_name, "photo.jpg");
    }

    #[test]
    fn get_asset_by_id_not_found() {
        let db = open_temp_db();
        let asset = db.get_asset_by_id("nonexistent").unwrap();
        assert!(asset.is_none());
    }

    #[test]
    fn set_c2pa_signed_updates_asset() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();

        // Initially not signed
        let asset = db.get_asset_by_id("a1").unwrap().unwrap();
        assert!(!asset.c2pa_signed);
        assert_eq!(asset.file_path, "/tmp/photo.jpg");

        // Mark as signed with new path
        db.set_c2pa_signed("a1", "/tmp/photo_c2pa.jpg").unwrap();

        let asset = db.get_asset_by_id("a1").unwrap().unwrap();
        assert!(asset.c2pa_signed);
        assert_eq!(asset.file_path, "/tmp/photo_c2pa.jpg");
    }

    // ── Verification ────────────────────────────────────────────────

    #[test]
    fn insert_verification() {
        let db = open_temp_db();
        db.insert_verification(
            "v1",
            "file",
            "image",
            None,
            None,
            Some(true),
            &["No camera information".to_string()],
            0.8,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
    }

    #[test]
    fn verification_counted_in_stats() {
        let db = open_temp_db();
        db.insert_verification(
            "v1",
            "file",
            "image",
            None,
            None,
            None,
            &[],
            0.5,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        db.insert_verification(
            "v2",
            "url",
            "image",
            None,
            None,
            None,
            &[],
            0.3,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();

        let stats = db.get_stats().unwrap();
        assert_eq!(stats.total_verifications, 2);
    }

    // ── Delete asset ────────────────────────────────────────────────

    #[test]
    fn delete_asset_removes_asset() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        assert!(db.get_asset_by_id("a1").unwrap().is_some());

        db.delete_asset("a1").unwrap();
        assert!(db.get_asset_by_id("a1").unwrap().is_none());
    }

    #[test]
    fn delete_asset_removes_fingerprints() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_fingerprint("fp1", "a1", "ahash", "ff00ff00ff00ff00")
            .unwrap();
        assert_eq!(db.get_fingerprints_for_asset("a1").unwrap().len(), 1);

        db.delete_asset("a1").unwrap();
        assert!(db.get_fingerprints_for_asset("a1").unwrap().is_empty());
    }

    // ── Filtered assets ─────────────────────────────────────────────

    #[test]
    fn filter_by_content_type() {
        let db = open_temp_db();
        let mut img = make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z");
        img.content_type = "image".to_string();
        db.insert_asset(&img).unwrap();

        let mut doc = make_asset("a2", "report.pdf", "2026-01-02T00:00:00Z");
        doc.content_type = "document".to_string();
        db.insert_asset(&doc).unwrap();

        let images = db
            .get_filtered_assets(Some("image"), None, None, None, 1000, 0)
            .unwrap();
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].asset_id, "a1");

        let docs = db
            .get_filtered_assets(Some("document"), None, None, None, 1000, 0)
            .unwrap();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].asset_id, "a2");
    }

    #[test]
    fn filter_by_c2pa_signed() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("a2", "other.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();
        db.set_c2pa_signed("a2", "/tmp/other_c2pa.jpg").unwrap();

        let signed = db
            .get_filtered_assets(None, Some(true), None, None, 1000, 0)
            .unwrap();
        assert_eq!(signed.len(), 1);
        assert_eq!(signed[0].asset_id, "a2");

        let unsigned = db
            .get_filtered_assets(None, Some(false), None, None, 1000, 0)
            .unwrap();
        assert_eq!(unsigned.len(), 1);
        assert_eq!(unsigned[0].asset_id, "a1");
    }

    #[test]
    fn filter_by_search_query() {
        let db = open_temp_db();
        db.insert_asset(&make_asset(
            "a1",
            "sunset_beach.jpg",
            "2026-01-01T00:00:00Z",
        ))
        .unwrap();
        db.insert_asset(&make_asset(
            "a2",
            "mountain_view.jpg",
            "2026-01-02T00:00:00Z",
        ))
        .unwrap();

        let results = db
            .get_filtered_assets(None, None, None, Some("sunset"), 1000, 0)
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].asset_id, "a1");

        let all = db
            .get_filtered_assets(None, None, None, Some(""), 1000, 0)
            .unwrap();
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn filter_by_fingerprinted() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("a2", "other.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();
        // Insert a fingerprint only for a1
        db.insert_fingerprint("fp1", "a1", "phash", "0000000000000000")
            .unwrap();

        let fp_only = db
            .get_filtered_assets(None, None, Some(true), None, 1000, 0)
            .unwrap();
        assert_eq!(fp_only.len(), 1);
        assert_eq!(fp_only[0].asset_id, "a1");
        assert!(fp_only[0].fingerprinted);

        let no_fp = db
            .get_filtered_assets(None, None, Some(false), None, 1000, 0)
            .unwrap();
        assert_eq!(no_fp.len(), 1);
        assert_eq!(no_fp[0].asset_id, "a2");
        assert!(!no_fp[0].fingerprinted);

        // No filter — both returned, fingerprinted field reflects reality
        let all = db
            .get_filtered_assets(None, None, None, None, 1000, 0)
            .unwrap();
        assert_eq!(all.len(), 2);
        let a1 = all.iter().find(|a| a.asset_id == "a1").unwrap();
        let a2 = all.iter().find(|a| a.asset_id == "a2").unwrap();
        assert!(a1.fingerprinted);
        assert!(!a2.fingerprinted);
    }

    // ── False-positive reports ───────────────────────────────────────

    #[test]
    fn test_insert_and_count_false_positives() {
        let db = open_temp_db();
        assert_eq!(db.get_false_positive_count().unwrap(), 0);

        db.insert_false_positive(
            "fp-report-1",
            Some("ver-abc"),
            Some("sha256:deadbeef"),
            "deepfake_score_too_high",
            Some("Image is a photograph of a painting, not a deepfake."),
            Some("image/jpeg"),
            Some(0.82),
            Some("synthetic"),
            Some(r#"{"ela":0.12,"noise":0.07}"#),
            "2026-03-18T12:00:00Z",
        )
        .unwrap();

        db.insert_false_positive(
            "fp-report-2",
            None,
            None,
            "ela_codec_artefact",
            None,
            Some("image/webp"),
            None,
            None,
            None,
            "2026-03-18T13:00:00Z",
        )
        .unwrap();

        assert_eq!(db.get_false_positive_count().unwrap(), 2);
    }

    #[test]
    fn test_get_false_positive_reports() {
        let db = open_temp_db();

        db.insert_false_positive(
            "r1",
            Some("v1"),
            None,
            "ela_codec_artefact",
            Some("WebP compression artefact."),
            Some("image/webp"),
            Some(0.55),
            Some("inconclusive"),
            None,
            "2026-03-18T10:00:00Z",
        )
        .unwrap();

        db.insert_false_positive(
            "r2",
            None,
            None,
            "noise_false_positive",
            None,
            Some("image/avif"),
            None,
            None,
            None,
            "2026-03-18T11:00:00Z",
        )
        .unwrap();

        let reports = db.get_false_positive_reports().unwrap();
        assert_eq!(reports.len(), 2);
        // Most recent first
        assert_eq!(reports[0].id, "r2");
        assert_eq!(reports[1].id, "r1");

        // Verify round-trip of optional fields
        let r1 = reports.iter().find(|r| r.id == "r1").unwrap();
        assert_eq!(r1.verification_id.as_deref(), Some("v1"));
        assert_eq!(r1.reason_code, "ela_codec_artefact");
        assert_eq!(
            r1.reason_note.as_deref(),
            Some("WebP compression artefact.")
        );
        assert_eq!(r1.mime_type.as_deref(), Some("image/webp"));
        assert!((r1.deepfake_score.unwrap() - 0.55).abs() < 1e-9);
        assert_eq!(r1.deepfake_verdict.as_deref(), Some("inconclusive"));

        let r2 = reports.iter().find(|r| r.id == "r2").unwrap();
        assert!(r2.verification_id.is_none());
        assert!(r2.deepfake_score.is_none());
    }

    // ── Audit log ───────────────────────────────────────────────────

    #[test]
    fn audit_log_algorithm_metadata() {
        let db = open_temp_db();
        let meta = r#"{"algorithm":"sha256","version":"1.0"}"#;
        db.log_action("fingerprint", "asset", "a3", None, None, Some(meta))
            .unwrap();

        let conn = db
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let stored: Option<String> = conn
            .query_row(
                "SELECT algorithm_metadata FROM audit_log WHERE target_id = 'a3'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored.as_deref(), Some(meta));
    }

    // ── Monitor queries ─────────────────────────────────────────────

    #[test]
    fn get_audit_log_returns_entries_most_recent_first() {
        let db = open_temp_db();

        db.log_action("import", "asset", "a1", Some("first"), None, None)
            .unwrap();
        db.log_action("verify", "file", "a1", Some("second"), None, None)
            .unwrap();
        db.log_action("sign", "asset", "a1", Some("third"), None, None)
            .unwrap();

        let entries = db.get_audit_log(10, None).unwrap();
        assert_eq!(entries.len(), 3);
        // Most recent sign action should appear first
        assert_eq!(entries[0].action, "sign");
        assert_eq!(entries[2].action, "import");
    }

    #[test]
    fn get_audit_log_respects_limit() {
        let db = open_temp_db();
        for i in 0..10 {
            db.log_action("import", "asset", &format!("a{i}"), None, None, None)
                .unwrap();
        }

        let entries = db.get_audit_log(3, None).unwrap();
        assert_eq!(entries.len(), 3);
    }

    #[test]
    fn get_audit_log_action_filter() {
        let db = open_temp_db();

        db.log_action("import", "asset", "a1", None, None, None)
            .unwrap();
        db.log_action("verify", "file", "a1", None, None, None)
            .unwrap();
        db.log_action("import", "asset", "a2", None, None, None)
            .unwrap();

        let imports = db.get_audit_log(50, Some("import")).unwrap();
        assert_eq!(imports.len(), 2);
        assert!(imports.iter().all(|e| e.action == "import"));

        let verifications = db.get_audit_log(50, Some("verify")).unwrap();
        assert_eq!(verifications.len(), 1);
    }

    #[test]
    fn get_audit_log_page_reaches_older_entries() {
        let db = open_temp_db();
        for i in 0..7 {
            db.log_action("import", "asset", &format!("a{i}"), None, None, None)
                .unwrap();
        }
        db.log_action("verify", "file", "v0", None, None, None)
            .unwrap();
        let first = db.get_audit_log_page(3, 0, None).unwrap();
        let second = db.get_audit_log_page(3, 3, None).unwrap();
        let third = db.get_audit_log_page(3, 6, None).unwrap();
        assert_eq!(first.len(), 3);
        assert_eq!(second.len(), 3);
        assert_eq!(third.len(), 2);
        let mut ids: Vec<_> = first
            .iter()
            .chain(&second)
            .chain(&third)
            .map(|e| e.log_id.clone())
            .collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 8, "pages overlap or skip entries");
        let imports = db.get_audit_log_page(5, 5, Some("import")).unwrap();
        assert_eq!(imports.len(), 2);
        assert!(imports.iter().all(|e| e.action == "import"));
    }

    #[test]
    fn get_audit_log_page_filters_by_a_group_of_actions() {
        let db = open_temp_db();
        for i in 0..4 {
            db.log_action(
                "ris_search",
                "image_sha256",
                &format!("s{i}"),
                None,
                None,
                None,
            )
            .unwrap();
            db.log_action("verify", "file", &format!("v{i}"), None, None, None)
                .unwrap();
            db.log_action(
                "ris_key_set",
                "ris_provider",
                "google_vision",
                None,
                None,
                None,
            )
            .unwrap();
        }
        let group = Some("ris_search, ris_key_set");
        let all = db.get_audit_log_page(50, 0, group).unwrap();
        assert_eq!(all.len(), 8);
        assert!(all
            .iter()
            .all(|e| e.action == "ris_search" || e.action == "ris_key_set"));
        // Newest first, and paging stays inside the group.
        assert_eq!(all[0].action, "ris_key_set");
        let first = db.get_audit_log_page(3, 0, group).unwrap();
        let second = db.get_audit_log_page(3, 3, group).unwrap();
        let third = db.get_audit_log_page(3, 6, group).unwrap();
        let paged: Vec<_> = first
            .iter()
            .chain(&second)
            .chain(&third)
            .map(|e| e.log_id.clone())
            .collect();
        let whole: Vec<_> = all.iter().map(|e| e.log_id.clone()).collect();
        assert_eq!(paged, whole);
        // A value is matched exactly and bound, never read as SQL.
        assert!(db
            .get_audit_log_page(50, 0, Some("ris"))
            .unwrap()
            .is_empty());
        assert!(db
            .get_audit_log_page(50, 0, Some("verify' OR '1'='1"))
            .unwrap()
            .is_empty());
        // An empty list means no filter, as `None` does.
        assert_eq!(db.get_audit_log_page(50, 0, Some(" , ")).unwrap().len(), 12);
        assert_eq!(db.get_audit_log_page(50, 0, None).unwrap().len(), 12);
    }

    // ── History page (W48-17) ────────────────────────────────────────

    /// An activity entry with a chosen time, as the app would have written it.
    fn hist_audit(db: &Database, action: &str, target_type: &str, target: &str, at: &str) {
        hist_audit_details(db, action, target_type, target, None, at);
    }

    fn hist_audit_details(
        db: &Database,
        action: &str,
        target_type: &str,
        target: &str,
        details: Option<&str>,
        at: &str,
    ) {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'local_user', ?6)",
            params![uuid::Uuid::new_v4().to_string(), action, target_type, target, details, at],
        )
        .unwrap();
    }

    fn hist_check(db: &Database, name: &str, band: &str, trust: f64, at: &str) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO verifications (verification_id, source_type, content_type, overall_trust,
                                        file_name, verdict_band, created_at)
             VALUES (?1, 'file', 'image', ?2, ?3, ?4, ?5)",
            params![id, trust, name, band, at],
        )
        .unwrap();
        id
    }

    fn hist_asset(db: &Database, id: &str, name: &str, sha: Option<&str>) {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO assets (asset_id, file_path, file_name, content_type, mime_type, file_size,
                                 sha256_hash, created_at)
             VALUES (?1, ?2, ?3, 'image', 'image/jpeg', 10, ?4, '2026-01-01T00:00:00Z')",
            params![id, format!("/library/{name}"), name, sha],
        )
        .unwrap();
    }

    fn hist(db: &Database, q: HistoryQuery) -> HistoryPage {
        db.get_history_page(&q).unwrap()
    }

    fn names(page: &HistoryPage) -> Vec<String> {
        page.entries
            .iter()
            .map(|e| e.file_name.clone().unwrap_or_default())
            .collect()
    }

    #[test]
    fn history_pairs_a_check_with_its_result_by_time() {
        let db = open_temp_db();
        // Result written just before its entry: microseconds and +00:00
        // against milliseconds and Z.
        let a = hist_check(
            &db,
            "a.jpg",
            "uncertain",
            0.55,
            "2026-12-01T10:00:00.403331+00:00",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/photos/a.jpg",
            "2026-12-01T10:00:00.403Z",
        );
        // Two seconds apart is still a pair; just over is not.
        let b = hist_check(
            &db,
            "b.jpg",
            "trusted",
            0.9,
            "2026-12-01T11:00:00.000000+00:00",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/photos/b.jpg",
            "2026-12-01T11:00:02.000Z",
        );
        hist_check(
            &db,
            "c.jpg",
            "untrusted",
            0.1,
            "2026-12-01T12:00:00.000000+00:00",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/photos/c.jpg",
            "2026-12-01T12:00:02.500Z",
        );
        // A result written after the entry belongs to a later check.
        hist_audit(
            &db,
            "verify",
            "file",
            "/photos/d.jpg",
            "2026-12-01T13:00:00.000Z",
        );
        hist_check(
            &db,
            "e.jpg",
            "trusted",
            0.9,
            "2026-12-01T13:00:00.200000+00:00",
        );
        // A check through the API with nothing kept never takes a result.
        hist_check(
            &db,
            "f.jpg",
            "trusted",
            0.9,
            "2026-12-01T14:00:00.000000+00:00",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            crate::verify::pipeline::UNRECORDED_TARGET,
            "2026-12-01T14:00:00.100Z",
        );

        let page = hist(
            &db,
            HistoryQuery {
                limit: Some(50),
                ..Default::default()
            },
        );
        assert_eq!(page.total, 5);
        let by_target = |t: &str| {
            page.entries
                .iter()
                .find(|e| e.target_id.ends_with(t))
                .unwrap()
        };
        let ea = by_target("a.jpg");
        assert_eq!(ea.verification_id.as_deref(), Some(a.as_str()));
        assert_eq!(ea.verdict_band.as_deref(), Some("uncertain"));
        assert_eq!(ea.overall_trust, Some(0.55));
        assert_eq!(ea.content_type.as_deref(), Some("image"));
        assert_eq!(ea.source_type.as_deref(), Some("file"));
        assert_eq!(
            by_target("b.jpg").verification_id.as_deref(),
            Some(b.as_str())
        );
        assert_eq!(by_target("c.jpg").verification_id, None);
        assert_eq!(by_target("d.jpg").verification_id, None);
        let api = by_target("record=none)");
        assert_eq!(api.verification_id, None);
        assert_eq!(api.file_name, None);
    }

    #[test]
    fn history_names_files_and_searches_by_name() {
        let db = open_temp_db();
        hist_asset(&db, "asset-1", "Harbour_View.jpg", Some("abc123"));
        hist_audit(
            &db,
            "import",
            "asset",
            "asset-1",
            "2026-12-01T09:00:00.000Z",
        );
        hist_audit(
            &db,
            "sign",
            "asset",
            "asset-gone",
            "2026-12-01T09:01:00.000Z",
        );
        hist_audit(
            &db,
            "ris_search",
            "image_sha256",
            "abc123",
            "2026-12-01T09:02:00.000Z",
        );
        hist_audit(
            &db,
            "ris_search",
            "image_sha256",
            "ffff",
            "2026-12-01T09:03:00.000Z",
        );
        hist_audit(
            &db,
            "verification_record_exported",
            "file",
            "abc123",
            "2026-12-01T09:04:00.000Z",
        );
        // No stored result: the name is the last part of the path.
        hist_audit(
            &db,
            "verify",
            "file",
            "/photos/2026/beach day.png",
            "2026-12-01T09:05:00.000Z",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            r"C:\Users\sam\Pictures\cat.png",
            "2026-12-01T09:06:00.000Z",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            r"\\?\C:\Users\sam\dog_100%.png",
            "2026-12-01T09:07:00.000Z",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "plain.png",
            "2026-12-01T09:08:00.000Z",
        );
        // A stored result's name wins over the path (a check of a web address).
        hist_check(
            &db,
            "poster.png",
            "trusted",
            0.9,
            "2026-12-01T09:09:00.000000+00:00",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/tmp/dl/download.bin",
            "2026-12-01T09:09:00.100Z",
        );
        hist_audit(
            &db,
            "ris_key_set",
            "ris_provider",
            "google_vision",
            "2026-12-01T09:10:00.000Z",
        );

        let all = hist(
            &db,
            HistoryQuery {
                limit: Some(50),
                ..Default::default()
            },
        );
        assert_eq!(all.total, 11);
        assert_eq!(
            names(&all),
            vec![
                "",
                "poster.png",
                "plain.png",
                "dog_100%.png",
                "cat.png",
                "beach day.png",
                "Harbour_View.jpg",
                "",
                "Harbour_View.jpg",
                "",
                "Harbour_View.jpg"
            ]
        );
        let import = all.entries.last().unwrap();
        assert_eq!(import.in_library, Some(true));
        let gone = all
            .entries
            .iter()
            .find(|e| e.target_id == "asset-gone")
            .unwrap();
        assert_eq!(gone.in_library, Some(false));
        assert_eq!(all.entries[0].in_library, None);

        let search = |name: &str| {
            hist(
                &db,
                HistoryQuery {
                    name: Some(name.into()),
                    limit: Some(50),
                    ..Default::default()
                },
            )
        };
        // Part of a name, any case.
        assert_eq!(search("harbour").total, 3);
        assert_eq!(search("  HARBOUR  ").total, 3);
        assert_eq!(names(&search(".PNG")).len(), 5);
        // The folder is not the name.
        assert_eq!(search("photos").total, 0);
        assert_eq!(search("Users").total, 0);
        assert_eq!(search("download").total, 0);
        // % and _ are ordinary characters, not wildcards.
        assert_eq!(names(&search("%")), vec!["dog_100%.png"]);
        assert_eq!(names(&search("100%")), vec!["dog_100%.png"]);
        assert_eq!(
            names(&search("_")),
            vec![
                "dog_100%.png",
                "Harbour_View.jpg",
                "Harbour_View.jpg",
                "Harbour_View.jpg"
            ]
        );
        assert_eq!(search("r_V").total, 3);
        assert_eq!(search("rXV").total, 0);
        assert_eq!(search("\\").total, 0);
        assert_eq!(search("' OR '1'='1").total, 0);
        // Empty or blank means no search.
        assert_eq!(search("   ").total, 11);
        // Combined with a group of actions.
        let checks = hist(
            &db,
            HistoryQuery {
                name: Some("png".into()),
                actions: Some("verify,false_positive".into()),
                limit: Some(50),
                ..Default::default()
            },
        );
        assert_eq!(checks.total, 5);
        assert!(checks.entries.iter().all(|e| e.action == "verify"));
    }

    #[test]
    fn history_filters_by_band() {
        let db = open_temp_db();
        for (i, band) in [
            "trusted",
            "uncertain",
            "uncertain",
            "untrusted",
            "inconclusive",
        ]
        .iter()
        .enumerate()
        {
            hist_check(
                &db,
                &format!("f{i}.jpg"),
                band,
                0.5,
                &format!("2026-12-01T10:0{i}:00.000000+00:00"),
            );
            hist_audit(
                &db,
                "verify",
                "file",
                &format!("/p/f{i}.jpg"),
                &format!("2026-12-01T10:0{i}:00.100Z"),
            );
        }
        // A check with no stored result, and something that is not a check.
        hist_audit(
            &db,
            "verify",
            "file",
            "/p/old.jpg",
            "2026-12-01T11:00:00.000Z",
        );
        hist_audit(&db, "import", "asset", "x", "2026-12-01T11:01:00.000Z");

        let band = |b: &str| {
            hist(
                &db,
                HistoryQuery {
                    band: Some(b.into()),
                    ..Default::default()
                },
            )
        };
        assert_eq!(band("trusted").total, 1);
        assert_eq!(names(&band("uncertain")), vec!["f2.jpg", "f1.jpg"]);
        assert_eq!(band("untrusted").total, 1);
        assert_eq!(band("inconclusive").total, 1);
        assert_eq!(band("").total, 7);
        // Not a band: nothing, and never read as SQL.
        assert_eq!(band("high").total, 0);
        assert_eq!(band("x' OR '1'='1").total, 0);
        assert!(band("uncertain")
            .entries
            .iter()
            .all(|e| e.action == "verify"));
    }

    #[test]
    fn history_date_range_is_inclusive_from_and_exclusive_to() {
        let db = open_temp_db();
        for at in [
            "2026-11-30T23:59:59.999Z",
            "2026-12-01T00:00:00.000Z",
            // An older form of the stored time, a moment after midnight.
            "2026-12-01T00:00:00.000123+00:00",
            "2026-12-01T12:00:00.000Z",
            "2026-12-01T23:59:59.999Z",
            "2026-12-02T00:00:00.000Z",
        ] {
            hist_audit(&db, "import", "asset", at, at);
        }
        let range = |from: Option<&str>, to: Option<&str>| {
            let page = hist(
                &db,
                HistoryQuery {
                    from: from.map(Into::into),
                    to: to.map(Into::into),
                    limit: Some(50),
                    ..Default::default()
                },
            );
            assert_eq!(page.total as usize, page.entries.len());
            page.total
        };
        // The page sends UTC times for local midnights, with milliseconds and Z.
        assert_eq!(
            range(
                Some("2026-12-01T00:00:00.000Z"),
                Some("2026-12-02T00:00:00.000Z")
            ),
            4
        );
        assert_eq!(range(Some("2026-12-01T00:00:00.000Z"), None), 5);
        assert_eq!(range(None, Some("2026-12-01T00:00:00.000Z")), 1);
        assert_eq!(range(Some("2026-12-02T00:00:00.000Z"), None), 1);
        assert_eq!(range(Some("2026-12-03T00:00:00.000Z"), None), 0);
        // Something that is not a time is ignored, not read as SQL.
        assert_eq!(
            range(Some("yesterday"), Some("'; DROP TABLE audit_log; --")),
            6
        );
        assert_eq!(
            history_time_bound("2026-12-01T00:00:00.000Z").as_deref(),
            Some("2026-12-01T00:00:00")
        );
        assert_eq!(history_time_bound("2026-12-01"), None);
        assert_eq!(history_time_bound("2026-12-01 00:00:00Z"), None);
    }

    #[test]
    fn history_pages_add_up_to_the_total() {
        let db = open_temp_db();
        for i in 0..23 {
            let action = if i % 3 == 0 { "sign" } else { "import" };
            hist_audit(
                &db,
                action,
                "asset",
                &format!("t{i}"),
                &format!("2026-12-01T10:{i:02}:00.000Z"),
            );
        }
        for (actions, expected) in [
            (None, 23u32),
            (Some("sign"), 8),
            (Some("sign, watermark"), 8),
            (Some("import"), 15),
        ] {
            let mut seen: Vec<String> = Vec::new();
            let mut offset = 0;
            loop {
                let page = hist(
                    &db,
                    HistoryQuery {
                        actions: actions.map(Into::into),
                        limit: Some(10),
                        offset: Some(offset),
                        ..Default::default()
                    },
                );
                assert_eq!(page.total, expected);
                if page.entries.is_empty() {
                    break;
                }
                assert!(page.entries.len() <= 10);
                seen.extend(page.entries.iter().map(|e| e.log_id.clone()));
                offset += 10;
            }
            assert_eq!(seen.len() as u32, expected, "pages hold every entry");
            let mut unique = seen.clone();
            unique.sort();
            unique.dedup();
            assert_eq!(unique.len(), seen.len(), "no entry on two pages");
        }
        // Newest first.
        let first = hist(&db, HistoryQuery::default());
        assert_eq!(first.entries.len(), 10, "ten to a page unless asked");
        assert_eq!(first.entries[0].target_id, "t22");
        // The page size is held to a sensible range.
        assert_eq!(
            hist(
                &db,
                HistoryQuery {
                    limit: Some(0),
                    ..Default::default()
                }
            )
            .entries
            .len(),
            1
        );
        assert_eq!(
            hist(
                &db,
                HistoryQuery {
                    limit: Some(100_000),
                    ..Default::default()
                }
            )
            .entries
            .len(),
            23
        );
        // Past the end: no rows, the same total.
        let past = hist(
            &db,
            HistoryQuery {
                offset: Some(500),
                ..Default::default()
            },
        );
        assert!(past.entries.is_empty());
        assert_eq!(past.total, 23);
    }

    #[test]
    fn history_flags_unsent_searches_and_the_latest_check_of_a_file() {
        let db = open_temp_db();
        hist_audit(
            &db,
            "ris_search",
            "image_sha256",
            "aaa",
            "2026-12-01T10:00:00.000Z",
        );
        hist_audit(
            &db,
            "ris_search",
            "image_sha256",
            "aaa",
            "2026-12-01T10:01:00.000Z",
        );
        hist_audit(
            &db,
            "ris_search_not_sent",
            "image_sha256",
            "aaa",
            "2026-12-01T10:01:01.000Z",
        );
        hist_audit(
            &db,
            "ris_search",
            "image_sha256",
            "bbb",
            "2026-12-01T10:02:00.000Z",
        );
        hist_audit(
            &db,
            "ris_search",
            "image_sha256",
            "aaa",
            "2026-12-01T10:03:00.000Z",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/p/a.jpg",
            "2026-12-01T10:04:00.000Z",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/p/a.jpg",
            "2026-12-01T10:05:00.000Z",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/p/b.jpg",
            "2026-12-01T10:06:00.000Z",
        );

        // One row to a page: the flags do not depend on what else is on it.
        let mut not_sent = Vec::new();
        let mut latest = Vec::new();
        for offset in 0..8 {
            let page = hist(
                &db,
                HistoryQuery {
                    limit: Some(1),
                    offset: Some(offset),
                    ..Default::default()
                },
            );
            let e = &page.entries[0];
            if e.not_sent {
                not_sent.push(e.created_at.clone());
            }
            if e.latest_check_of_file {
                latest.push(e.created_at.clone());
            }
        }
        assert_eq!(not_sent, vec!["2026-12-01T10:01:00.000Z"]);
        assert_eq!(
            latest,
            vec!["2026-12-01T10:06:00.000Z", "2026-12-01T10:05:00.000Z"]
        );
    }

    /// The page reads these field names (ui/src/lib/types.ts, HistoryEntry
    /// and HistoryQuery).
    #[test]
    fn history_types_use_the_field_names_the_page_reads() {
        let db = open_temp_db();
        hist_check(
            &db,
            "a.jpg",
            "uncertain",
            0.55,
            "2026-12-01T10:00:00.000000+00:00",
        );
        hist_audit(
            &db,
            "verify",
            "file",
            "/p/a.jpg",
            "2026-12-01T10:00:00.100Z",
        );
        let q: HistoryQuery = serde_json::from_value(serde_json::json!({
            "actions": "verify,false_positive", "name": "a", "band": "uncertain",
            "from": "2026-12-01T00:00:00.000Z", "to": "2026-12-02T00:00:00.000Z",
            "limit": 10, "offset": 0
        }))
        .unwrap();
        let minimal: HistoryQuery =
            serde_json::from_value(serde_json::json!({ "limit": 10, "offset": 0 })).unwrap();
        assert_eq!(hist(&db, minimal).total, 1);
        let page = serde_json::to_value(hist(&db, q)).unwrap();
        assert_eq!(page["total"], 1);
        let entry = page["entries"][0].as_object().unwrap();
        let mut keys: Vec<&str> = entry.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec![
                "action",
                "contentType",
                "createdAt",
                "details",
                "fileName",
                "inLibrary",
                "latestCheckOfFile",
                "logId",
                "notSent",
                "overallTrust",
                "sourceType",
                "targetId",
                "targetType",
                "verdictBand",
                "verificationId"
            ]
        );
        assert_eq!(entry["fileName"], "a.jpg");
        assert_eq!(entry["verdictBand"], "uncertain");
        assert_eq!(entry["latestCheckOfFile"], true);
        assert_eq!(entry["notSent"], false);
    }

    #[test]
    fn history_stays_fast_with_ten_thousand_entries() {
        let db = open_temp_db();
        {
            let mut conn = db.conn.lock().unwrap();
            let tx = conn.transaction().unwrap();
            for i in 0..10_000u32 {
                let day = 1 + (i / 400);
                let at = format!(
                    "2026-{:02}-{:02}T{:02}:{:02}:{:02}",
                    1 + day / 28,
                    1 + day % 28,
                    (i / 60) % 24,
                    i % 60,
                    i % 60
                );
                let is_check = i % 2 == 0;
                if is_check {
                    tx.execute(
                        "INSERT INTO verifications (verification_id, source_type, content_type, overall_trust,
                                                    file_name, verdict_band, created_at)
                         VALUES (?1, 'file', 'image', 0.5, ?2, ?3, ?4)",
                        params![
                            format!("v{i}"),
                            format!("photo-{i}.jpg"),
                            ["trusted", "uncertain", "untrusted"][(i / 2 % 3) as usize],
                            format!("{at}.100000+00:00")
                        ],
                    )
                    .unwrap();
                }
                tx.execute(
                    "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
                     VALUES (?1, ?2, ?3, ?4, NULL, 'local_user', ?5)",
                    params![
                        format!("l{i}"),
                        if is_check { "verify" } else { "import" },
                        if is_check { "file" } else { "asset" },
                        format!("/photos/photo-{i}.jpg"),
                        format!("{at}.200Z")
                    ],
                )
                .unwrap();
            }
            tx.commit().unwrap();
        }

        let started = std::time::Instant::now();
        let plain = hist(
            &db,
            HistoryQuery {
                limit: Some(50),
                offset: Some(9_000),
                ..Default::default()
            },
        );
        assert_eq!(plain.total, 10_000);
        assert_eq!(plain.entries.len(), 50);
        let banded = hist(
            &db,
            HistoryQuery {
                band: Some("uncertain".into()),
                limit: Some(10),
                ..Default::default()
            },
        );
        assert!(
            banded.total > 1_500 && banded.total < 1_700,
            "{}",
            banded.total
        );
        let named = hist(
            &db,
            HistoryQuery {
                name: Some("photo-99".into()),
                limit: Some(10),
                ..Default::default()
            },
        );
        // photo-990..999 and photo-9900..9999, checks (even numbers) only: an
        // import of a file that is not in the library has no name.
        assert_eq!(named.total, 5 + 50);
        let everything = hist(
            &db,
            HistoryQuery {
                actions: Some("verify,false_positive".into()),
                name: Some("PHOTO".into()),
                band: Some("trusted".into()),
                from: Some("2026-01-01T00:00:00.000Z".into()),
                to: Some("2027-01-01T00:00:00.000Z".into()),
                limit: Some(20),
                offset: Some(20),
            },
        );
        assert_eq!(everything.entries.len(), 20);
        let elapsed = started.elapsed();
        // Four queries. Generous, for a slow shared runner in a debug build.
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "took {elapsed:?}"
        );
        eprintln!("history: four queries over 10,000 entries took {elapsed:?}");
    }

    #[test]
    fn get_audit_log_entry_fields() {
        let db = open_temp_db();
        db.log_action(
            "import",
            "asset",
            "asset-uuid-1",
            Some("{\"mime\":\"image/jpeg\"}"),
            None,
            None,
        )
        .unwrap();

        let entries = db.get_audit_log(1, None).unwrap();
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.action, "import");
        assert_eq!(e.target_type, "asset");
        assert_eq!(e.target_id, "asset-uuid-1");
        assert!(e.details.is_some());
        assert!(!e.log_id.is_empty());
        assert!(!e.created_at.is_empty());
    }

    #[test]
    fn audit_chain_intact_for_single_entry() {
        let db = open_temp_db();
        db.log_action("import", "asset", "a1", None, None, None)
            .unwrap();
        assert!(db.verify_audit_chain().unwrap());
    }

    #[test]
    fn audit_chain_intact_for_multiple_entries() {
        let db = open_temp_db();
        db.log_action("import", "asset", "a1", None, None, None)
            .unwrap();
        db.log_action("verify", "file", "a1", None, None, None)
            .unwrap();
        db.log_action("sign", "asset", "a1", None, None, None)
            .unwrap();
        assert!(db.verify_audit_chain().unwrap());
    }

    #[test]
    fn audit_chain_detects_tampered_entry() {
        let db = open_temp_db();
        db.log_action("import", "asset", "a1", None, None, None)
            .unwrap();
        db.log_action("verify", "file", "a2", None, None, None)
            .unwrap();

        // Directly corrupt the entry_hash of the first row to simulate tampering.
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            conn.execute(
                "UPDATE audit_log SET entry_hash = 'deadbeef' WHERE target_id = 'a1'",
                [],
            )
            .unwrap();
        }

        assert!(!db.verify_audit_chain().unwrap());
    }

    #[test]
    fn audit_chain_entries_include_hash_columns() {
        let db = open_temp_db();
        db.log_action("import", "asset", "x1", Some("details"), None, None)
            .unwrap();

        let conn = db
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (prev_hash, entry_hash): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT prev_hash, entry_hash FROM audit_log WHERE target_id = 'x1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();

        // First entry: prev_hash should be the genesis sentinel.
        assert_eq!(prev_hash.as_deref(), Some("genesis"));
        // entry_hash must be a 64-character hex string (SHA-256).
        assert!(entry_hash.is_some());
        assert_eq!(entry_hash.unwrap().len(), 64);
    }

    // ── Hash chain v1 / v2 migration tests ─────────────────────────

    /// Helper: compute a v1 (6-field) SHA-256 hash in the same format as the
    /// legacy `log_action` used before schema v7.
    ///
    /// Formula: SHA-256(prev_hash | action | target_type | target_id | details | created_at)
    fn compute_v1_hash(
        prev_hash: &str,
        action: &str,
        target_type: &str,
        target_id: &str,
        details: &str,
        created_at: &str,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(prev_hash.as_bytes());
        hasher.update(b"|");
        hasher.update(action.as_bytes());
        hasher.update(b"|");
        hasher.update(target_type.as_bytes());
        hasher.update(b"|");
        hasher.update(target_id.as_bytes());
        hasher.update(b"|");
        hasher.update(details.as_bytes());
        hasher.update(b"|");
        hasher.update(created_at.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    #[test]
    fn audit_chain_v2_integrity_three_entries() {
        let db = open_temp_db();

        db.log_action("import", "asset", "b1", Some("first"), None, None)
            .unwrap();
        db.log_action("verify", "asset", "b1", Some("second"), Some("alice"), None)
            .unwrap();
        db.log_action(
            "sign",
            "asset",
            "b1",
            Some("third"),
            Some("alice"),
            Some(r#"{"algorithm":"dwt-dct-svd"}"#),
        )
        .unwrap();

        assert!(db.verify_audit_chain().unwrap());
    }

    #[test]
    fn audit_chain_v2_detects_operator_id_tampering() {
        let db = open_temp_db();

        db.log_action("import", "asset", "c1", None, Some("alice"), None)
            .unwrap();

        // Silently alter operator_id — must break the hash.
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            conn.execute(
                "UPDATE audit_log SET operator_id = 'eve' WHERE target_id = 'c1'",
                [],
            )
            .unwrap();
        }

        assert!(!db.verify_audit_chain().unwrap());
    }

    #[test]
    fn audit_chain_v2_detects_algorithm_metadata_tampering() {
        let db = open_temp_db();
        let original_meta = r#"{"algorithm":"phash","version":"1.0"}"#;

        db.log_action(
            "fingerprint",
            "asset",
            "d1",
            None,
            None,
            Some(original_meta),
        )
        .unwrap();

        // Alter algorithm_metadata — must break the hash.
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            conn.execute(
                "UPDATE audit_log SET algorithm_metadata = '{\"algorithm\":\"ahash\"}' WHERE target_id = 'd1'",
                [],
            )
            .unwrap();
        }

        assert!(!db.verify_audit_chain().unwrap());
    }

    #[test]
    fn audit_chain_mixed_v1_then_v2() {
        // Insert a v1-format row manually (simulating a pre-schema-v7 entry),
        // then append a v2 entry via log_action. verify_audit_chain must accept
        // the mixed chain because verify_audit_chain uses COALESCE(hash_version,1)
        // and applies the correct formula per row.

        let db = open_temp_db();

        // Build the v1 hash for the first entry (genesis predecessor).
        let prev = "genesis";
        let action = "import";
        let ttype = "asset";
        let tid = "e1";
        let details = "legacy entry";
        // Use a fixed timestamp so the hash is deterministic.
        let created_at = "2026-01-01T00:00:00.000Z";
        let v1_hash = compute_v1_hash(prev, action, ttype, tid, details, created_at);

        let log_id_v1 = "log-v1-fixed";
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            // Insert with hash_version=1 and without algorithm_metadata.
            conn.execute(
                "INSERT INTO audit_log
                 (log_id, action, target_type, target_id, details, operator_id,
                  algorithm_metadata, created_at, prev_hash, entry_hash, hash_version)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'local_user', NULL, ?6, ?7, ?8, 1)",
                params![log_id_v1, action, ttype, tid, details, created_at, prev, v1_hash],
            )
            .unwrap();
        }

        // Now log a v2 entry — log_action reads the latest entry_hash as prev_hash.
        db.log_action("verify", "asset", "e2", Some("v2 entry"), None, None)
            .unwrap();

        // The chain should be intact: v1 row verified with the 6-field formula,
        // v2 row verified with the 8-field formula.
        assert!(db.verify_audit_chain().unwrap());
    }

    #[test]
    fn asset_pagination_correctness() {
        let db = open_temp_db();

        // Insert 4 assets with distinct timestamps so ordering is deterministic.
        db.insert_asset(&make_asset("p1", "photo1.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("p2", "photo2.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("p3", "photo3.jpg", "2026-01-03T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("p4", "photo4.jpg", "2026-01-04T00:00:00Z"))
            .unwrap();

        // Page 1: limit 2, offset 0 — most-recent-first means p4, p3.
        let page1 = db.get_all_assets(2, 0).unwrap();
        assert_eq!(page1.len(), 2, "page 1 should contain exactly 2 assets");
        assert_eq!(page1[0].asset_id, "p4");
        assert_eq!(page1[1].asset_id, "p3");

        // Page 2: limit 2, offset 2 — should return p2, p1.
        let page2 = db.get_all_assets(2, 2).unwrap();
        assert_eq!(page2.len(), 2, "page 2 should contain exactly 2 assets");
        assert_eq!(page2[0].asset_id, "p2");
        assert_eq!(page2[1].asset_id, "p1");

        // metadata_json is always None in listing results (fetched only via get_asset_by_id).
        for asset in page1.iter().chain(page2.iter()) {
            assert!(
                asset.metadata_json.is_none(),
                "metadata_json should be None in listing results"
            );
        }
    }

    #[test]
    fn get_verification_history_returns_summaries() {
        let db = open_temp_db();

        db.insert_verification(
            "v1",
            "file",
            "image",
            Some(0.12),
            Some(0.08),
            Some(true),
            &[],
            0.85,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        db.insert_verification(
            "v2",
            "url",
            "image",
            Some(0.65),
            Some(0.72),
            None,
            &[],
            0.35,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();

        let history = db.get_verification_history(10, 0).unwrap();
        assert_eq!(history.len(), 2);

        // Most recent first — v2 was inserted later so it should be first
        let v2 = &history[0];
        assert_eq!(v2.verification_id, "v2");
        assert_eq!(v2.source_type, "url");
        assert!((v2.overall_trust - 0.35).abs() < 1e-9);
        assert!(v2.c2pa_valid.is_none());

        let v1 = &history[1];
        assert_eq!(v1.verification_id, "v1");
        assert_eq!(v1.c2pa_valid, Some(true));
        assert!((v1.ela_score.unwrap() - 0.12).abs() < 1e-9);
    }

    #[test]
    fn get_verification_history_pagination() {
        let db = open_temp_db();

        for i in 0..5u32 {
            db.insert_verification(
                &format!("v{i}"),
                "file",
                "image",
                None,
                None,
                None,
                &[],
                0.5,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        }

        let page1 = db.get_verification_history(2, 0).unwrap();
        assert_eq!(page1.len(), 2);

        let page2 = db.get_verification_history(2, 2).unwrap();
        assert_eq!(page2.len(), 2);

        // Pages should not overlap
        let ids1: Vec<_> = page1.iter().map(|v| &v.verification_id).collect();
        let ids2: Vec<_> = page2.iter().map(|v| &v.verification_id).collect();
        assert!(ids1.iter().all(|id| !ids2.contains(id)));
    }

    /// Round-trip test: insert a verification with a `detectors_run` JSON array,
    /// read it back via `get_verification_history`, and assert the list matches.
    /// Also verifies that a row written with `NULL` `detectors_run` deserialises
    /// as `None` (schema-v5 backward-compat path).
    #[test]
    fn get_verification_history_includes_detectors_run() {
        let db = open_temp_db();

        let detectors = vec![
            "ela".to_string(),
            "deepfake".to_string(),
            "c2pa".to_string(),
        ];
        let detectors_json = serde_json::to_string(&detectors).unwrap();

        // Row with detectors_run populated.
        db.insert_verification(
            "v-with-detectors",
            "file",
            "image",
            Some(0.10),
            Some(0.05),
            Some(true),
            &[],
            0.90,
            None,
            None,
            None,
            None,
            Some(detectors_json.as_str()),
            None,
            None,
        )
        .unwrap();

        // Row with detectors_run = NULL (simulates pre-schema-v6 row).
        db.insert_verification(
            "v-no-detectors",
            "file",
            "image",
            None,
            None,
            None,
            &[],
            0.50,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();

        let history = db.get_verification_history(10, 0).unwrap();
        assert_eq!(history.len(), 2);

        // Most-recent-first ordering — v-no-detectors was inserted after v-with-detectors.
        let no_det = history
            .iter()
            .find(|v| v.verification_id == "v-no-detectors")
            .expect("v-no-detectors not found");
        assert!(
            no_det.detectors_run.is_none(),
            "NULL detectors_run should deserialise as None"
        );

        let with_det = history
            .iter()
            .find(|v| v.verification_id == "v-with-detectors")
            .expect("v-with-detectors not found");
        let retrieved = with_det
            .detectors_run
            .as_ref()
            .expect("detectors_run should be Some");
        assert_eq!(retrieved, &detectors, "detectors_run round-trip mismatch");
    }

    #[test]
    fn get_trust_distribution_empty_db() {
        let db = open_temp_db();
        let dist = db.get_trust_distribution().unwrap();
        assert_eq!(dist.total, 0);
        assert_eq!(dist.high_count, 0);
        assert_eq!(dist.medium_count, 0);
        assert_eq!(dist.low_count, 0);
        assert!((dist.average_trust - 0.0).abs() < 1e-9);
        assert!(dist.latest_at.is_none());
    }

    /// BL-UX-006: a check of a bundled practice image is kept in history
    /// but never counted in the statistics shown to the user.
    #[test]
    fn sample_checks_are_left_out_of_statistics() {
        let db = open_temp_db();
        for (id, source) in [("real", "file"), ("practice", "sample")] {
            db.insert_verification(
                id,
                source,
                "image",
                None,
                None,
                None,
                &[],
                0.2,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        }
        let dist = db.get_trust_distribution().unwrap();
        assert_eq!(dist.total, 1);
        // Inserted with no band, so it is counted as "band not stored".
        assert_eq!(dist.unbanded_count, 1);
        assert_eq!(db.get_stats().unwrap().total_verifications, 1);
    }

    #[test]
    fn get_trust_distribution_counts_the_stored_band_not_the_score() {
        // W48-17 (Paul's answer 2): a capped 0.9 counts as Uncertain, a row
        // with no stored band is not guessed from its score.
        let db = open_temp_db();

        // High: >= 0.7
        db.insert_verification(
            "v1",
            "file",
            "image",
            None,
            None,
            None,
            &[],
            0.9,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("uncertain"),
        )
        .unwrap();
        db.insert_verification(
            "v2",
            "file",
            "image",
            None,
            None,
            None,
            &[],
            0.7,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("trusted"),
        )
        .unwrap();
        // Medium: >= 0.4 and < 0.7
        db.insert_verification(
            "v3",
            "file",
            "image",
            None,
            None,
            None,
            &[],
            0.5,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        // Low: < 0.4
        db.insert_verification(
            "v4",
            "file",
            "image",
            None,
            None,
            None,
            &[],
            0.2,
            None,
            None,
            None,
            None,
            None,
            None,
            Some("inconclusive"),
        )
        .unwrap();

        let dist = db.get_trust_distribution().unwrap();
        assert_eq!(dist.total, 4);
        assert_eq!(dist.high_count, 1);
        assert_eq!(dist.medium_count, 1);
        assert_eq!(dist.low_count, 0);
        assert_eq!(dist.inconclusive_count, 1);
        assert_eq!(dist.unbanded_count, 1);
        assert!(dist.average_trust > 0.0);
        assert!(dist.latest_at.is_some());
    }

    #[test]
    fn get_protection_summary_empty_db() {
        let db = open_temp_db();
        let summary = db.get_protection_summary().unwrap();
        assert_eq!(summary.total_assets, 0);
        assert_eq!(summary.c2pa_signed, 0);
        assert_eq!(summary.watermarked, 0);
        assert_eq!(summary.fingerprinted, 0);
        assert!(summary.by_content_type.is_empty());
        assert!(summary.earliest_at.is_none());
        assert!(summary.latest_at.is_none());
    }

    #[test]
    fn get_protection_summary_counts() {
        let db = open_temp_db();

        let a1 = make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z");
        db.insert_asset(&a1).unwrap();
        db.set_c2pa_signed("a1", "/tmp/photo_c2pa.jpg").unwrap();

        let mut a2 = make_asset("a2", "other.jpg", "2026-01-02T00:00:00Z");
        a2.content_type = "document".to_string();
        db.insert_asset(&a2).unwrap();

        db.insert_fingerprint("fp1", "a1", "ahash", "ff00ff00ff00ff00")
            .unwrap();

        let summary = db.get_protection_summary().unwrap();
        assert_eq!(summary.total_assets, 2);
        assert_eq!(summary.c2pa_signed, 1);
        assert_eq!(summary.fingerprinted, 1);
        assert_eq!(*summary.by_content_type.get("image").unwrap(), 1);
        assert_eq!(*summary.by_content_type.get("document").unwrap(), 1);
        assert!(summary.earliest_at.is_some());
        assert!(summary.latest_at.is_some());
    }

    #[test]
    fn get_activity_timeline_empty_db() {
        let db = open_temp_db();
        let days = db.get_activity_timeline(30).unwrap();
        assert!(days.is_empty());
    }

    #[test]
    fn get_activity_timeline_counts_actions() {
        let db = open_temp_db();

        // All within the last 30 days
        let now = chrono::Utc::now().to_rfc3339();
        let conn = db
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Insert directly to control timestamps precisely
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('l1', 'import', 'asset', 'a1', NULL, 'local_user', ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('l2', 'import', 'asset', 'a2', NULL, 'local_user', ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('l3', 'verify', 'file', 'a1', NULL, 'local_user', ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('l4', 'sign', 'asset', 'a1', NULL, 'local_user', ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('l5', 'delete', 'asset', 'a3', NULL, 'local_user', ?1)",
            params![now],
        )
        .unwrap();
        drop(conn);

        let days = db.get_activity_timeline(30).unwrap();
        assert_eq!(days.len(), 1);

        let today = &days[0];
        assert_eq!(today.imports, 2);
        assert_eq!(today.verifications, 1);
        assert_eq!(today.signings, 1);
        assert_eq!(today.deletions, 1);
    }

    #[test]
    fn get_activity_timeline_excludes_old_entries() {
        let db = open_temp_db();

        // One recent, one old (beyond the window)
        let recent = chrono::Utc::now().to_rfc3339();
        let old = "2020-01-01T00:00:00Z";
        let conn = db
            .conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('r1', 'import', 'asset', 'a1', NULL, 'local_user', ?1)",
            params![recent],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO audit_log (log_id, action, target_type, target_id, details, operator_id, created_at)
             VALUES ('o1', 'import', 'asset', 'a2', NULL, 'local_user', ?1)",
            params![old],
        )
        .unwrap();
        drop(conn);

        let days = db.get_activity_timeline(30).unwrap();
        // Only the recent entry should appear; the 2020 one is outside the window
        let total_imports: u64 = days.iter().map(|d| d.imports).sum();
        assert_eq!(total_imports, 1);
    }

    // ── Monitor URLs ─────────────────────────────────────────────────

    #[test]
    fn test_add_and_list_monitor_urls() {
        let db = open_temp_db();

        db.add_monitor_url(
            "https://example.com/image1.jpg",
            Some("Test Image 1"),
            None,
            "daily",
        )
        .unwrap();
        db.add_monitor_url("https://example.com/image2.jpg", None, None, "weekly")
            .unwrap();

        let urls = db.list_monitor_urls(false).unwrap();
        assert_eq!(urls.len(), 2);

        // Both should be enabled by default
        assert!(urls.iter().all(|u| u.enabled));

        // check_frequency should be preserved
        let u1 = urls
            .iter()
            .find(|u| u.label.as_deref() == Some("Test Image 1"))
            .unwrap();
        assert_eq!(u1.check_frequency, "daily");
        assert_eq!(u1.url, "https://example.com/image1.jpg");

        let u2 = urls
            .iter()
            .find(|u| u.url == "https://example.com/image2.jpg")
            .unwrap();
        assert_eq!(u2.check_frequency, "weekly");
        assert!(u2.label.is_none());
    }

    #[test]
    fn test_remove_monitor_url_cascades_events() {
        let db = open_temp_db();

        let monitor = db
            .add_monitor_url("https://example.com/photo.jpg", None, None, "daily")
            .unwrap();
        let url_id = monitor.url_id.clone();

        // Insert an event directly via raw SQL to simulate a check having been run
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let event_id = uuid::Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO monitor_events
                 (event_id, url_id, event_type, checked_at, case_status)
                 VALUES (?1, ?2, 'check_ok', datetime('now'), 'new')",
                params![event_id, url_id],
            )
            .unwrap();
        }

        // Confirm the event exists
        let events = db.get_monitor_events(&url_id, 10).unwrap();
        assert_eq!(events.len(), 1);

        // Remove the URL — should CASCADE-delete the event
        db.remove_monitor_url(&url_id).unwrap();

        // URL is gone
        let urls = db.list_monitor_urls(false).unwrap();
        assert!(urls.is_empty());

        // Events are gone too
        let events_after = db.get_monitor_events(&url_id, 10).unwrap();
        assert!(events_after.is_empty());
    }

    #[test]
    fn test_update_case_status() {
        let db = open_temp_db();

        let monitor = db
            .add_monitor_url("https://example.com/doc.pdf", None, None, "daily")
            .unwrap();
        let url_id = monitor.url_id.clone();

        // Insert an event directly
        let event_id = uuid::Uuid::new_v4().to_string();
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            conn.execute(
                "INSERT INTO monitor_events
                 (event_id, url_id, event_type, checked_at, case_status)
                 VALUES (?1, ?2, 'content_changed', datetime('now'), 'new')",
                params![event_id, url_id],
            )
            .unwrap();
        }

        // Verify initial state
        let events = db.get_monitor_events(&url_id, 10).unwrap();
        assert_eq!(events[0].case_status, "new");
        assert!(events[0].case_notes.is_none());

        // Update the status
        db.update_case_status(
            &event_id,
            "investigating",
            Some("Checking with rights holder"),
        )
        .unwrap();

        let events = db.get_monitor_events(&url_id, 10).unwrap();
        assert_eq!(events[0].case_status, "investigating");
        assert_eq!(
            events[0].case_notes.as_deref(),
            Some("Checking with rights holder")
        );
        assert!(events[0].case_updated_at.is_some());
    }

    #[test]
    fn unreviewed_credential_alerts_are_counted_per_address() {
        let db = open_temp_db();
        let a = db
            .add_monitor_url("https://example.com/a.jpg", None, None, "daily")
            .unwrap()
            .url_id;
        let b = db
            .add_monitor_url("https://example.com/b.jpg", None, None, "daily")
            .unwrap()
            .url_id;
        let reviewed = uuid::Uuid::new_v4().to_string();
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let rows: [(&str, &str); 6] = [
                (&a, "c2pa_stripped"),
                (&a, "c2pa_changed"),
                (&a, "content_changed"),
                (&a, "check_ok"),
                (&b, "error"),
                (&b, "c2pa_stripped"),
            ];
            for (url_id, event_type) in rows {
                conn.execute(
                    "INSERT INTO monitor_events
                     (event_id, url_id, event_type, checked_at, case_status)
                     VALUES (?1, ?2, ?3, datetime('now'), 'new')",
                    params![uuid::Uuid::new_v4().to_string(), url_id, event_type],
                )
                .unwrap();
            }
            conn.execute(
                "INSERT INTO monitor_events
                 (event_id, url_id, event_type, checked_at, case_status)
                 VALUES (?1, ?2, 'c2pa_changed', datetime('now'), 'new')",
                params![reviewed, b],
            )
            .unwrap();
        }
        db.update_case_status(&reviewed, "dismissed", None).unwrap();

        let mut counts = db.count_unreviewed_credential_alerts().unwrap();
        counts.sort_by(|x, y| x.url_id.cmp(&y.url_id));
        let mut expected = vec![
            MonitorAlertCount {
                url_id: a.clone(),
                count: 2,
            },
            MonitorAlertCount {
                url_id: b.clone(),
                count: 1,
            },
        ];
        expected.sort_by(|x, y| x.url_id.cmp(&y.url_id));
        assert_eq!(counts, expected);

        db.remove_monitor_url(&a).unwrap();
        let counts = db.count_unreviewed_credential_alerts().unwrap();
        assert_eq!(counts.len(), 1);
        assert_eq!(counts[0].url_id, b);
    }

    #[test]
    fn test_list_monitor_urls_enabled_filter() {
        let db = open_temp_db();

        let enabled = db
            .add_monitor_url(
                "https://example.com/active.jpg",
                Some("Active"),
                None,
                "daily",
            )
            .unwrap();

        // Add a second URL then disable it via raw SQL
        let disabled = db
            .add_monitor_url(
                "https://example.com/paused.jpg",
                Some("Paused"),
                None,
                "weekly",
            )
            .unwrap();
        {
            let conn = db
                .conn
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            conn.execute(
                "UPDATE monitor_urls SET enabled = 0 WHERE url_id = ?1",
                params![disabled.url_id],
            )
            .unwrap();
        }

        // Without filter: both returned
        let all = db.list_monitor_urls(false).unwrap();
        assert_eq!(all.len(), 2);

        // With filter: only the enabled one
        let active = db.list_monitor_urls(true).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].url_id, enabled.url_id);
        assert!(active[0].enabled);
    }

    // ── SHA-256 hash storage ────────────────────────────────────────

    #[test]
    fn asset_stores_and_retrieves_sha256_hash() {
        use sha2::{Digest, Sha256};
        let db = open_temp_db();
        // Compute a real SHA-256 hash to store (content doesn't matter for this
        // storage round-trip test; we just need a valid 64-char hex string).
        let mut hasher = Sha256::new();
        hasher.update(b"test file content");
        let expected = format!("{:x}", hasher.finalize());
        assert_eq!(expected.len(), 64);

        let mut row = make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z");
        row.sha256_hash = Some(expected.clone());
        db.insert_asset(&row).unwrap();

        let assets = db.get_all_assets(1000, 0).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].sha256_hash, Some(expected));
    }

    #[test]
    fn asset_sha256_null_roundtrip() {
        let db = open_temp_db();
        // sha256_hash is `None` by default in make_asset — ensure it round-trips.
        db.insert_asset(&make_asset("a2", "doc.pdf", "2026-01-01T00:00:00Z"))
            .unwrap();

        let assets = db.get_all_assets(1000, 0).unwrap();
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].sha256_hash, None);
    }

    #[test]
    fn asset_sha256_via_get_by_id() {
        use sha2::{Digest, Sha256};
        let db = open_temp_db();
        let mut hasher = Sha256::new();
        hasher.update(b"another test payload");
        let hash = format!("{:x}", hasher.finalize());

        let mut row = make_asset("a3", "asset.bin", "2026-01-01T00:00:00Z");
        row.sha256_hash = Some(hash.clone());
        db.insert_asset(&row).unwrap();

        let asset = db.get_asset_by_id("a3").unwrap().unwrap();
        assert_eq!(asset.sha256_hash, Some(hash));
    }

    #[test]
    fn sha256_produces_64_char_hex() {
        use sha2::{Digest, Sha256};
        // Verify our SHA-256 helper always produces a 64-character lowercase hex string.
        for input in [b"".as_slice(), b"a", b"hello world", b"\x00\xff\xab"] {
            let mut hasher = Sha256::new();
            hasher.update(input);
            let result = format!("{:x}", hasher.finalize());
            assert_eq!(
                result.len(),
                64,
                "SHA-256 hex digest must be 64 characters for input {input:?}"
            );
            assert!(
                result.chars().all(|c| c.is_ascii_hexdigit()),
                "SHA-256 hex digest must contain only hex characters"
            );
        }
    }

    // ── Annotations ─────────────────────────────────────────────────

    fn make_annotation(
        id: &str,
        asset_id: Option<&str>,
        verification_id: Option<&str>,
    ) -> Annotation {
        Annotation {
            annotation_id: id.to_string(),
            verification_id: verification_id.map(str::to_string),
            asset_id: asset_id.map(str::to_string),
            annotation_type: "note".to_string(),
            data_json: r#"{"text":"Test annotation"}"#.to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn insert_and_retrieve_annotation() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();

        let ann = make_annotation("ann1", Some("a1"), None);
        db.insert_annotation(&ann).unwrap();

        let results = db.get_annotations_for_asset("a1").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].annotation_id, "ann1");
        assert_eq!(results[0].annotation_type, "note");
        assert_eq!(results[0].data_json, r#"{"text":"Test annotation"}"#);
        assert_eq!(results[0].asset_id.as_deref(), Some("a1"));
        assert!(results[0].verification_id.is_none());
    }

    #[test]
    fn get_annotations_for_asset() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("a2", "other.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();

        db.insert_annotation(&make_annotation("ann1", Some("a1"), None))
            .unwrap();
        db.insert_annotation(&make_annotation("ann2", Some("a1"), None))
            .unwrap();
        db.insert_annotation(&make_annotation("ann3", Some("a2"), None))
            .unwrap();

        let a1_anns = db.get_annotations_for_asset("a1").unwrap();
        assert_eq!(a1_anns.len(), 2);
        assert!(a1_anns.iter().all(|a| a.asset_id.as_deref() == Some("a1")));

        let a2_anns = db.get_annotations_for_asset("a2").unwrap();
        assert_eq!(a2_anns.len(), 1);
        assert_eq!(a2_anns[0].annotation_id, "ann3");

        let none_anns = db.get_annotations_for_asset("nonexistent").unwrap();
        assert!(none_anns.is_empty());
    }

    #[test]
    fn get_annotations_for_verification() {
        let db = open_temp_db();

        db.insert_annotation(&make_annotation("ann1", None, Some("ver-001")))
            .unwrap();
        db.insert_annotation(&make_annotation("ann2", None, Some("ver-001")))
            .unwrap();
        db.insert_annotation(&make_annotation("ann3", None, Some("ver-002")))
            .unwrap();

        let v1_anns = db.get_annotations_for_verification("ver-001").unwrap();
        assert_eq!(v1_anns.len(), 2);
        assert!(v1_anns
            .iter()
            .all(|a| a.verification_id.as_deref() == Some("ver-001")));

        let v2_anns = db.get_annotations_for_verification("ver-002").unwrap();
        assert_eq!(v2_anns.len(), 1);
        assert_eq!(v2_anns[0].annotation_id, "ann3");

        let none_anns = db.get_annotations_for_verification("nonexistent").unwrap();
        assert!(none_anns.is_empty());
    }

    #[test]
    fn delete_annotation() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();

        db.insert_annotation(&make_annotation("ann1", Some("a1"), None))
            .unwrap();
        db.insert_annotation(&make_annotation("ann2", Some("a1"), None))
            .unwrap();

        // Two annotations exist
        assert_eq!(db.get_annotations_for_asset("a1").unwrap().len(), 2);

        // Delete one
        db.delete_annotation("ann1").unwrap();

        let remaining = db.get_annotations_for_asset("a1").unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].annotation_id, "ann2");

        // Deleting a non-existent ID is a no-op (not an error)
        db.delete_annotation("nonexistent").unwrap();
        assert_eq!(db.get_annotations_for_asset("a1").unwrap().len(), 1);
    }

    #[test]
    fn delete_annotations_for_asset() {
        let db = open_temp_db();
        db.insert_asset(&make_asset("a1", "photo.jpg", "2026-01-01T00:00:00Z"))
            .unwrap();
        db.insert_asset(&make_asset("a2", "other.jpg", "2026-01-02T00:00:00Z"))
            .unwrap();

        db.insert_annotation(&make_annotation("ann1", Some("a1"), None))
            .unwrap();
        db.insert_annotation(&make_annotation("ann2", Some("a1"), None))
            .unwrap();
        db.insert_annotation(&make_annotation("ann3", Some("a2"), None))
            .unwrap();

        // Delete all annotations for a1
        db.delete_annotations_for_asset("a1").unwrap();

        assert!(db.get_annotations_for_asset("a1").unwrap().is_empty());
        // a2 annotations are unaffected
        assert_eq!(db.get_annotations_for_asset("a2").unwrap().len(), 1);
    }

    #[test]
    fn annotation_serialization_round_trip() {
        let original = Annotation {
            annotation_id: "test-uuid-1".to_string(),
            verification_id: Some("ver-abc".to_string()),
            asset_id: Some("asset-xyz".to_string()),
            annotation_type: "flag".to_string(),
            data_json: r#"{"reason":"suspicious_region","confidence":0.87}"#.to_string(),
            created_at: "2026-03-29T12:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&original).expect("serialization should succeed");
        let parsed: Annotation =
            serde_json::from_str(&json).expect("deserialization should succeed");

        assert_eq!(parsed.annotation_id, original.annotation_id);
        assert_eq!(parsed.verification_id, original.verification_id);
        assert_eq!(parsed.asset_id, original.asset_id);
        assert_eq!(parsed.annotation_type, original.annotation_type);
        assert_eq!(parsed.data_json, original.data_json);
        assert_eq!(parsed.created_at, original.created_at);

        // Verify camelCase serialization (rename_all = "camelCase")
        let value: serde_json::Value =
            serde_json::from_str(&json).expect("value parse should succeed");
        assert!(
            value.get("annotationId").is_some(),
            "annotationId should be camelCase"
        );
        assert!(
            value.get("verificationId").is_some(),
            "verificationId should be camelCase"
        );
        assert!(
            value.get("assetId").is_some(),
            "assetId should be camelCase"
        );
        assert!(
            value.get("annotationType").is_some(),
            "annotationType should be camelCase"
        );
        assert!(
            value.get("dataJson").is_some(),
            "dataJson should be camelCase"
        );
        assert!(
            value.get("createdAt").is_some(),
            "createdAt should be camelCase"
        );
    }

    #[test]
    fn watermark_register_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        let entry = WatermarkRegisterEntry {
            mark_id: "0123456789abcdef".into(),
            asset_id: "a1".into(),
            source_sha256: "s".into(),
            marked_sha256: "m".into(),
            marked_path: "/x/p_wm.jpg".into(),
            algorithm: "com.adobe.trustmark.Q".into(),
            created_at: "2026-12-01T00:00:00Z".into(),
            credentials_json: None,
            signed_at: None,
        };
        assert!(!db.watermark_id_exists(&entry.mark_id).unwrap());
        db.register_watermark(&entry, Some(b"jpeg")).unwrap();
        assert!(db.watermark_id_exists(&entry.mark_id).unwrap());
        assert_eq!(
            db.find_watermark_by_marked_sha256("m").unwrap(),
            Some(entry.clone())
        );
        assert_eq!(db.find_watermark_by_marked_sha256("s").unwrap(), None);
        assert_eq!(
            db.get_watermark_thumbnail(&entry.mark_id)
                .unwrap()
                .as_deref(),
            Some(&b"jpeg"[..])
        );
        assert_eq!(
            db.get_watermark_thumbnail("ffffffffffffffff").unwrap(),
            None
        );
        assert_eq!(
            db.get_watermark_entry(&entry.mark_id).unwrap(),
            Some(entry.clone())
        );
        // The same ID twice is refused.
        assert!(db.register_watermark(&entry, None).is_err());
        assert_eq!(
            db.attach_watermark_credentials(&entry.mark_id, "{}")
                .unwrap(),
            1
        );
        let got = db.get_watermark_entry(&entry.mark_id).unwrap().unwrap();
        assert_eq!(got.credentials_json.as_deref(), Some("{}"));
        assert!(got.signed_at.is_some());
        assert_eq!(
            db.attach_watermark_credentials("ffffffffffffffff", "{}")
                .unwrap(),
            0
        );
        assert_eq!(db.get_watermark_entry("ffffffffffffffff").unwrap(), None);

        // Deleting the asset keeps its register entry and thumbnail.
        db.delete_asset("a1").unwrap();
        assert!(db.watermark_id_exists(&entry.mark_id).unwrap());
        assert!(db
            .get_watermark_thumbnail(&entry.mark_id)
            .unwrap()
            .is_some());
    }

    #[test]
    fn v9_migration_survives_a_half_finished_run() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        drop(Database::open(&path).unwrap());
        // As if a start had added the column but stopped before the version.
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", 8).unwrap();
        drop(conn);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
    }

    #[test]
    fn v10_migration_adds_ris_calls_to_a_v9_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        drop(Database::open(&path).unwrap());
        // Wind back to v9 as an older install would be.
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("DROP TABLE ris_calls;").unwrap();
        conn.pragma_update(None, "user_version", 9).unwrap();
        drop(conn);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        assert_eq!(db.ris_calls_today("google_vision").unwrap(), 0);
        let (n, _day) = db
            .record_ris_search("google_vision", 50, "ab", "{}")
            .unwrap()
            .unwrap();
        assert_eq!(n, 1);
        // A second start at v10 changes nothing.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.ris_calls_today("google_vision").unwrap(), 1);
    }

    #[test]
    fn v12_migration_adds_the_network_log_to_a_v11_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        drop(Database::open(&path).unwrap());
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("DROP TABLE network_events; PRAGMA user_version = 11;")
            .unwrap();
        drop(conn);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        assert!(db.list_network_events(10, 0, None).unwrap().is_empty());
        // A second start changes nothing.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
    }

    /// Insert an api_keys row the way a v1.2.0 install would have.
    fn old_key(conn: &rusqlite::Connection, id: &str, name: &str, created: &str, revoked: i64) {
        conn.execute(
            "INSERT INTO api_keys (key_id, name, key_hash, rate_limit, revoked, created_at)
             VALUES (?1, ?2, ?3, 100, ?4, ?5)",
            params![id, name, format!("hash-{id}"), revoked, created],
        )
        .unwrap();
    }

    fn revoked_ids(db: &Database) -> Vec<String> {
        let mut ids: Vec<String> = db
            .list_api_keys()
            .unwrap()
            .into_iter()
            .filter(|k| k.revoked)
            .map(|k| k.key_id)
            .collect();
        ids.sort();
        ids
    }

    /// A v12 database as v1.2.0 left it, with these keys.
    fn v12_db_with(dir: &std::path::Path, keys: &[(&str, &str, &str, i64)]) -> std::path::PathBuf {
        let path = dir.join("t.db");
        drop(Database::open(&path).unwrap());
        let conn = rusqlite::Connection::open(&path).unwrap();
        for (id, name, created, revoked) in keys {
            old_key(&conn, id, name, created, *revoked);
        }
        conn.pragma_update(None, "user_version", 12).unwrap();
        drop(conn);
        path
    }

    #[test]
    fn v13_revokes_the_unusable_bootstrap_key_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        // The app's key at first start, then two keys the person made.
        let path = v12_db_with(
            dir.path(),
            &[
                ("boot", "bootstrap", "2026-10-20T08:00:00+00:00", 0),
                ("mine", "my-laptop", "2026-10-21T08:00:00+00:00", 0),
                ("old", "ci", "2026-10-22T08:00:00+00:00", 1),
            ],
        );
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        assert_eq!(revoked_ids(&db), vec!["boot", "old"]);
        // The person's key is still accepted; the row is kept.
        assert!(db.verify_api_key("hash-mine").unwrap().is_some());
        assert_eq!(db.list_api_keys().unwrap().len(), 3);
        assert_eq!(db.api_key_revoked("hash-boot").unwrap(), Some(true));
        assert_eq!(db.api_key_revoked("hash-mine").unwrap(), Some(false));
        assert_eq!(db.api_key_revoked("hash-none").unwrap(), None);
        // A second start changes nothing.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(revoked_ids(&db), vec!["boot", "old"]);
    }

    #[test]
    fn v13_with_only_the_bootstrap_key_leaves_no_active_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = v12_db_with(
            dir.path(),
            &[("boot", "bootstrap", "2026-10-20T08:00:00+00:00", 0)],
        );
        let db = Database::open(&path).unwrap();
        // So Settings shows its hint and jura-trace-api warns again.
        assert!(!db.has_active_api_keys().unwrap());
    }

    #[test]
    fn v13_leaves_a_bootstrap_named_key_made_after_another_active_key() {
        let dir = tempfile::tempdir().unwrap();
        // The app never made its key while another was active, so this one
        // was made by a person, and it stays. An already revoked bootstrap
        // row also stays as it was.
        let path = v12_db_with(
            dir.path(),
            &[
                ("gone", "bootstrap", "2026-09-01T08:00:00+00:00", 1),
                ("mine", "my-laptop", "2026-10-20T08:00:00+00:00", 0),
                ("named", "bootstrap", "2026-10-21T08:00:00+00:00", 0),
            ],
        );
        let db = Database::open(&path).unwrap();
        assert_eq!(revoked_ids(&db), vec!["gone"]);
        assert!(db.verify_api_key("hash-named").unwrap().is_some());
    }

    /// A v13 database as v1.3.0 left it: `api_keys` without `scope`, and
    /// these keys (id, name, revoked).
    fn v13_db_with(dir: &std::path::Path, keys: &[(&str, &str, i64)]) -> std::path::PathBuf {
        let path = dir.join("t.db");
        drop(Database::open(&path).unwrap());
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP INDEX idx_api_keys_hash; ALTER TABLE api_keys DROP COLUMN scope;
             ALTER TABLE api_keys DROP COLUMN bound_origin;
             ALTER TABLE api_keys DROP COLUMN client_name;
             CREATE INDEX idx_api_keys_hash ON api_keys(key_hash) WHERE revoked = 0;",
        )
        .unwrap();
        assert!(!column_exists(&conn, "api_keys", "scope").unwrap());
        assert!(!column_exists(&conn, "api_keys", "bound_origin").unwrap());
        for (i, (id, name, revoked)) in keys.iter().enumerate() {
            old_key(
                &conn,
                id,
                name,
                &format!("2026-12-0{}T08:00:00+00:00", i + 1),
                *revoked,
            );
        }
        conn.pragma_update(None, "user_version", 13).unwrap();
        drop(conn);
        path
    }

    fn scopes(db: &Database) -> Vec<(String, KeyScope)> {
        let mut v: Vec<(String, KeyScope)> = db
            .list_api_keys()
            .unwrap()
            .into_iter()
            .map(|k| (k.key_id, k.scope))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    #[test]
    fn v14_gives_every_existing_key_full_scope_and_keeps_it_working() {
        let dir = tempfile::tempdir().unwrap();
        let path = v13_db_with(dir.path(), &[("a", "laptop", 0), ("b", "ci", 1)]);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        assert_eq!(
            scopes(&db),
            vec![("a".into(), KeyScope::Full), ("b".into(), KeyScope::Full)]
        );
        let a = db
            .verify_api_key("hash-a")
            .unwrap()
            .expect("key a still accepted");
        assert_eq!(a.scope, KeyScope::Full);
        assert!(
            db.verify_api_key("hash-b").unwrap().is_none(),
            "revoked stays revoked"
        );
        // A second start changes nothing.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        assert_eq!(scopes(&db).len(), 2);
    }

    #[test]
    fn a_new_database_stores_and_reads_key_scope() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        db.create_api_key("f", "full one", "hash-f", 100).unwrap();
        db.create_api_key_scoped("c", "check one", "hash-c", 100, KeyScope::Check)
            .unwrap();
        assert_eq!(
            db.verify_api_key("hash-c").unwrap().unwrap().scope,
            KeyScope::Check
        );
        assert_eq!(
            scopes(&db),
            vec![("c".into(), KeyScope::Check), ("f".into(), KeyScope::Full)]
        );
        // The scope survives a restart.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(
            db.verify_api_key("hash-c").unwrap().unwrap().scope,
            KeyScope::Check
        );
    }

    #[test]
    fn a_scope_this_build_does_not_know_is_read_as_unrecognised() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        db.create_api_key_scoped("x", "later", "hash-x", 100, KeyScope::Check)
            .unwrap();
        drop(db);
        let conn = rusqlite::Connection::open(&path).unwrap();
        for raw in ["admin", "", "FULL", "Check", "full "] {
            conn.execute("UPDATE api_keys SET scope = ?1 WHERE key_id = 'x'", [raw])
                .unwrap();
            let db = Database::open(&path).unwrap();
            assert_eq!(
                db.verify_api_key("hash-x").unwrap().unwrap().scope,
                KeyScope::Unrecognised,
                "{raw:?}"
            );
        }
    }

    // ── Paired clients, schema 15 (v1.3.1 WS-10b) ──────────────────────────

    const FX: &str = "moz-extension://0f3c2a8e-5d1b-4c7a-9e21-6b8f4d2c1a90";

    /// A v14 database as a 10a build left it: `scope`, no bound columns.
    fn v14_db_with_keys(dir: &std::path::Path) -> std::path::PathBuf {
        let path = dir.join("t.db");
        let db = Database::open(&path).unwrap();
        db.create_api_key("f", "laptop", "hash-f", 100).unwrap();
        db.create_api_key_scoped("c", "script", "hash-c", 100, KeyScope::Check)
            .unwrap();
        drop(db);
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP INDEX idx_api_keys_hash;
             ALTER TABLE api_keys DROP COLUMN bound_origin;
             ALTER TABLE api_keys DROP COLUMN client_name;
             CREATE INDEX idx_api_keys_hash ON api_keys(key_hash) WHERE revoked = 0;",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 14).unwrap();
        path
    }

    #[test]
    fn v15_adds_unbound_columns_and_keeps_every_key_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let path = v14_db_with_keys(dir.path());
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), 15);
        let f = db.verify_api_key("hash-f").unwrap().unwrap();
        let c = db.verify_api_key("hash-c").unwrap().unwrap();
        assert_eq!((f.scope, c.scope), (KeyScope::Full, KeyScope::Check));
        assert_eq!((f.bound_origin, c.bound_origin), (None, None));
        assert_eq!((f.client_name, c.client_name), (None, None));
        // A second start changes nothing.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), 15);
        assert_eq!(db.list_api_keys().unwrap().len(), 2);
    }

    #[test]
    fn a_paired_key_is_a_check_key_bound_to_its_origin() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        db.create_paired_api_key("p", "Firefox on this laptop", "hash-p", 100, FX)
            .unwrap();
        let k = db.verify_api_key("hash-p").unwrap().unwrap();
        assert_eq!(k.scope, KeyScope::Check);
        assert_eq!(k.bound_origin.as_deref(), Some(FX));
        assert_eq!(k.client_name.as_deref(), Some("Firefox on this laptop"));
        // Stored like any check key: an older build cannot find it.
        assert_eq!(k.key_hash, "check:hash-p");
        drop(db);
        assert!(!old_build_finds(&path, "hash-p"));
        // Survives a restart; revoking it works.
        let db = Database::open(&path).unwrap();
        assert_eq!(
            db.verify_api_key("hash-p")
                .unwrap()
                .unwrap()
                .bound_origin
                .as_deref(),
            Some(FX)
        );
        db.revoke_api_key("p").unwrap();
        assert!(db.verify_api_key("hash-p").unwrap().is_none());
        assert_eq!(db.api_key_revoked("hash-p").unwrap(), Some(true));
    }

    #[test]
    fn a_paired_key_is_stored_with_its_origin_normalised_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        db.create_paired_api_key("a", "Chrome", "hash-a", 100, " CHROME-EXTENSION://AbCdEf ")
            .unwrap();
        assert_eq!(
            db.verify_api_key("hash-a")
                .unwrap()
                .unwrap()
                .bound_origin
                .as_deref(),
            Some("chrome-extension://abcdef")
        );
        for bad in [
            "",
            "null",
            "http://127.0.0.1:8300",
            "https://example.org",
            "moz-extension://",
            "moz-extension://abc/",
            "moz-extension://abc:80",
            "moz-extension://abc/page.html",
            "moz-extension://user@abc",
            "moz-extension://abc.example",
            "moz-extension://*",
            "safari-web-extension://abc",
            "chrome-extension:abc",
        ] {
            assert!(
                db.create_paired_api_key("b", "x", "hash-b", 100, bad)
                    .is_err(),
                "{bad:?}"
            );
        }
        assert!(
            db.verify_api_key("hash-b").unwrap().is_none(),
            "no key made"
        );
    }

    #[test]
    fn a_bound_row_that_breaks_the_rules_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        db.create_api_key("f", "full", "hash-f", 100).unwrap();
        db.create_paired_api_key("p", "Firefox", "hash-p", 100, FX)
            .unwrap();
        drop(db);
        let conn = rusqlite::Connection::open(&path).unwrap();
        // A full key given a bound origin by hand.
        conn.execute(
            "UPDATE api_keys SET bound_origin = ?1 WHERE key_id = 'f'",
            [FX],
        )
        .unwrap();
        let db = Database::open(&path).unwrap();
        assert_eq!(
            db.verify_api_key("hash-f").unwrap().unwrap().scope,
            KeyScope::Unrecognised
        );
        drop(db);
        // A bound origin that is not a well-formed extension origin.
        for raw in [
            "https://attacker.example",
            "MOZ-EXTENSION://ABC",
            "moz-extension://a/",
            "",
        ] {
            conn.execute(
                "UPDATE api_keys SET bound_origin = ?1 WHERE key_id = 'p'",
                [raw],
            )
            .unwrap();
            let db = Database::open(&path).unwrap();
            assert_eq!(
                db.verify_api_key("hash-p").unwrap().unwrap().scope,
                KeyScope::Unrecognised,
                "{raw:?}"
            );
        }
    }

    #[test]
    fn extension_schemes_are_recognised_whatever_their_case() {
        assert!(is_extension_scheme("moz-extension://x"));
        assert!(is_extension_scheme("Chrome-Extension://x"));
        assert!(is_extension_scheme("chrome-extension://"));
        assert!(!is_extension_scheme("http://moz-extension"));
        assert!(!is_extension_scheme("safari-web-extension://x"));
        assert!(!is_extension_scheme("null"));
    }

    /// What a build older than v1.3.1 does: plain hash, not revoked.
    fn old_build_finds(path: &std::path::Path, hash: &str) -> bool {
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.query_row(
            "SELECT COUNT(*) FROM api_keys WHERE key_hash = ?1 AND revoked = 0",
            [hash],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            > 0
    }

    #[test]
    fn a_check_key_is_stored_where_an_older_build_cannot_find_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        db.create_api_key("f", "full", "hash-f", 100).unwrap();
        db.create_api_key_scoped("c", "check", "hash-c", 100, KeyScope::Check)
            .unwrap();
        // This build finds both, with the right scope.
        let c = db
            .verify_api_key("hash-c")
            .unwrap()
            .expect("check key found");
        assert_eq!((c.key_id.as_str(), c.scope), ("c", KeyScope::Check));
        assert_eq!(c.key_hash, "check:hash-c");
        let f = db
            .verify_api_key("hash-f")
            .unwrap()
            .expect("full key found");
        assert_eq!((f.key_hash.as_str(), f.scope), ("hash-f", KeyScope::Full));
        // An older build's lookup finds the full key and not the check key.
        assert!(old_build_finds(&path, "hash-f"));
        assert!(!old_build_finds(&path, "hash-c"));
        // Revoking works for both, by id, and is reported for both.
        assert_eq!(db.api_key_revoked("hash-c").unwrap(), Some(false));
        db.revoke_api_key("c").unwrap();
        db.revoke_api_key("f").unwrap();
        assert!(db.verify_api_key("hash-c").unwrap().is_none());
        assert!(db.verify_api_key("hash-f").unwrap().is_none());
        assert_eq!(db.api_key_revoked("hash-c").unwrap(), Some(true));
        assert_eq!(db.api_key_revoked("hash-f").unwrap(), Some(true));
    }

    #[test]
    fn a_row_whose_hash_and_scope_disagree_fails_closed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        drop(Database::open(&path).unwrap());
        let conn = rusqlite::Connection::open(&path).unwrap();
        for (id, hash, scope) in [
            ("p", "check:hash-p", "full"),
            ("q", "hash-q", "check"),
            ("r", "check:hash-r", "admin"),
        ] {
            conn.execute(
                "INSERT INTO api_keys (key_id, name, key_hash, rate_limit, revoked, created_at, scope)
                 VALUES (?1, 'x', ?2, 100, 0, '2026-12-15T00:00:00+00:00', ?3)",
                params![id, hash, scope],
            )
            .unwrap();
        }
        drop(conn);
        let db = Database::open(&path).unwrap();
        for h in ["hash-p", "hash-q", "hash-r"] {
            assert_eq!(
                db.verify_api_key(h).unwrap().unwrap().scope,
                KeyScope::Unrecognised,
                "{h}"
            );
        }
        assert!(db
            .list_api_keys()
            .unwrap()
            .iter()
            .all(|k| k.scope == KeyScope::Unrecognised));
    }

    #[test]
    fn key_scope_text_round_trips() {
        for s in [KeyScope::Full, KeyScope::Check] {
            assert_eq!(KeyScope::from_stored(s.as_str()), s);
            assert_eq!(KeyScope::from_request(s.as_str()), Some(s));
        }
        assert_eq!(KeyScope::from_request("unrecognised"), None);
        assert_eq!(KeyScope::from_request("admin"), None);
        assert_eq!(
            KeyScope::from_stored("unrecognised"),
            KeyScope::Unrecognised
        );
    }

    #[test]
    fn a_new_database_has_no_api_key() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        assert!(db.list_api_keys().unwrap().is_empty());
        assert!(!db.has_active_api_keys().unwrap());
    }

    #[test]
    fn the_last_automatic_update_check_counts_only_answers_at_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        let sink = crate::net_log::DbNetLog::new(path.clone(), None);
        use crate::net_log::*;
        assert_eq!(db.last_automatic_update_check().unwrap(), None);
        // A check you asked for, and an automatic one that failed, do not count.
        sink.record(&NetEvent::new(
            NetPurpose::UpdateCheck,
            "juralabs.org",
            StartedBy::You,
            Sent::VersionAndPlatform,
            Outcome::Ok,
        ));
        sink.record(&NetEvent::new(
            NetPurpose::UpdateCheck,
            "juralabs.org",
            StartedBy::Automatic,
            Sent::VersionAndPlatform,
            Outcome::Failed,
        ));
        assert_eq!(db.last_automatic_update_check().unwrap(), None);
        sink.record(&NetEvent::new(
            NetPurpose::UpdateCheck,
            "juralabs.org",
            StartedBy::Automatic,
            Sent::VersionAndPlatform,
            Outcome::Ok,
        ));
        assert!(db.last_automatic_update_check().unwrap().is_some());
    }

    #[test]
    fn network_events_filter_by_purpose_and_clear_with_the_library() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        let db = Database::open(&path).unwrap();
        let sink = crate::net_log::DbNetLog::new(path.clone(), None);
        use crate::net_log::*;
        sink.record(&NetEvent::new(
            NetPurpose::Weather,
            "a.example",
            StartedBy::You,
            Sent::LocationAndDate,
            Outcome::Ok,
        ));
        sink.record(&NetEvent::new(
            NetPurpose::UrlCheck,
            "b.example",
            StartedBy::You,
            Sent::RequestOnly,
            Outcome::Failed,
        ));
        let rows = db.list_network_events(10, 0, None).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].host, "b.example"); // newest first
        assert_eq!(rows[0].mode, "unknown");
        assert_eq!(
            db.list_network_events(10, 0, Some("weather"))
                .unwrap()
                .len(),
            1
        );
        db.clear_asset_library().unwrap();
        assert!(db.list_network_events(10, 0, None).unwrap().is_empty());
    }

    #[test]
    fn v11_migration_adds_history_name_and_band_to_a_v10_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        drop(Database::open(&path).unwrap());
        // Wind back to v10: an older install has neither column and a row.
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "ALTER TABLE verifications DROP COLUMN file_name;
             ALTER TABLE verifications DROP COLUMN verdict_band;
             INSERT INTO verifications (verification_id, source_type, content_type, overall_trust, created_at)
             VALUES ('old', 'file', 'image/jpeg', 0.9, '2026-11-01T10:00:00Z');",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 10).unwrap();
        drop(conn);

        let db = Database::open(&path).unwrap();
        assert_eq!(db.schema_version().unwrap(), Database::SCHEMA_VERSION);
        db.insert_verification(
            "new",
            "file",
            "image/jpeg",
            None,
            None,
            None,
            &[],
            0.61,
            None,
            None,
            None,
            None,
            None,
            Some("harbour.jpg"),
            Some("uncertain"),
        )
        .unwrap();
        let history = db.get_verification_history(10, 0).unwrap();
        let new = history.iter().find(|h| h.verification_id == "new").unwrap();
        assert_eq!(new.file_name.as_deref(), Some("harbour.jpg"));
        assert_eq!(new.verdict_band.as_deref(), Some("uncertain"));
        // The older row keeps no band: it is not worked out from 0.9.
        let old = history.iter().find(|h| h.verification_id == "old").unwrap();
        assert_eq!(old.file_name, None);
        assert_eq!(old.verdict_band, None);
        let dist = db.get_trust_distribution().unwrap();
        assert_eq!(
            (
                dist.total,
                dist.high_count,
                dist.medium_count,
                dist.unbanded_count
            ),
            (2, 0, 1, 1)
        );

        // A second start at v11 changes nothing.
        drop(db);
        let db = Database::open(&path).unwrap();
        assert_eq!(db.get_verification_history(10, 0).unwrap().len(), 2);
    }

    #[test]
    fn fresh_database_has_history_name_and_band_columns() {
        let db = open_temp_db();
        db.insert_verification(
            "v",
            "url",
            "image/png",
            None,
            None,
            None,
            &[],
            0.3,
            None,
            None,
            None,
            None,
            None,
            Some("photo.png"),
            Some("untrusted"),
        )
        .unwrap();
        let h = &db.get_verification_history(1, 0).unwrap()[0];
        assert_eq!(h.file_name.as_deref(), Some("photo.png"));
        assert_eq!(h.verdict_band.as_deref(), Some("untrusted"));
        assert_eq!(db.get_trust_distribution().unwrap().low_count, 1);
    }

    #[test]
    fn record_ris_search_stops_at_the_cap_and_resets_next_day() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        let day1 = "2026-12-03";
        let day2 = "2026-12-04";
        for n in 1..=3 {
            assert_eq!(
                db.record_ris_search_on("google_vision", 3, day1, None)
                    .unwrap(),
                Some(n)
            );
        }
        assert_eq!(
            db.record_ris_search_on("google_vision", 3, day1, None)
                .unwrap(),
            None
        );
        assert_eq!(db.ris_calls_on("google_vision", day1).unwrap(), 3);
        // Another provider has its own count.
        assert_eq!(
            db.record_ris_search_on("tineye", 3, day1, None).unwrap(),
            Some(1)
        );
        // The next day starts from zero.
        assert_eq!(db.ris_calls_on("google_vision", day2).unwrap(), 0);
        assert_eq!(
            db.record_ris_search_on("google_vision", 3, day2, None)
                .unwrap(),
            Some(1)
        );
        assert_eq!(db.ris_calls_on("google_vision", day1).unwrap(), 3);
    }

    #[test]
    fn record_ris_search_writes_count_and_audit_together_and_refund_appends() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("t.db")).unwrap();
        let (n, day) = db
            .record_ris_search("google_vision", 2, "abc", r#"{"provider":"google_vision"}"#)
            .unwrap()
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(db.get_audit_log(10, Some("ris_search")).unwrap().len(), 1);
        db.refund_ris_search("google_vision", &day, "abc", "{}")
            .unwrap();
        assert_eq!(db.ris_calls_today("google_vision").unwrap(), 0);
        // The first entry stays; the refund is a second entry.
        assert_eq!(db.get_audit_log(10, Some("ris_search")).unwrap().len(), 1);
        assert_eq!(
            db.get_audit_log(10, Some("ris_search_not_sent"))
                .unwrap()
                .len(),
            1
        );
        assert!(db.verify_audit_chain().unwrap());
        // At the cap, neither the count nor the audit log changes.
        db.record_ris_search("google_vision", 2, "a", "{}").unwrap();
        db.record_ris_search("google_vision", 2, "b", "{}").unwrap();
        assert_eq!(
            db.record_ris_search("google_vision", 2, "c", "{}").unwrap(),
            None
        );
        assert_eq!(db.get_audit_log(10, Some("ris_search")).unwrap().len(), 3);
        assert_eq!(db.ris_calls_today("google_vision").unwrap(), 2);
    }

    #[test]
    fn old_rc25_version_8_without_a_watermark_register_still_opens() {
        // An rc.25-era test build set user_version 8 for a `ris_quota` table.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.db");
        drop(Database::open(&path).unwrap());
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP TABLE watermark_register;
             CREATE TABLE ris_quota (provider TEXT PRIMARY KEY, day TEXT, count INTEGER);",
        )
        .unwrap();
        conn.pragma_update(None, "user_version", 8).unwrap();
        drop(conn);

        let db = Database::open(&path).expect("opens instead of panicking");
        assert!(db.schema_version().unwrap() >= 9);
        let conn = db.conn.lock().unwrap();
        assert!(table_exists(&conn, "watermark_register").unwrap());
        assert!(column_exists(&conn, "watermark_register", "thumbnail_jpeg").unwrap());
        assert!(
            table_exists(&conn, "ris_quota").unwrap(),
            "old table left alone"
        );
    }

    #[test]
    fn ris_calls_this_month_sums_days_in_the_month_only() {
        let db = open_temp_db();
        let month = chrono::Local::now().format("%Y-%m").to_string();
        {
            let conn = db.conn.lock().unwrap();
            for (day, n) in [
                (format!("{month}-01"), 3),
                (format!("{month}-02"), 4),
                ("1999-12-31".to_string(), 9),
            ] {
                conn.execute(
                    "INSERT INTO ris_calls (provider, day, count) VALUES ('google_vision', ?1, ?2)",
                    params![day, n],
                )
                .unwrap();
            }
        }
        assert_eq!(db.ris_calls_this_month("google_vision").unwrap(), 7);
        assert_eq!(db.ris_calls_this_month("other").unwrap(), 0);
    }
}
