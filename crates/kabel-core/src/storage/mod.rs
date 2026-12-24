//! Storage persistence subsystem.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::{
    db::{self, Connection},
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

/// Opens the target database according to precedence:
/// explicit `db_path` > explicit `project` > `KABEL_PROJECT` env var > configured default project.
///
/// ## Errors
///
/// Returns a [`ConfigError`] if config loading, project lookup, or opening the
/// SQLite database fails.
pub fn open_database(
    project: Option<&str>,
    db_path: Option<&Path>,
) -> Result<Connection, ConfigError> {
    if let Some(path) = db_path {
        return Ok(db::open_path(path)?);
    }

    let env_project = std::env::var("KABEL_PROJECT")
        .ok()
        .filter(|value| !value.is_empty());
    let selected = project.or(env_project.as_deref());
    Config::load()?.open_database(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_database_with_explicit_db_path_bypasses_config() {
        let unique = format!(
            "kabel-storage-test-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let db_path = std::env::temp_dir().join(unique);

        let conn = open_database(None, Some(&db_path)).expect("explicit db path should open");
        drop(conn);

        assert!(db_path.exists());
        let _ = std::fs::remove_file(&db_path);
    }
}
