//! User configuration persistence and project registry management.

use std::{collections::HashMap, path::PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::{
    db::DatabaseError,
    storage::project::{Project, ProjectMetadata},
};

/// Application-wide configuration stored in `config.toml`.
#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    pub default_project: String,
    pub projects: HashMap<String, Project>,
}

impl Config {
    /// Creates an initial config whose `default_project` is `name`.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `name` is invalid.
    pub fn with_default_project(name: &str) -> Result<Self, ConfigError> {
        let (id, project) = Project::create(name)?;
        Ok(Self {
            default_project: id.clone(),
            projects: HashMap::from([(id, project)]),
        })
    }

    /// Looks up a configured project by ID or name, falling back to `default_project`.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `project_id` is invalid, or
    /// [`ConfigError::ProjectDNE`] if the target project is not configured.
    pub fn project(&self, project_id: Option<&str>) -> Result<&Project, ConfigError> {
        let id = project_id.unwrap_or(&self.default_project);
        self.projects
            .get(Project::normalize_id(id)?.as_str())
            .ok_or_else(|| ConfigError::ProjectDNE(id.to_owned()))
    }

    /// Opens (and initializes/migrates if new) the database for `project_id` or `default_project`.
    ///
    /// ## Errors
    ///
    /// Returns a [`ConfigError`] if the project does not exist or opening its database fails.
    pub fn open_database(&self, project_id: Option<&str>) -> Result<Connection, ConfigError> {
        self.project(project_id)?.open_database()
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

    /// Initializes configuration and the default project database.
    ///
    /// If no configuration exists yet, creates one using `project_name` (or the
    /// built-in default `"shop"`) as the default project, initializes its
    /// database, and writes `config.toml`.
    ///
    /// If configuration already exists and `project_name` is `None`, loads the
    /// existing configuration and ensures the default project's database is
    /// initialized and up to date.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::AlreadyInitialized`] if configuration already
    /// exists and a `project_name` was provided, or a [`ConfigError`] if
    /// validation, database initialization, or file I/O fails.
    pub fn init(project_name: Option<&str>) -> Result<Self, ConfigError> {
        if !Self::exists()? {
            let config = match project_name {
                Some(name) => Config::with_default_project(name)?,
                None => Config::default(),
            };
            config.open_database(None)?;
            config.save()?;
            return Ok(config);
        }

        match project_name {
            Some(_) => Err(ConfigError::AlreadyInitialized),
            None => {
                let config = Self::load()?;
                config.open_database(None)?;
                Ok(config)
            }
        }
    }

    /// Creates a new project, initializes its database, and persists the updated config.
    ///
    /// If saving `config.toml` fails after insertion, the new project entry is
    /// removed from `self.projects` before returning the error.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `project_name` is invalid,
    /// [`ConfigError::ProjectAlreadyExists`] if a project with the normalized ID
    /// already exists, or a [`ConfigError`] if database initialization or saving fails.
    pub fn create_project(&mut self, project_name: &str) -> Result<Project, ConfigError> {
        let (id, project) = Project::create(project_name)?;

        if let Some(project) = self.projects.get(&id) {
            return Err(ConfigError::ProjectAlreadyExists(project.title.clone()));
        }

        project.open_database()?;
        self.projects.insert(id.clone(), project.clone());
        match self.save() {
            Ok(_) => Ok(project),
            Err(err) => {
                self.projects.remove(&id);
                Err(err)
            }
        }
    }

    /// Sets the active `default_project` to `project_name` and persists `config.toml`.
    ///
    /// Restores the previous `default_project` in memory if saving fails.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `project_name` is invalid,
    /// [`ConfigError::ProjectDNE`] if no matching project exists, or a
    /// [`ConfigError`] if saving fails.
    pub fn use_project(&mut self, project_name: &str) -> Result<Project, ConfigError> {
        let id = Project::normalize_id(project_name)?;
        let project = self.project(Some(&id))?.to_owned();

        let current_default = self.default_project.clone();
        self.default_project = id;
        match self.save() {
            Ok(_) => Ok(project),
            Err(err) => {
                self.default_project = current_default;
                Err(err)
            }
        }
    }

    /// Removes `project_name` from the config, persists `config.toml`, and
    /// deletes its database file if present.
    ///
    /// Refuses to delete the active `default_project`. Restores the entry in
    /// `self.projects` if saving fails before touching the database file.
    ///
    /// ## Errors
    ///
    /// Returns [`ConfigError::InvalidProjectName`] if `project_name` is invalid,
    /// [`ConfigError::CannotDeleteDefaultProject`] if `project_name` is the
    /// current default project, [`ConfigError::ProjectDNE`] if it is not found,
    /// or a [`ConfigError`] if saving or removing the database file fails.
    pub fn delete_project(&mut self, project_name: &str) -> Result<Project, ConfigError> {
        let id = Project::normalize_id(project_name)?;
        // Ensure that the user cannot delete the default project and leave a dangling reference
        if id == self.default_project {
            return Err(ConfigError::CannotDeleteDefaultProject(id));
        }

        match self.projects.remove(&id) {
            Some(project) => match self.save() {
                Ok(_) => {
                    project.delete_database_if_exists()?;
                    Ok(project)
                }
                Err(err) => {
                    self.projects.insert(id.clone(), project.clone());
                    Err(err)
                }
            },
            None => Err(ConfigError::ProjectDNE(id)),
        }
    }

    /// Returns all configured projects sorted deterministically by project key.
    pub fn list_projects(&self) -> Vec<ProjectMetadata> {
        let mut projects: Vec<_> = self
            .projects
            .iter()
            .map(|(k, v)| ProjectMetadata {
                key: k.to_owned(),
                is_default: k.eq(&self.default_project),
                project: v.to_owned(),
            })
            .collect();
        projects.sort_by(|a, b| a.key.cmp(&b.key));
        projects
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

/// Errors returned when loading, mutating, or saving [`Config`].
#[derive(thiserror::Error, Debug)]
pub enum ConfigError {
    /// No config file exists yet.
    #[error("configuration has not been initialized")]
    NotInitialized,
    /// The config file already exists.
    #[error("configuration already initialized")]
    AlreadyInitialized,
    /// The given default project does not exist in the map of projects.
    #[error("default project '{0}' is not defined in configured projects")]
    DefaultProjectNotDefined(String),
    /// Deleting the currently active default project is disallowed.
    #[error("cannot delete default project '{0}'")]
    CannotDeleteDefaultProject(String),
    /// A project is referenced that does not exist.
    #[error("project '{0}' does not exist")]
    ProjectDNE(String),
    /// A project being created already exists
    #[error("project '{0}' already exists in project list")]
    ProjectAlreadyExists(String),
    /// A supplied project name cannot be used as a valid project ID/filename.
    #[error("invalid project name '{0}'")]
    InvalidProjectName(String),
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
