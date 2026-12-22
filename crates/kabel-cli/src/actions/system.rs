use kabel_core::storage::config::Config;

use super::ActionResult;

pub fn init() -> ActionResult {
    let config = if Config::exists()? {
        Config::load()?
    } else {
        let config = Config::default();
        config.save()?;
        config
    };
    _ = config.open_database(None)?;

    println!("Ensured project files exist.");
    Ok(())
}
