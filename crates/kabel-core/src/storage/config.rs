use std::{collections::HashMap, path::PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::db::{self, DatabaseError};

#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    pub default_project: String,
    pub projects: HashMap<String, Project>,
}

impl Config {
    pub fn open_database(&self, project_id: Option<&str>) -> Result<Connection, ConfigError> {
        let id = project_id.unwrap_or(&self.default_project);
        let project = self
            .projects
            .get(id)
            .ok_or_else(|| ConfigError::ProjectDNE(id.to_owned()))?;

        let path = super::project_db_path(&project.database_name)?;
        Ok(db::open_path(&path)?)
    }

    /// Returns the standard filename for the file (ex. "config.toml")
    fn file_name() -> &'static str {
        "config.toml"
    }

    fn validate(&self) -> Result<(), ConfigError> {
        if !self.projects.contains_key(&self.default_project) {
            return Err(ConfigError::DefaultProjectNotDefined(
                self.default_project.clone(),
            ));
        }
        Ok(())
    }

    /// Resolves absolute filesystem path where config file should be stored.
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if the project directories cannot be
    /// determined (ex. there is no `~/.config` directory).
    fn get_path() -> Result<PathBuf, ConfigError> {
        let path = super::get_project_dirs()
            .ok_or(ConfigError::ProjectDirsNotFound)?
            .config_dir()
            .to_owned();
        Ok(path.join(Self::file_name()))
    }

    /// Checks whether the config file exists in the filesystem.
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if path resolution fails or if an I/O
    /// error occurs while checking file existence.
    pub fn exists() -> Result<bool, ConfigError> {
        let path = Self::get_path()?;
        Ok(path.try_exists()?)
    }

    /// Loads and deserializes the config file from its standard path on disk.
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if the config has not been initialized, the
    /// project directories cannot be determined (ex. there is no `~/.config`
    /// directory), the file cannot be read, or the file cannot be parsed.
    pub fn load() -> Result<Self, ConfigError> {
        let path = Self::get_path()?;
        let content = match std::fs::read_to_string(path) {
            Ok(content) => content,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(ConfigError::NotInitialized);
            }
            Err(err) => return Err(err.into()),
        };
        let doc: Self = toml::from_str(&content)?;
        doc.validate()?;

        Ok(doc)
    }

    /// Serializes and writes the config file to its standard path on disk.
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if validation fails, the project directories
    /// cannot be determined (ex. there is no `~/.config` directory), the file
    /// cannot be written to, or the config cannot be serialized.
    pub fn save(&self) -> Result<(), ConfigError> {
        self.validate()?;
        let path = Self::get_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;

        Ok(())
    }
}

impl Default for Config {
    fn default() -> Self {
        let default_project: String = String::from("shop");

        Self {
            default_project: default_project.clone(),
            projects: HashMap::from([(
                default_project.clone(),
                Project {
                    title: default_project.clone(),
                    database_name: default_project + ".db",
                },
            )]),
        }
    }
}

#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    /// No config file exists yet.
    #[error("configuration not initialized; run `kabel init` first")]
    NotInitialized,
    /// The given default project does not exist in the map of projects.
    #[error("default project '{0}' is not defined in configured projects")]
    DefaultProjectNotDefined(String),
    /// A project is referenced that does not exist.
    #[error("project '{0}' does not exist")]
    ProjectDNE(String),
    /// There is some error with the database.
    #[error("database error: {0}")]
    DatabaseError(#[from] DatabaseError),
    /// The user configuration directories could not be determined on the system.
    #[error("unable to determine user configuration directory")]
    ProjectDirsNotFound,
    /// An underlying filesystem I/O error occurred.
    #[error("I/O error: {0}")]
    IOError(#[from] std::io::Error),
    /// TOML serialization failed.
    #[error("failed to serialize config: {0}")]
    SerializationError(#[from] toml::ser::Error),
    /// TOML deserialization failed.
    #[error("failed to parse config: {0}")]
    DeserializationError(#[from] toml::de::Error),
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Project {
    pub title: String,
    pub database_name: String,
}
