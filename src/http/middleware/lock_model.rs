use std::{marker::PhantomData, time::Duration};

use crate::models::Lockable;
use laravel::{
    http::{Middleware, Next, Request, Response},
    routing::RouteModel,
};

/// Acquires a distributed lock for a route-bound model.
///
/// The model is resolved using its `RouteModel::PARAMETER`.
/// Returns 409 Conflict if another request already holds the lock.
pub struct LockModel<T> {
    ttl: Duration,
    _model: PhantomData<fn() -> T>,
}

impl<T> LockModel<T> {
    pub fn new() -> Self {
        Self {
            ttl: Duration::from_secs(300),
            _model: PhantomData,
        }
    }

    /// Sets how long the lock remains valid.
    pub fn ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }
}

impl<T> Default for LockModel<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Middleware for LockModel<T>
where
    T: RouteModel + Lockable,
{
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        // Resolve the model from its route parameter.
        let model = request.model::<T>(T::PARAMETER).await?;

        // Create and acquire its distributed lock.
        let lock = model.lock(self.ttl)?;

        if !lock.acquire().await? {
            tracing::debug!(
                model = std::any::type_name::<T>(),
                parameter = T::PARAMETER,
                "Model is already locked"
            );

            laravel::abort!(409);
        }

        tracing::debug!(
            model = std::any::type_name::<T>(),
            parameter = T::PARAMETER,
            "Model lock acquired"
        );

        // Keep the lock for the duration of the downstream request.
        let response = next.run(request).await;

        // Release the lock after the handler finishes.
        lock.release().await?;

        Ok(response)
    }
}
