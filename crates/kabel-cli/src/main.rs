use clap::Parser;

use crate::{
    actions::ActionResult,
    cmd::{Cli, Commands, PanelCommand},
};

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
fn run(cli: Cli) -> ActionResult {
    match cli.command {
        Commands::Init => actions::system::init(),
        Commands::Panel(pc) => run_cmd_panel(pc),
    }
}

#[inline]
fn run_cmd_panel(pc: PanelCommand) -> ActionResult {
    match pc {
        PanelCommand::Add(args) => actions::panel::add(*args),
        PanelCommand::List { panel_id } => todo!(),
        PanelCommand::Show { panel_id } => todo!(),
        PanelCommand::Update { panel_id } => todo!(),
        PanelCommand::Delete { panel_id } => todo!(),
    }
}
