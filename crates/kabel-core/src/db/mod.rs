//! Database interaction layer.
//!
//! This module handles interations with the database from initialization to
//! queries.

use std::path::PathBuf;

use rusqlite::Connection;

use crate::storage::get_project_dirs;

pub const DATABASE_FILE_NAME: &str = "project.db";

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error("RusqliteError: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("IOError: {0}")]
    Io(#[from] std::io::Error),
}

pub fn open() -> Result<Connection, DatabaseError> {
    let path = get_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(DatabaseError::Io)?;
    }
    let mut conn = rusqlite::Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;

    // TODO: run migrations

    Ok(conn)
}

pub fn get_path() -> Result<PathBuf, DatabaseError> {
    let base = get_project_dirs()
        .ok_or(DatabaseError::Io(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "unable to find a HOME directory",
        )))?
        .data_dir()
        .to_owned();
    Ok(base.join(DATABASE_FILE_NAME))
}
