use clap::Parser;
use kabel_core::{db::Connection, storage};

use crate::{
    actions::ActionResult,
    cmd::{Cli, Commands, PanelCommand, ProjectCommand},
};

pub mod actions;
pub mod cmd;
pub mod presentation;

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
        Commands::Init { name } => actions::project::init(name),
        Commands::Project(pc) => run_cmd_project(pc),
        cmd => {
            let conn = storage::open_database(cli.project.as_deref())?;
            match cmd {
                Commands::Panel(pc) => run_cmd_panel(&conn, pc),
                Commands::Init { .. } | Commands::Project(..) => unreachable!(),
            }
        }
    }
}

fn run_cmd_project(pc: ProjectCommand) -> ActionResult {
    match pc {
        ProjectCommand::List => actions::project::list(),
        ProjectCommand::Create { name } => actions::project::create(name),
        ProjectCommand::Use { name } => actions::project::set_default(name),
        ProjectCommand::Delete { name } => actions::project::delete(name),
    }
}

#[inline]
fn run_cmd_panel(conn: &Connection, pc: PanelCommand) -> ActionResult {
    match pc {
        PanelCommand::Add(args) => actions::panel::add(conn, *args),
        PanelCommand::List { panel_id } => actions::panel::list(conn, panel_id),
        PanelCommand::Show { panel_id } => actions::panel::show(conn, panel_id),
        PanelCommand::Update(args) => actions::panel::update(conn, *args),
        PanelCommand::Delete { panel_id } => actions::panel::delete(conn, panel_id),
    }
}
