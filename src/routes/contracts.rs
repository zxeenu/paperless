use std::{collections::BTreeSet, fs, io, path::Path};

use super::RouteContract;

/// Extracts the exported TypeScript type name from a declaration.
fn declaration_name(declaration: &str) -> Option<&str> {
    let declaration = declaration.trim();

    let declaration = declaration.strip_prefix("export ").unwrap_or(declaration);

    let declaration = declaration
        .strip_prefix("interface ")
        .or_else(|| declaration.strip_prefix("type "))?;

    declaration
        .split(|character: char| character.is_whitespace() || character == '<' || character == '{' || character == '=')
        .next()
}

/// Exports all registered route contracts to a TypeScript declaration file.
pub fn export(path: impl AsRef<Path>) -> io::Result<()> {
    let mut contracts: Vec<&RouteContract> = inventory::iter::<RouteContract>.into_iter().collect();

    // Ensure deterministic output.
    contracts.sort_by_key(|contract| (contract.method, contract.url));

    let mut declarations = BTreeSet::from([String::from(
        "export interface ValidationErrors {\n\
                 message: string;\n\
                 errors: Record<string, string[]>;\n\
             }",
    )]);

    let mut routes = String::new();

    for contract in contracts {
        let declaration = (contract.response)();

        let response_name = if declaration == "void" {
            "void".to_owned()
        } else {
            declaration_name(&declaration)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!(
                            "Could not extract TypeScript type name for {} {}",
                            contract.method, contract.url
                        ),
                    )
                })?
                .to_owned()
        };

        if declaration != "void" {
            declarations.insert(declaration);
        }

        let route_key = format!("{}.{}", contract.method, contract.url);

        let route_key = serde_json::to_string(&route_key).map_err(io::Error::other)?;

        routes.push_str(&format!(
            "    {route_key}: {{\n\
                 validation: {};\n\
                 response: {};\n\
            }};\n",
            contract.validation, response_name,
        ));
    }

    let mut output = String::from("// This file is generated. Do not edit manually.\n\n");

    for declaration in declarations {
        output.push_str(&declaration);
        output.push_str("\n\n");
    }

    output.push_str("export interface RouteContracts {\n");
    output.push_str(&routes);
    output.push_str("}\n");

    if let Some(parent) = path.as_ref().parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(path, output)
}
