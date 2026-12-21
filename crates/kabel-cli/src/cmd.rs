use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "kabel",
    version,
    about = "Tracking system for electrical wiring"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    #[command(about = "Initialize database and other required files")]
    Init,
}
