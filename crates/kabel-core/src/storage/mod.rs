//! Storage persistence subsystem.

use std::path::PathBuf;

use directories::ProjectDirs;

use crate::{
    db::Connection,
    storage::config::{Config, ConfigError},
};

pub mod config;
pub mod project;

/// Returns OS-standard application directories for `kabel`, if available.
pub fn get_project_dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("dev", "joshibrom", "kabel")
}

/// Resolves the filesystem path for a project's SQLite database file.
///
/// ## Errors
///
/// Returns [`ConfigError::ProjectDirsNotFound`] if the user data directory
/// cannot be determined.
fn project_db_path(database_name: &str) -> Result<PathBuf, ConfigError> {
    let base = get_project_dirs()
        .ok_or(ConfigError::ProjectDirsNotFound)?
        .data_dir()
        .to_owned();
    Ok(base.join("projects").join(database_name))
}

fn select_project<'a>(project: Option<&'a str>, env_project: Option<&'a str>) -> Option<&'a str> {
    let env_non_empty = env_project.filter(|value| !value.is_empty());
    project.or(env_non_empty)
}

/// Opens the target database according to precedence:
/// explicit `project` > `KABEL_PROJECT` env var > configured default project.
///
/// ## Errors
///
/// Returns a [`ConfigError`] if config loading, project lookup, or opening the
/// SQLite database fails.
pub fn open_database(project: Option<&str>) -> Result<Connection, ConfigError> {
    let env_project = std::env::var("KABEL_PROJECT").ok();
    let selected = select_project(project, env_project.as_deref());
    Config::load()?.open_database(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_project_prefers_explicit_arg_then_non_empty_env() {
        assert_eq!(select_project(Some("garage"), Some("shop")), Some("garage"));
        assert_eq!(select_project(None, Some("shop")), Some("shop"));
        assert_eq!(select_project(None, Some("")), None);
        assert_eq!(select_project(None, None), None);
    }
}
