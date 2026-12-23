use kabel_core::storage::{config::Config, project::Project};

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

    let mut config = Config::load()?;
    let id = match project_name.as_deref() {
        Some(name) => Project::normalize_id(name)?,
        None => config.default_project.clone(),
    };

    if let Some(project) = config.projects.get(&id) {
        project.open_database()?;
    } else {
        let raw_name = project_name.as_deref().unwrap_or(&id);
        let (normalized_id, project) = Project::create(raw_name)?;
        project.open_database()?;
        config.projects.insert(normalized_id, project);
        config.save()?;
    }

    println!("Ensured project '{id}' exists.");
    Ok(())
}
