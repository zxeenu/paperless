//! Middleware for enforcing tenant ownership of route-bound models.

use laravel::http::StatusCode;
use std::marker::PhantomData;

use crate::{models::TenantOwned, tenancy::CurrentTenant};

use laravel::{
    http::{Middleware, Next, Request, Response},
    routing::RouteModel,
};

/// Ensures that a route-bound model belongs to the current tenant.
pub struct EnsureTenantOwnership<T> {
    _model: PhantomData<fn() -> T>,
}

impl<T> EnsureTenantOwnership<T> {
    pub fn new() -> Self {
        Self { _model: PhantomData }
    }
}

impl<T> Default for EnsureTenantOwnership<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Middleware for EnsureTenantOwnership<T>
where
    T: RouteModel + TenantOwned,
{
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let model = request.model::<T>(T::PARAMETER).await?;

        let Some(CurrentTenant(tenant)) = request.extension::<CurrentTenant>() else {
            laravel::abort!(StatusCode::NOT_FOUND);
        };

        if model.tenant_id() != tenant.id {
            laravel::abort!(StatusCode::NOT_FOUND);
        }

        Ok(next.run(request).await)
    }
}
