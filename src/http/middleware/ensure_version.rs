//! Middleware for optimistic concurrency checks on route-bound models.

use std::marker::PhantomData;

use crate::models::Versioned;

use laravel::{
    http::{Middleware, Next, Request, Response},
    routing::RouteModel,
    validation::Validate,
};
use serde::Deserialize;

/// Ensures a request was made against the current version of a route-bound model.
///
/// The route binding supplies the model's current version. The request body supplies the version
/// the client was editing, as a `version` field. Inertia pages receive `version` in their props
/// and send it back with the form:
///
/// ```ts
/// const form = useForm({ original_filename: document.original_filename, version: document.version });
/// form.patch(`/documents/${document.id}`);
/// ```
///
/// - A missing or non-integer `version` fails validation: `422` for JSON requests, or a redirect
///   back with `errors.version` for browser and Inertia requests.
/// - A `version` that doesn't match the stored one gets `409 Conflict`, because someone else
///   changed the record since the client loaded it.
///
/// The check and the handler's write are not atomic on their own. List `LockModel` before this
/// middleware, or write with a compare-and-swap such as `Document::rename`.
pub struct EnsureVersion<T> {
    _model: PhantomData<fn() -> T>,
}

#[derive(Deserialize, Validate)]
struct ExpectedVersion {
    #[validate(required)]
    version: Option<i64>,
}

impl<T> EnsureVersion<T> {
    pub fn new() -> Self {
        Self { _model: PhantomData }
    }
}

impl<T> Default for EnsureVersion<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Middleware for EnsureVersion<T>
where
    T: RouteModel + Versioned,
{
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        // The body isn't read until something asks for it. Loading it here leaves it available to
        // the handler as well.
        request.load_input().await?;

        let input: ExpectedVersion = request.parse()?;
        input.validate().await?;
        let expected = input.version.unwrap_or_default();

        let model = request.model::<T>(T::PARAMETER).await?;

        if model.version() != expected {
            tracing::debug!(
                model = std::any::type_name::<T>(),
                expected,
                current = model.version(),
                "Model version is stale"
            );

            laravel::abort!(409);
        }

        Ok(next.run(request).await)
    }
}
