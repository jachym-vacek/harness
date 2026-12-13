use std::path::PathBuf;

use clap::Parser;

/// A minimal coding agent for the terminal.
///
/// Tools run without asking for confirmation, with your permissions.
#[derive(Debug, Parser)]
#[command(version)]
pub struct Cli {
    /// Run a single prompt and exit instead of starting a conversation
    #[arg(short, long)]
    pub prompt: Option<String>,

    /// Model to use instead of the one in the config file
    #[arg(short, long)]
    pub model: Option<String>,

    /// Config file to use instead of searching for one
    #[arg(short, long, value_name = "FILE")]
    pub config: Option<PathBuf>,
}
