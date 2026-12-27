use avnm::cli::{args::Cli};
use clap::Parser;

fn main() {
    let cli = Cli::parse();
    match cli.command {
        Some(cmd) => avnm::cli::commands::run(cmd),
        None => avnm::cli::commands::handle_dashboard(),
    }
}