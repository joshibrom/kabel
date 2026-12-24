use kabel_core::storage::{
    config::{Config, ConfigError},
    project::Project,
};

use super::ActionResult;

pub fn init(project_name: Option<String>) -> ActionResult {
    if !Config::exists()? {
        let config = match project_name.as_deref() {
            Some(name) => Config::with_default_project(name)?,
            None => Config::default(),
        };
        config.open_database(None)?;
        config.save()?;
        println!(
            "Initialized configuration with default project '{}'.",
            config.default_project
        );
        return Ok(());
    }

    match project_name {
        Some(_) => Err(ConfigError::AlreadyInitialized.into()),
        None => Ok(()),
    }
}

pub fn create(project_name: String) -> ActionResult {
    let mut config = Config::load()?;
    let id = Project::normalize_id(&project_name)?;

    if let Some(project) = config.projects.get(&id) {
        project.open_database()?;
        println!("Ensured project '{id}' exists");
    } else {
        let (normalized_id, project) = Project::create(&project_name)?;
        project.open_database()?;
        config.projects.insert(normalized_id, project);
        config.save()?;
        println!("Created project '{id}'");
    }

    Ok(())
}
