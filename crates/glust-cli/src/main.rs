//! Glust — compile Gleam to native Rust binaries.

use std::path::PathBuf;

use anyhow::Result;
use camino::Utf8PathBuf;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "glust")]
#[command(about = "Gleam transpiler to native targets")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse a Gleam file and print the generated Rust to stdout
    Parse {
        /// Path to the .gleam file
        path: PathBuf,
    },
    /// Build the Gleam package to native code
    Build {
        /// Path to the project directory (default: current directory)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Build in release mode
        #[arg(long)]
        release: bool,
    },
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { path } => {
            let non_utf8 = path.clone();
            let path = Utf8PathBuf::from_path_buf(path)
                .map_err(|_| anyhow::anyhow!("path is not valid UTF-8: {non_utf8:?}"))?;
            let parsed = glust_parser::parse_file(&path)?;
            let rust = glust_codegen::generate_module(&parsed.module)?;
            print!("{rust}");
            Ok(())
        }
        Commands::Build { path, release } => {
            let _ = release;
            let _ = path;
            anyhow::bail!("`glust build` is not implemented yet; use `glust parse`")
        }
    }
}
