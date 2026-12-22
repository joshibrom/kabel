//! Storage persistence subsystem.

use directories::ProjectDirs;

pub mod config;

pub fn get_project_dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("dev", "joshibrom", "kabel")
}
