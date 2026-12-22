//! Database interaction layer.
//!
//! This module handles interations with the database from initialization to
//! queries.

use std::path::PathBuf;

use rusqlite::Connection;

use crate::{db::migrations::MigrationError, storage::get_project_dirs};

pub mod migrations;
pub mod models;
pub mod repositories;

pub const DATABASE_FILE_NAME: &str = "project.db";

#[derive(thiserror::Error, Debug)]
pub enum DatabaseError {
    #[error("MigrationError: {0}")]
    Migration(#[from] MigrationError),
    #[error("SerdeError: {0}")]
    Serde(#[from] serde_rusqlite::Error),
    #[error("RusqliteError: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("IOError: {0}")]
    Io(#[from] std::io::Error),
}

/// Opens a new connection to the database.
///
/// This function opens a new mutable connection to the database and runs
/// migrations, if any, to ensure that the database is in sync with the
/// application's expected code.
///
/// ## Errors
///
/// Returns an error if the database cannot be opened, mutated, or if the
/// database version is newer than this application supports.
pub fn open() -> Result<Connection, DatabaseError> {
    let path = get_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(DatabaseError::Io)?;
    }
    let mut conn = rusqlite::Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;

    migrations::run(&mut conn)?;

    Ok(conn)
}

/// Gets the filesystem path to the database.
///
/// ## Errors
///
/// Returns an error if the path to the database cannot be computed (ex.
/// because the platform does not support a user data directory).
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
