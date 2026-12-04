use crate::{
    http::middleware::{ensure_tenant_membership::ensure_tenant_membership, identify_tenant::identify_tenant},
    routes::register_tagged_routes,
};
use laravel::{auth::Authenticate, prelude::*};

pub fn routes(route: &mut Router) {
    register_tagged_routes(
        route,
        super::RouteGroup::Web,
        Some((identify_tenant, Authenticate, ensure_tenant_membership)),
    );
    route.fallback(async || laravel::abort(404));
}
