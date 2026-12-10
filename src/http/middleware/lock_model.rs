use laravel::http::StatusCode;
use std::{marker::PhantomData, time::Duration};

use crate::models::Lockable;
use laravel::{
    http::{Middleware, Next, Request, Response},
    routing::RouteModel,
};

/// Holds a distributed lock on a route-bound model while the rest of the request runs.
///
/// The lock is a cache entry keyed by the model and its primary key (see `Lockable`), so it is
/// shared by every process and server using the same cache store. Only one request can hold
/// the lock for a given record at a time. A second request for that record gets `409 Conflict`
/// immediately. It does not wait.
///
/// # Lifecycle
///
/// 1. Resolve the model from its route parameter (`RouteModel::PARAMETER`).
/// 2. Try to take the lock. If another request holds it, respond with `409`.
/// 3. Run the remaining middleware and the handler while holding the lock.
/// 4. Release the lock as soon as the handler returns a response, whether that is a success or
///    an error. The lock is not held for the full TTL.
///
/// # What the TTL is for
///
/// The TTL is a safety net, not the normal way the lock ends. It only matters when the release
/// in step 4 never happens, for example if the process crashes or the cache is unreachable at that
/// moment. The lock then expires on its own after the TTL instead of blocking the record forever.
///
/// Pick a TTL comfortably longer than the slowest expected request. If a request outlives its TTL,
/// the lock expires while the handler is still running, and a second request can take it and run
/// at the same time. When the first request finishes, its release does nothing. Releases are
/// tied to the owner token of the request that took the lock, so it cannot remove the second
/// request's lock.
///
/// # Ordering
///
/// Route middleware runs in the order it is listed. Put `LockModel` before checks that must not
/// race with the handler's write, such as `EnsureVersion`.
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

    /// Sets the safety-net expiry for locks this middleware does not get to release. Defaults to
    /// five minutes. See the type-level docs for how to choose it.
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

        // `get` takes the lock, runs the closure, then releases the lock, all in one call. It returns
        // `None`, without running the closure, when another owner already holds the lock.
        //
        // The release is guaranteed on every path:
        // - The handler returns a response, including error responses: released right after.
        // - The client disconnects or the request times out, so this future is dropped
        //   mid-handler: a drop guard releases the lock in the background. It first waits for any
        //   database transaction the handler started to commit.
        //
        // The lock covers producing the response, not sending it. A streamed body is sent after
        // the lock is released.
        let response = model
            .lock(self.ttl)?
            .get(async move || Ok(next.run(request).await))
            .await?;

        let Some(response) = response else {
            tracing::debug!(
                model = std::any::type_name::<T>(),
                parameter = T::PARAMETER,
                "Model is already locked"
            );

            laravel::abort!(StatusCode::CONFLICT);
        };

        Ok(response)
    }
}
