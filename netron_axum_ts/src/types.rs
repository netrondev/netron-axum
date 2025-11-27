use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Information about a route extracted from Rust code
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteInfo {
    /// The HTTP path (e.g., "/api/brands")
    pub path: String,
    /// The HTTP method (e.g., "GET", "POST")
    pub method: String,
    /// The name of the handler function
    pub function_name: String,
    /// Input parameters
    pub inputs: Vec<FunctionParam>,
    /// Return type information
    pub return_type: TypeInfo,
}

/// Information about a function parameter
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionParam {
    /// Parameter name
    pub name: String,
    /// Parameter type
    pub type_info: TypeInfo,
}

/// Represents a Rust type and its TypeScript equivalent
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TypeInfo {
    /// Simple types: String, i32, bool, etc.
    Primitive(String),
    /// Vec<T>
    Vec(Box<TypeInfo>),
    /// Option<T>
    Option(Box<TypeInfo>),
    /// Result<T, E> - we only care about the Ok type
    Result(Box<TypeInfo>),
    /// Custom struct with fields
    Struct {
        name: String,
        fields: Vec<StructField>,
    },
    /// Unit type ()
    Unit,
    /// Unknown or complex type (fallback)
    Unknown(String),
}

/// Information about a struct field
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructField {
    /// Field name in Rust
    pub name: String,
    /// Field type
    pub type_info: TypeInfo,
    /// Serde rename attribute (if any)
    pub serde_rename: Option<String>,
    /// Whether field is optional
    pub optional: bool,
}

/// Collected type definitions from the codebase
#[derive(Debug, Clone, Default)]
pub struct TypeRegistry {
    /// Map of type name to type definition
    pub types: HashMap<String, TypeInfo>,
}

impl TypeRegistry {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
        }
    }

    pub fn register(&mut self, name: String, type_info: TypeInfo) {
        self.types.insert(name, type_info);
    }

    pub fn get(&self, name: &str) -> Option<&TypeInfo> {
        self.types.get(name)
    }
}

impl TypeInfo {
    /// Convert TypeInfo to a Zod schema string
    pub fn to_zod_schema(&self, registry: &TypeRegistry) -> String {
        match self {
            TypeInfo::Primitive(p) => match p.as_str() {
                "String" | "str" => "z.string()".to_string(),
                "i32" | "i64" | "u32" | "u64" | "f32" | "f64" | "usize" | "isize" => {
                    "z.number()".to_string()
                }
                "bool" => "z.boolean()".to_string(),
                "RecordId" => "z.any()".to_string(), // SurrealDB RecordId is a complex object
                other => {
                    // Check if it's a registered custom type
                    if registry.get(other).is_some() {
                        return format!("{}Schema", other);
                    }
                    format!("z.any() /* unknown primitive: {} */", other)
                }
            },
            TypeInfo::Vec(inner) => {
                format!("z.array({})", inner.to_zod_schema(registry))
            }
            TypeInfo::Option(inner) => {
                format!("{}.nullable()", inner.to_zod_schema(registry))
            }
            TypeInfo::Result(inner) => inner.to_zod_schema(registry),
            TypeInfo::Struct { name, .. } => {
                format!("{}Schema", name)
            }
            TypeInfo::Unit => "z.void()".to_string(),
            TypeInfo::Unknown(s) => format!("z.any() /* unknown: {} */", s),
        }
    }

    /// Generate a full Zod schema definition for a struct
    pub fn to_zod_schema_definition(&self, name: &str, registry: &TypeRegistry) -> Option<String> {
        match self {
            TypeInfo::Struct { fields, .. } => {
                let field_schemas: Vec<String> = fields
                    .iter()
                    .map(|field| {
                        let field_name = field.serde_rename.as_ref().unwrap_or(&field.name);
                        let schema = field.type_info.to_zod_schema(registry);
                        let schema = if field.optional {
                            format!("{}.optional()", schema)
                        } else {
                            schema
                        };
                        format!("  {}: {},", field_name, schema)
                    })
                    .collect();

                Some(format!(
                    "export const {}Schema = z.object({{\n{}\n}});",
                    name,
                    field_schemas.join("\n")
                ))
            }
            _ => None,
        }
    }

    /// Convert TypeInfo to a TypeScript type string
    pub fn to_typescript_type(&self, registry: &TypeRegistry) -> String {
        match self {
            TypeInfo::Primitive(p) => match p.as_str() {
                "String" | "str" => "string".to_string(),
                "i32" | "i64" | "u32" | "u64" | "f32" | "f64" | "usize" | "isize" => {
                    "number".to_string()
                }
                "bool" => "boolean".to_string(),
                "RecordId" => "string".to_string(),
                other => {
                    if registry.get(other).is_some() {
                        return other.to_string();
                    }
                    format!("any /* unknown: {} */", other)
                }
            },
            TypeInfo::Vec(inner) => {
                format!("{}[]", inner.to_typescript_type(registry))
            }
            TypeInfo::Option(inner) => {
                format!("{} | null", inner.to_typescript_type(registry))
            }
            TypeInfo::Result(inner) => inner.to_typescript_type(registry),
            TypeInfo::Struct { name, .. } => name.clone(),
            TypeInfo::Unit => "void".to_string(),
            TypeInfo::Unknown(s) => format!("any /* {} */", s),
        }
    }
}
