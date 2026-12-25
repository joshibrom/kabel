use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "kabel",
    version,
    about = "Tracking system for electrical wiring"
)]
pub struct Cli {
    #[arg(long, global = true, help = "Project name from config to target")]
    pub project: Option<String>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    #[command(about = "Initialize database and other required files")]
    Init {
        #[arg(help = "Optionally create this project under a custom name")]
        name: Option<String>,
    },

    #[command(subcommand, about = "Manage projects")]
    Project(ProjectCommand),

    #[command(subcommand, about = "Manage panels and panel information")]
    Panel(PanelCommand),
}

#[derive(Subcommand, Debug)]
pub enum ProjectCommand {
    #[command(about = "List available projects")]
    List,
    #[command(about = "Create a new project")]
    Create {
        #[arg(help = "Name of the project to create")]
        name: String,
    },
    #[command(about = "Set a project as the default project")]
    Use {
        #[arg(help = "Name of the project to use as default")]
        name: String,
    },
    #[command(about = "Delete a project and its files")]
    Delete {
        #[arg(help = "Name of the project to delete")]
        name: String,
    },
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
    Update(Box<PanelUpdateCommandArgs>),
    #[command(
        about = "Delete a panel that has no branch circuits or downstream subpanels",
        long_about = "Delete a panel and any unused breakers installed in it. Fails if any breaker in the panel feeds a branch circuit or downstream subpanel."
    )]
    Delete {
        #[arg(help = "ID, code, or name of the panel to delete")]
        panel_id: String,
    },
}

#[derive(clap::Args, Debug)]
pub struct PanelAddCommandArgs {
    #[arg(
        short = 'p',
        long,
        help = "Mark this panel as a subpanel fed by a parent breaker ID"
    )]
    pub parent: Option<i64>,
    #[arg(
        short,
        long,
        help = "Short uppercase prefix for this panel (e.g. MAIN, SUB1)"
    )]
    pub code: String,
    #[arg(short, long, help = "Declare the name of this panel")]
    pub name: String,
    #[arg(short, long, help = "Area/zone tag for generated labels (e.g. SHOP)")]
    pub zone: Option<String>,
    #[arg(long = "amps", help = "Bus rating in amps of this panel")]
    pub bus_amps: u32,
    #[arg(
        long = "main-amps",
        help = "Main breaker rating in amps (omit for Main Lug Only)"
    )]
    pub main_amps: Option<u32>,
    #[arg(long, help = "Declare the number of slots in this panel")]
    pub slots: u32,
    #[arg(
        long = "pon",
        help = "Mark panel as supporting Plug-on Neutral (PoN) devices"
    )]
    pub plug_on_neutral: bool,
    #[arg(short, long, help = "Declare the location of this panel")]
    pub location: Option<String>,
    #[arg(long, help = "Add comments/notes about this panel")]
    pub notes: Option<String>,
}

#[derive(clap::Args, Debug)]
pub struct PanelUpdateCommandArgs {
    #[arg(help = "ID, code, or name of the panel to update")]
    pub panel_id: String,
    #[arg(
        short = 'p',
        long,
        conflicts_with = "top_level",
        help = "Set parent feeder breaker ID (converts to or moves a subpanel)"
    )]
    pub parent: Option<i64>,
    #[arg(
        long = "top-level",
        conflicts_with = "parent",
        help = "Detach from parent breaker and make this a top-level panel"
    )]
    pub top_level: bool,
    #[arg(
        short,
        long,
        help = "Update short uppercase prefix (e.g. MAIN, SUB1)"
    )]
    pub code: Option<String>,
    #[arg(short, long, help = "Update the name of this panel")]
    pub name: Option<String>,
    #[arg(
        short,
        long,
        conflicts_with = "clear_zone",
        help = "Update area/zone tag for generated labels (e.g. SHOP)"
    )]
    pub zone: Option<String>,
    #[arg(
        long = "clear-zone",
        conflicts_with = "zone",
        help = "Clear the panel's area/zone tag"
    )]
    pub clear_zone: bool,
    #[arg(long = "amps", help = "Update bus rating in amps of this panel")]
    pub bus_amps: Option<u32>,
    #[arg(
        long = "main-amps",
        conflicts_with = "mlo",
        help = "Update main breaker rating in amps"
    )]
    pub main_amps: Option<u32>,
    #[arg(
        long = "mlo",
        conflicts_with = "main_amps",
        help = "Clear main breaker rating (mark as Main Lug Only)"
    )]
    pub mlo: bool,
    #[arg(long, help = "Update the number of slots in this panel")]
    pub slots: Option<u32>,
    #[arg(
        long = "pon",
        conflicts_with = "no_pon",
        help = "Enable Plug-on Neutral (PoN) support"
    )]
    pub pon: bool,
    #[arg(
        long = "no-pon",
        conflicts_with = "pon",
        help = "Disable Plug-on Neutral (PoN) support"
    )]
    pub no_pon: bool,
    #[arg(
        short,
        long,
        conflicts_with = "clear_location",
        help = "Update the physical location of this panel"
    )]
    pub location: Option<String>,
    #[arg(
        long = "clear-location",
        conflicts_with = "location",
        help = "Clear the panel's physical location"
    )]
    pub clear_location: bool,
    #[arg(
        long,
        conflicts_with = "clear_notes",
        help = "Update comments/notes about this panel"
    )]
    pub notes: Option<String>,
    #[arg(
        long = "clear-notes",
        conflicts_with = "notes",
        help = "Clear comments/notes on this panel"
    )]
    pub clear_notes: bool,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::Cli;

    #[test]
    fn verify_cli_configuration() {
        Cli::command().debug_assert();
    }
}
