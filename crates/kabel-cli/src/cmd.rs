use std::path::PathBuf;

use clap::{Parser, Subcommand, builder::TypedValueParser};

#[derive(Parser, Debug)]
#[command(
    name = "kabel",
    version,
    about = "Tracking system for electrical wiring"
)]
pub struct Cli {
    #[arg(
        long,
        global = true,
        conflicts_with = "db",
        help = "Project name from config to target"
    )]
    pub project: Option<String>,

    #[arg(
        long,
        global = true,
        help = "Path to a SQLite database file (bypasses project config)"
    )]
    pub db: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    #[command(about = "Initialize database and other required files")]
    Init,

    #[command(subcommand, about = "Manage panels and panel information")]
    Panel(PanelCommand),
}

#[derive(Subcommand, Debug)]
pub enum PanelCommand {
    #[command(about = "Create a new panel")]
    Add(Box<PanelAddCommandArgs>),
    #[command(about = "List panels and subpanels")]
    List {
        #[arg(help = "Optionally scope listing to children of a given panel")]
        panel_id: Option<String>,
    },
    #[command(about = "Display panel specs and downstream subpanels")]
    Show {
        #[arg(help = "ID of the panel to show information about")]
        panel_id: String,
    },
    #[command(about = "Update panel information")]
    Update {
        #[arg(help = "ID of the panel to update")]
        panel_id: String,
    },
    #[command(about = "Delete an empty/unused panel")]
    Delete {
        #[arg(help = "ID of the panel to delete")]
        panel_id: String,
    },
}

#[derive(clap::Args, Debug)]
pub struct PanelAddCommandArgs {
    #[arg(
        short = 'p',
        long,
        help = "Mark this panel as a subpanel with a given parent"
    )]
    pub parent: Option<String>,
    #[arg(
        short,
        long,
        help = "Define the ID of this panel (ID will otherwise be auto-generated)"
    )]
    pub id: Option<String>,
    #[arg(short, long, help = "Declare the name of this panel")]
    pub name: String,
    #[arg(long = "amps", help = "Declare the name of this panel")]
    pub bus_amps: u32,
    #[arg(long = "voltage", help = "Declare the voltage of this panel")]
    pub voltage: String,
    #[arg(long, help = "Declare the phases of this panel", value_parser = clap::builder::PossibleValuesParser::new(["1", "3"]).map(|s| s.parse::<u8>().unwrap()))]
    pub phases: u8,
    #[arg(long, help = "Declare the number of slots in this panel")]
    pub slots: u32,
    #[arg(short, long, help = "Declare the location of this panel")]
    pub location: Option<String>,
    #[arg(long, help = "Add comments/notes about this panel")]
    pub notes: Option<String>,
}
