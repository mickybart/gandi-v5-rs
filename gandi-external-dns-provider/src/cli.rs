use clap::Parser;

#[derive(Parser)]
pub(crate) struct Cli {
    /// Path to the YAML configuration file.
    #[arg(short, long, value_name = "FILE")]
    pub(crate) config: String,
}
