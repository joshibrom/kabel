//! Database interaction layer.
//!
//! This module handles interations with the database from initialization to
//! queries.

use std::path::Path;

pub use rusqlite::Connection;

use crate::{
    db::migrations::MigrationError,
    domain::{
        branch_circuit::CircuitValidationError, breaker::BreakerValidationError,
        circuit_load::LoadValidationError, panel::PanelValidationError, slot::SlotValidationError,
    },
};

pub mod migrations;
pub mod queries;
pub mod repositories;

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error("MigrationError: {0}")]
    Migration(#[from] MigrationError),
    #[error("RusqliteError: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("IOError: {0}")]
    Io(#[from] std::io::Error),
    #[error("{entity} '{key}' was not found")]
    NotFound { entity: &'static str, key: String },
    #[error("cannot delete {entity} '{key}': {reason}")]
    DeleteRestricted {
        entity: &'static str,
        key: String,
        reason: &'static str,
    },
    #[error(transparent)]
    PanelValidation(#[from] PanelValidationError),
    #[error(transparent)]
    BreakerValidation(#[from] BreakerValidationError),
    #[error(transparent)]
    CircuitValidation(#[from] CircuitValidationError),
    #[error(transparent)]
    LoadValidation(#[from] LoadValidationError),
    #[error(transparent)]
    SlotValidation(#[from] SlotValidationError),
}

/// Opens a SQLite database at `path`, creating parent directories if needed,
/// enabling foreign keys, and running pending migrations.
///
/// ## Errors
///
/// Returns an error if directories cannot be created, the database cannot be
/// opened or mutated, or if the database version is newer than this
/// application supports.
pub fn open_path(path: &Path) -> Result<Connection, DatabaseError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(DatabaseError::Io)?;
    }
    let mut conn = Connection::open(path)?;
    init_connection(&mut conn)?;

    Ok(conn)
}

/// Opens an in-memory SQLite database with foreign keys enabled and pending
/// migrations applied.
///
/// ## Errors
///
/// Returns an error if the database cannot be initialized or migrations fail.
pub fn open_in_memory() -> Result<Connection, DatabaseError> {
    let mut conn = Connection::open_in_memory()?;
    init_connection(&mut conn)?;

    Ok(conn)
}

fn init_connection(conn: &mut Connection) -> Result<(), DatabaseError> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrations::run(conn)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_in_memory_enables_foreign_keys_and_runs_migrations() {
        let conn = open_in_memory().expect("in-memory db should open");
        let fk_enabled: i64 = conn
            .query_row("PRAGMA foreign_keys;", [], |row| row.get(0))
            .expect("foreign_keys pragma should be readable");
        let user_version: u32 = conn
            .query_row("PRAGMA user_version;", [], |row| row.get(0))
            .expect("user_version pragma should be readable");

        assert_eq!(fk_enabled, 1);
        assert!(user_version >= 1);
    }

    #[test]
    fn open_path_creates_parent_directories_and_database_file() {
        let unique = format!(
            "kabel-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        let db_path = dir.join("nested").join("test.db");

        let conn = open_path(&db_path).expect("file db should open");
        drop(conn);

        assert!(db_path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timestamps_default_to_utc_and_update_on_row_change() {
        let conn = open_in_memory().expect("in-memory db should open");
        conn.execute(
            "INSERT INTO panels (code, name, bus_rating_amps, slot_count, updated_at)
             VALUES ('MAIN', 'Main Panel', 200, 40, '2020-01-01T00:00:00Z')",
            [],
        )
        .expect("insert should succeed");

        conn.execute(
            "UPDATE panels SET name = 'Shop Main' WHERE code = 'MAIN'",
            [],
        )
        .expect("update should succeed");

        let (created_at, updated_at): (String, String) = conn
            .query_row(
                "SELECT created_at, updated_at FROM panels WHERE code = 'MAIN'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("select should succeed");

        assert!(created_at.ends_with('Z'));
        assert!(updated_at.ends_with('Z'));
        assert_ne!(updated_at, "2020-01-01T00:00:00Z");
    }
}
