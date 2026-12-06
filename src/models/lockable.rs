//! Distributed locking support for models.

/// A model that supports application-level distributed locking.
///
/// The returned key must uniquely identify the model instance across
/// tenants, users, and application entry points.
pub trait Lockable {
    /// Returns the globally unique lock key for this model instance.
    fn lock_key(&self) -> String;
}
