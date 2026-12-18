//! Tenant ownership support for models.

use laravel::db::sqlx::types::uuid::Uuid;

/// Marks a model as belonging to a tenant.
pub trait TenantOwned {
    fn tenant_id(&self) -> Uuid;

    /// Refuses this record unless it belongs to `tenant_id`. Code that follows ids from one
    /// record to the next, outside a request's tenant scoping (the signed copy, jobs, listeners),
    /// checks everything it loads, so a wrong id fails loudly instead of mixing organizations.
    /// The composite foreign keys should already make that impossible; this is the second lock.
    fn ensure_belongs_to(&self, tenant_id: Uuid) -> laravel::Result<()> {
        if self.tenant_id() == tenant_id {
            return Ok(());
        }

        let model = std::any::type_name::<Self>().rsplit("::").next().unwrap_or("record");
        Err(laravel::Error::msg(format!(
            "A {model} of organization {} was loaded for organization {tenant_id}.",
            self.tenant_id()
        )))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    /// What `#[model]` gives every model to read with, which `clippy.toml` forbids on tenant-owned
    /// ones so reads go through `scoped` or `unscoped`.
    const UNSCOPED_READS: [&str; 7] = [
        "query",
        "all",
        "find",
        "find_or_fail",
        "find_many",
        "first_where",
        "destroy",
    ];

    fn snake_case(name: &str) -> String {
        let mut snake = String::new();
        for (index, character) in name.chars().enumerate() {
            if character.is_uppercase() && index > 0 {
                snake.push('_');
            }
            snake.extend(character.to_lowercase());
        }
        snake
    }

    /// `(file, model)` for every `#[tenant_owned]` struct under `src/models/`.
    fn tenant_owned_models(root: &Path) -> BTreeSet<(String, String)> {
        let mut models = BTreeSet::new();
        for entry in std::fs::read_dir(root.join("src/models")).unwrap() {
            let path = entry.unwrap().path();
            let source = std::fs::read_to_string(&path).unwrap();
            let file = path.file_stem().unwrap().to_string_lossy().to_string();
            let mut rest = source.as_str();
            while let Some(at) = rest.find("\n#[tenant_owned]\n") {
                rest = &rest[at..];
                let declared = rest.find("pub struct ").expect("a struct follows #[tenant_owned]");
                let name: String = rest[declared + "pub struct ".len()..]
                    .chars()
                    .take_while(|character| character.is_alphanumeric() || *character == '_')
                    .collect();
                models.insert((file.clone(), name));
                rest = &rest[declared..];
            }
        }
        models
    }

    #[test]
    fn clippy_forbids_unscoped_reads_of_every_tenant_owned_model() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let config = std::fs::read_to_string(root.join("clippy.toml")).unwrap();
        let models = tenant_owned_models(root);
        assert!(models.len() > 20, "found only {} tenant-owned models", models.len());

        for (file, model) in &models {
            for method in UNSCOPED_READS {
                let path = format!(
                    "\"app::models::{file}::__tenant_owned_{}::{model}::{method}\"",
                    snake_case(model)
                );
                assert!(config.contains(&path), "clippy.toml doesn't forbid {path}");
            }
        }
        assert_eq!(
            config.matches("path = ").count(),
            models.len() * UNSCOPED_READS.len(),
            "clippy.toml lists a model that isn't tenant-owned"
        );
    }
}
