use clap::Parser;

use crate::cmd::{Cli, Commands};

pub mod actions;
pub mod cmd;

fn main() {
    let cli = Cli::parse();

    if let Err(err) = run(cli) {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

/// Dispatches parsed CLI commands to their respective action handlers
///
/// ## Errors
///
/// Returns an error if the executed command action fails.
fn run(cli: Cli) -> actions::ActionResult {
    match cli.command {
        Commands::Init => actions::system::init(),
    }
}
