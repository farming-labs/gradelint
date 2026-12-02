use clap::Parser;

/// Test that RL task graders can't be fooled.
#[derive(Parser)]
#[command(name = "gradelint", version, about)]
struct Cli {}

fn main() {
    Cli::parse();
}
