use crate::types::{FunctionParam, RouteInfo, StructField, TypeInfo, TypeRegistry};
use anyhow::Result;
use syn::{
    Attribute, Fields, FnArg, GenericArgument, Item, ItemFn, ItemStruct, Pat, PathArguments,
    ReturnType, Type, TypePath,
};

/// Analyze items and extract route information
pub fn analyze_items(items: &[&Item]) -> Result<(Vec<RouteInfo>, TypeRegistry)> {
    let mut routes = Vec::new();
    let mut type_registry = TypeRegistry::new();

    // First pass: collect all struct definitions
    for item in items {
        if let Item::Struct(struct_item) = item {
            if let Some(type_info) = extract_struct_info(struct_item) {
                type_registry.register(struct_item.ident.to_string(), type_info);
            }
        }
    }

    // Second pass: extract routes
    for item in items {
        if let Item::Fn(fn_item) = item {
            if let Some(route_info) = extract_route_info(fn_item, &type_registry)? {
                routes.push(route_info);
            }
        }
    }

    Ok((routes, type_registry))
}

/// Extract route information from a function with #[axumhandler] attribute
fn extract_route_info(fn_item: &ItemFn, type_registry: &TypeRegistry) -> Result<Option<RouteInfo>> {
    // Look for #[axumhandler] attribute
    let axum_attr = fn_item
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("axumhandler"));

    let Some(axum_attr) = axum_attr else {
        return Ok(None);
    };

    // Parse the attribute arguments
    let (path, method) = parse_axumhandler_attr(axum_attr)?;

    // Extract function name
    let function_name = fn_item.sig.ident.to_string();

    // Extract input parameters
    let inputs = extract_function_params(&fn_item.sig.inputs, type_registry);

    // Extract return type
    let return_type = extract_return_type(&fn_item.sig.output, type_registry);

    Ok(Some(RouteInfo {
        path,
        method,
        function_name,
        inputs,
        return_type,
    }))
}

/// Parse #[axumhandler(path = "...", method = "...")] attribute
fn parse_axumhandler_attr(attr: &Attribute) -> Result<(String, String)> {
    let mut path = None;
    let mut method = "POST".to_string(); // Default method

    // Parse the attribute tokens
    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("path") {
            let value: syn::LitStr = meta.value()?.parse()?;
            path = Some(value.value());
            Ok(())
        } else if meta.path.is_ident("method") {
            let value: syn::LitStr = meta.value()?.parse()?;
            method = value.value();
            Ok(())
        } else {
            Ok(())
        }
    })?;

    let path = path.ok_or_else(|| anyhow::anyhow!("Missing 'path' in axumhandler attribute"))?;

    Ok((path, method))
}

/// Extract function parameters
fn extract_function_params(
    inputs: &syn::punctuated::Punctuated<FnArg, syn::token::Comma>,
    type_registry: &TypeRegistry,
) -> Vec<FunctionParam> {
    inputs
        .iter()
        .filter_map(|arg| {
            if let FnArg::Typed(pat_type) = arg {
                if let Pat::Ident(pat_ident) = &*pat_type.pat {
                    let name = pat_ident.ident.to_string();
                    let type_info = parse_type(&pat_type.ty, type_registry);
                    return Some(FunctionParam { name, type_info });
                }
            }
            None
        })
        .collect()
}

/// Extract return type from function signature
fn extract_return_type(output: &ReturnType, type_registry: &TypeRegistry) -> TypeInfo {
    match output {
        ReturnType::Default => TypeInfo::Unit,
        ReturnType::Type(_, ty) => parse_type(ty, type_registry),
    }
}

/// Parse a Rust type into TypeInfo
fn parse_type(ty: &Type, type_registry: &TypeRegistry) -> TypeInfo {
    match ty {
        Type::Path(type_path) => parse_type_path(type_path, type_registry),
        Type::Reference(type_ref) => parse_type(&type_ref.elem, type_registry),
        Type::Tuple(tuple) => {
            if tuple.elems.is_empty() {
                TypeInfo::Unit
            } else {
                TypeInfo::Unknown("tuple".to_string())
            }
        }
        _ => TypeInfo::Unknown("unknown type".to_string()),
    }
}

/// Parse a type path (e.g., String, Vec<T>, Result<T, E>)
fn parse_type_path(type_path: &TypePath, type_registry: &TypeRegistry) -> TypeInfo {
    let segment = type_path.path.segments.last();
    let Some(segment) = segment else {
        return TypeInfo::Unknown("empty path".to_string());
    };

    let type_name = segment.ident.to_string();

    match type_name.as_str() {
        "Vec" => {
            if let PathArguments::AngleBracketed(args) = &segment.arguments {
                if let Some(GenericArgument::Type(inner_ty)) = args.args.first() {
                    return TypeInfo::Vec(Box::new(parse_type(inner_ty, type_registry)));
                }
            }
            TypeInfo::Unknown("Vec without type parameter".to_string())
        }
        "Option" => {
            if let PathArguments::AngleBracketed(args) = &segment.arguments {
                if let Some(GenericArgument::Type(inner_ty)) = args.args.first() {
                    return TypeInfo::Option(Box::new(parse_type(inner_ty, type_registry)));
                }
            }
            TypeInfo::Unknown("Option without type parameter".to_string())
        }
        "Result" => {
            if let PathArguments::AngleBracketed(args) = &segment.arguments {
                if let Some(GenericArgument::Type(ok_ty)) = args.args.first() {
                    return TypeInfo::Result(Box::new(parse_type(ok_ty, type_registry)));
                }
            }
            TypeInfo::Unknown("Result without type parameters".to_string())
        }
        _ => {
            // Check if it's a primitive or registered type
            if is_primitive(&type_name) {
                TypeInfo::Primitive(type_name)
            } else if type_registry.get(&type_name).is_some() {
                TypeInfo::Struct {
                    name: type_name.clone(),
                    fields: vec![], // Fields are stored in registry
                }
            } else {
                TypeInfo::Primitive(type_name) // Treat as primitive and let registry handle it
            }
        }
    }
}

/// Check if a type name is a primitive
fn is_primitive(name: &str) -> bool {
    matches!(
        name,
        "String"
            | "str"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "f32"
            | "f64"
            | "bool"
            | "usize"
            | "isize"
            | "RecordId"
    )
}

/// Extract struct information
fn extract_struct_info(struct_item: &ItemStruct) -> Option<TypeInfo> {
    let name = struct_item.ident.to_string();

    let fields = match &struct_item.fields {
        Fields::Named(fields_named) => fields_named
            .named
            .iter()
            .filter_map(|field| {
                let field_name = field.ident.as_ref()?.to_string();
                let type_info = parse_type(&field.ty, &TypeRegistry::new());
                let serde_rename = extract_serde_rename(&field.attrs);
                let optional = matches!(type_info, TypeInfo::Option(_));

                Some(StructField {
                    name: field_name,
                    type_info,
                    serde_rename,
                    optional,
                })
            })
            .collect(),
        _ => return None, // Skip tuple structs and unit structs
    };

    Some(TypeInfo::Struct { name, fields })
}

/// Extract serde rename attribute from field
fn extract_serde_rename(attrs: &[Attribute]) -> Option<String> {
    for attr in attrs {
        if attr.path().is_ident("serde") {
            let mut rename = None;
            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("rename") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    rename = Some(value.value());
                }
                Ok(())
            });
            if rename.is_some() {
                return rename;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_struct() {
        let code = r#"
            #[derive(Serialize, Deserialize)]
            struct Brand {
                brand_name: String,
            }
        "#;

        let file: syn::File = syn::parse_str(code).unwrap();
        if let Item::Struct(s) = &file.items[0] {
            let type_info = extract_struct_info(s).unwrap();
            if let TypeInfo::Struct { name, fields } = type_info {
                assert_eq!(name, "Brand");
                assert_eq!(fields.len(), 1);
                assert_eq!(fields[0].name, "brand_name");
            } else {
                panic!("Expected struct type");
            }
        }
    }

    #[test]
    fn test_parse_serde_rename() {
        let code = r#"
            struct Foo {
                #[serde(rename = "type")]
                product_type: String,
            }
        "#;

        let file: syn::File = syn::parse_str(code).unwrap();
        if let Item::Struct(s) = &file.items[0] {
            let type_info = extract_struct_info(s).unwrap();
            if let TypeInfo::Struct { fields, .. } = type_info {
                assert_eq!(fields[0].serde_rename, Some("type".to_string()));
            }
        }
    }
}
