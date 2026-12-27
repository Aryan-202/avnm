use avnm::cli::{args::Cli, commands};
use clap::Parser;

fn main() {
    let cli = Cli::parse();
    commands::run(cli.command);
}