use kabel_core::storage::config::Config;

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
    let project = config.create_project(&project_name)?;
    println!("Created project '{}'.", project.title);

    Ok(())
}

pub fn set_default(project_name: String) -> ActionResult {
    let mut config = Config::load()?;
    let project = config.use_project(&project_name)?;
    println!("Project '{}' set as default project.", project.title);

    Ok(())
}

pub fn delete(project_name: String) -> ActionResult {
    let mut config = Config::load()?;
    let project = config.delete_project(&project_name)?;
    println!("Deleted project '{}' and its files.", project.title);

    Ok(())
}

pub fn list() -> ActionResult {
    let config = Config::load()?;
    let projects = config.list_projects();
    let key_len = projects
        .iter()
        .map(|pm| pm.key.len())
        .max()
        .unwrap_or_default();
    for pm in projects {
        println!(
            "{} {:<key_len$} {}",
            if pm.is_default { '*' } else { ' ' },
            pm.key,
            pm.project.title
        );
    }

    Ok(())
}
