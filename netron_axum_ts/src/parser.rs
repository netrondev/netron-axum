use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use syn::{File, Item};

/// Parse a Rust source file and return the syntax tree
pub fn parse_file(path: &Path) -> Result<File> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read file: {}", path.display()))?;

    syn::parse_file(&content)
        .with_context(|| format!("Failed to parse Rust file: {}", path.display()))
}

/// Find all items in a file (functions, structs, enums, etc.)
pub fn extract_items(file: &File) -> Vec<&Item> {
    file.items.iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_file() {
        let code = r#"
            struct Foo {
                bar: String,
            }

            fn test() -> String {
                "hello".to_string()
            }
        "#;

        let file = syn::parse_file(code).unwrap();
        let items = extract_items(&file);
        assert_eq!(items.len(), 2);
    }
}
