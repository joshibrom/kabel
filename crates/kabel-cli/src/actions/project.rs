use kabel_core::storage::{config::Config, project::Project};

use super::ActionResult;

pub fn init(project_name: Option<String>) -> ActionResult {
    let config = Config::init(project_name.as_deref())?;
    println!(
        "Initialized configuration with default project '{}'.",
        config.default_project
    );
    Ok(())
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
