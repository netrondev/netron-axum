use anyhow::Result;
use clap::Parser;
use netron_axum_ts::{generate_from_file, GeneratorConfig};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "netron-axum-ts",
    about = "Generate TypeScript tRPC routers from Rust #[axumhandler] routes",
    version
)]
struct Args {
    /// Input Rust source file containing #[axumhandler] routes
    #[arg(short, long, value_name = "FILE")]
    input: PathBuf,

    /// Output TypeScript file path
    #[arg(short, long, value_name = "FILE")]
    output: PathBuf,

    /// Base URL for the Rust API backend
    #[arg(long, default_value = "http://localhost:4000")]
    api_url: String,

    /// Name for the generated tRPC router
    #[arg(long)]
    router_name: Option<String>,
}

fn main() -> Result<()> {
    let args = Args::parse();

    // Validate input file exists
    if !args.input.exists() {
        anyhow::bail!("Input file does not exist: {}", args.input.display());
    }

    if !args.input.is_file() {
        anyhow::bail!("Input path is not a file: {}", args.input.display());
    }

    // Ensure output directory exists
    if let Some(parent) = args.output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    // Derive router name from filename if not provided
    let router_name = args.router_name.unwrap_or_else(|| {
        args.input
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| format!("{}Router", s))
            .unwrap_or_else(|| "generatedRouter".to_string())
    });

    let source_file = args
        .input
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();

    let config = GeneratorConfig {
        api_url: args.api_url,
        router_name,
        source_file,
    };

    println!("Generating TypeScript tRPC router...");
    println!("  Input:  {}", args.input.display());
    println!("  Output: {}", args.output.display());
    println!();

    generate_from_file(&args.input, &args.output, config)?;

    println!();
    println!("✨ Generation complete!");

    Ok(())
}
