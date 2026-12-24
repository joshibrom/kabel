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
