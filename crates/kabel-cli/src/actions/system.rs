use super::ActionResult;

pub fn init() -> ActionResult {
    kabel_core::db::open()?;

    println!("Ensured project files exist.");
    Ok(())
}
