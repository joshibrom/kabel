use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    db::{self, Connection},
    storage::config::ConfigError,
};

#[derive(Serialize, Deserialize, Debug)]
pub struct Project {
    pub title: String,
    pub database_name: String,
}

impl Project {
    /// Resolves the filesystem path to this project's SQLite database file.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::ProjectDirsNotFound`] if the user data directory
    /// cannot be determined.
    pub fn db_path(&self) -> Result<PathBuf, ConfigError> {
        super::project_db_path(&self.database_name)
    }

    /// Opens (and initializes/migrates if new) this project's SQLite database.
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if path resolution, directory creation, or
    /// database initialization fails.
    pub fn open_database(&self) -> Result<Connection, ConfigError> {
        Ok(db::open_path(&self.db_path()?)?)
    }
}
