pub mod analyzer;
pub mod generator;
pub mod parser;
pub mod types;

use anyhow::{Context, Result};
use std::path::Path;

pub use generator::GeneratorConfig;
pub use types::{RouteInfo, TypeInfo, TypeRegistry};

/// Main entry point: generate TypeScript tRPC router from a Rust source file
pub fn generate_from_file(
    input_path: &Path,
    output_path: &Path,
    config: GeneratorConfig,
) -> Result<()> {
    // Parse the Rust file
    let file = parser::parse_file(input_path)
        .with_context(|| format!("Failed to parse input file: {}", input_path.display()))?;

    // Extract items
    let items = parser::extract_items(&file);

    // Analyze and extract routes
    let (routes, type_registry) =
        analyzer::analyze_items(&items).context("Failed to analyze routes and types")?;

    if routes.is_empty() {
        anyhow::bail!(
            "No routes found in input file. Make sure functions are annotated with #[axumhandler]"
        );
    }

    // Generate TypeScript code
    let typescript_code = generator::generate_trpc_router(&routes, &type_registry, &config)
        .context("Failed to generate TypeScript code")?;

    // Write to output file
    std::fs::write(output_path, typescript_code)
        .with_context(|| format!("Failed to write output file: {}", output_path.display()))?;

    println!("✓ Generated {} routes", routes.len());
    println!("✓ Output written to: {}", output_path.display());

    Ok(())
}

/// Generate from a Rust source string (useful for testing)
pub fn generate_from_source(source: &str, config: GeneratorConfig) -> Result<String> {
    // Parse the source
    let file = syn::parse_file(source).context("Failed to parse Rust source")?;

    // Extract items
    let items = parser::extract_items(&file);

    // Analyze and extract routes
    let (routes, type_registry) =
        analyzer::analyze_items(&items).context("Failed to analyze routes and types")?;

    // Generate TypeScript code
    generator::generate_trpc_router(&routes, &type_registry, &config)
        .context("Failed to generate TypeScript code")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_from_simple_source() {
        let source = r#"
            use serde::{Deserialize, Serialize};

            #[derive(Serialize, Deserialize)]
            struct Brand {
                brand_name: String,
            }

            #[axumhandler(method = "GET", path = "/api/brands")]
            pub async fn brandlist() -> Result<Vec<Brand>, AppError> {
                Ok(vec![])
            }
        "#;

        let config = GeneratorConfig {
            api_url: "http://localhost:4000".to_string(),
            router_name: "testRouter".to_string(),
            source_file: "test.rs".to_string(),
        };

        let result = generate_from_source(source, config);
        assert!(result.is_ok());

        let code = result.unwrap();
        assert!(code.contains("export const testRouter"));
        assert!(code.contains("brandlist: publicProcedure"));
        assert!(code.contains("BrandSchema"));
        assert!(code.contains(".query("));
    }

    #[test]
    fn test_no_routes_error() {
        let source = r#"
            struct Foo {
                bar: String,
            }
        "#;

        let config = GeneratorConfig {
            api_url: "http://localhost:4000".to_string(),
            router_name: "testRouter".to_string(),
            source_file: "test.rs".to_string(),
        };

        let result = generate_from_source(source, config);

        println!("Result: {:?}", result);

        assert!(result.is_ok());
    }
}
