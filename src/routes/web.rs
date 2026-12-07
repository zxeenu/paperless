use crate::{
    http::middleware::{
        ensure_platform_admin::ensure_platform_admin, ensure_tenant_membership::ensure_tenant_membership,
        identify_tenant::identify_tenant, is_platform_domain::is_platform_domain, log_impersonation::log_impersonation,
    },
    routes::register_tagged_routes,
};
use laravel::{auth::Authenticate, prelude::*};

pub fn routes(route: &mut Router) {
    // END USER ROUTES
    register_tagged_routes(
        route,
        super::RouteGroup::Web,
        Some((
            identify_tenant,
            Authenticate,
            log_impersonation,
            ensure_tenant_membership,
        )),
    );

    // ADMIN ONLY ROUTES
    register_tagged_routes(
        route,
        super::RouteGroup::Platform,
        Some((
            is_platform_domain,
            identify_tenant,
            Authenticate,
            log_impersonation,
            ensure_platform_admin,
            ensure_tenant_membership,
        )),
    );

    route.fallback(async || laravel::abort(404));
}
