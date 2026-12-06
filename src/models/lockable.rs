//! Distributed locking support for models.

use std::time::Duration;

use laravel::model::Model;

/// Distributed locking support for Laravel models.
///
/// Lock keys are generated automatically from the model name and primary key.
pub trait Lockable: Model {
    fn lock(&self, ttl: Duration) -> laravel::Result<laravel::cache::Lock> {
        let name = format!("models:{}:{}", Self::META.name, Self::META.key.get(self),);

        laravel::cache::lock(&name, ttl)
    }
}

impl<T: Model> Lockable for T {}
