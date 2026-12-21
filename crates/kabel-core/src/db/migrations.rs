use rusqlite::Connection;

const MIGRATIONS: &[&str] = &[include_str!("./migrations/0001_initial_schema.sql")];

#[derive(thiserror::Error, Debug)]
pub enum MigrationError {
    #[error("Schema version is newer than this application version supports")]
    SchemaVersionMismatch,
    #[error("{0}")]
    Other(#[from] rusqlite::Error),
}

/// Runs migrations against the database.
///
/// ## Errors
///
/// Returns an error if the database version is newer than the version this
/// application supports or if there is some other database error.
pub fn run(conn: &mut Connection) -> Result<(), MigrationError> {
    let current_version: u32 = conn.query_row("PRAGMA user_version;", [], |row| row.get(0))?;

    if current_version as usize > MIGRATIONS.len() {
        return Err(MigrationError::SchemaVersionMismatch);
    }

    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current_version as usize) {
        let target_version = (i + 1) as u32;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", target_version)?;
        tx.commit()?;
    }

    Ok(())
}
