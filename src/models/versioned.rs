//! Optimistic concurrency support for models.

/// A model that supports optimistic concurrency control.
///
/// The model must have a persisted integer `version` column.
pub trait Versioned {
    /// Returns the current version.
    fn version(&self) -> i64;

    /// Sets the version.
    #[doc(hidden)]
    fn set_version(&mut self, version: i64);

    /// Increments the model's version before an update.
    fn increment_version(&mut self, _changes: &laravel::model::Changes<Self>)
    where
        Self: Sized,
    {
        self.set_version(self.version() + 1);
    }
}
