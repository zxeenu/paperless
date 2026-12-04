use laravel::Result;
use laravel::console::{Console, command};
use std::fs;
use std::path::Path;

/// Create a model.
#[command("make:model")]
async fn make_model(console: &mut Console, name: String) -> Result<()> {
    let file_name = to_snake_case(&name);
    let model_name = to_pascal_case(&name);

    let directory = Path::new("src/models");

    fs::create_dir_all(directory)?;

    let path = directory.join(format!("{file_name}.rs"));

    if path.exists() {
        console.error(format!("Model already exists: {}", path.display()));
        return Ok(());
    }

    let contents = format!(
        r#"use laravel::model::model;

#[model]
pub struct {model_name} {{
    // Attributes

    // Relationships

    // Timestamps
}}
"#
    );

    fs::write(&path, contents)?;

    console.info(format!("Model created: {}", path.display()));

    Ok(())
}

fn to_snake_case(value: &str) -> String {
    let mut result = String::new();

    for (index, character) in value.chars().enumerate() {
        if character.is_uppercase() {
            if index > 0 {
                result.push('_');
            }

            result.extend(character.to_lowercase());
        } else {
            result.push(character);
        }
    }

    result
}

fn to_pascal_case(value: &str) -> String {
    value
        .split(['_', '-', ' '])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut characters = part.chars();

            match characters.next() {
                Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
                None => String::new(),
            }
        })
        .collect()
}
