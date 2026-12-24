//! Project metadata and per-project SQLite database lifecycle helpers.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    db::{self, Connection},
    storage::config::ConfigError,
};

/// A configured `kabel` project and its associated SQLite database filename.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub title: String,
    pub database_name: String,
}

impl Project {
    /// Normalizes a user-supplied project name into a safe, lowercase slug ID.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `raw` is empty, contains
    /// path separators (`/` or `\`), or produces an empty slug.
    pub fn normalize_id(raw: &str) -> Result<String, ConfigError> {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed == "."
            || trimmed == ".."
        {
            return Err(ConfigError::InvalidProjectName(raw.to_owned()));
        }

        let mut slug = String::with_capacity(trimmed.len());
        let mut prev_dash = false;
        for ch in trimmed.chars() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                slug.push(ch.to_ascii_lowercase());
                prev_dash = false;
            } else if (ch.is_whitespace() || ch == '-') && !prev_dash && !slug.is_empty() {
                slug.push('-');
                prev_dash = true;
            } else if !(ch.is_whitespace() || ch == '-') {
                return Err(ConfigError::InvalidProjectName(raw.to_owned()));
            }
        }
        while slug.ends_with('-') {
            slug.pop();
        }

        if slug.is_empty() {
            return Err(ConfigError::InvalidProjectName(raw.to_owned()));
        }
        Ok(slug)
    }

    /// Creates a `(project_id, Project)` pair from a human name or slug.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `name` is invalid.
    pub fn create(name: &str) -> Result<(String, Self), ConfigError> {
        let id = Self::normalize_id(name)?;
        let project = Self {
            title: name.trim().to_owned(),
            database_name: format!("{id}.db"),
        };
        Ok((id, project))
    }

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

    /// Deletes this project's SQLite database file from disk.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::ProjectDirsNotFound`] if the data directory cannot
    /// be resolved, or [`ConfigError::IOError`] if removing the file fails
    /// (including when the file does not exist).
    pub fn delete_database(&self) -> Result<(), ConfigError> {
        Ok(std::fs::remove_file(self.db_path()?)?)
    }

    /// Deletes this project's SQLite database file if it exists on disk,
    /// ignoring [`std::io::ErrorKind::NotFound`].
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if path resolution fails or removing the file
    /// fails for a reason other than the file not existing.
    pub fn delete_database_if_exists(&self) -> Result<(), ConfigError> {
        match self.delete_database() {
            Ok(()) => Ok(()),
            Err(ConfigError::IOError(err)) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
        }
    }
}

/// Summary view of a configured [`Project`] including its normalized key and default status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectMetadata {
    pub key: String,
    pub is_default: bool,
    pub project: Project,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_normalizes_id_and_database_name() {
        let (id, project) = Project::create("  My Shop  ").expect("valid name should succeed");
        assert_eq!(id, "my-shop");
        assert_eq!(project.title, "My Shop");
        assert_eq!(project.database_name, "my-shop.db");
    }

    #[test]
    fn create_rejects_empty_or_path_traversal_names() {
        assert!(matches!(
            Project::create("   "),
            Err(ConfigError::InvalidProjectName(_))
        ));
        assert!(matches!(
            Project::create("../etc"),
            Err(ConfigError::InvalidProjectName(_))
        ));
        assert!(matches!(
            Project::create("a/b"),
            Err(ConfigError::InvalidProjectName(_))
        ));
        assert!(matches!(
            Project::create("---"),
            Err(ConfigError::InvalidProjectName(_))
        ));
    }
}
