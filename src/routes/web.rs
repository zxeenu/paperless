use crate::{
    http::middleware::{
        confine_impersonation::confine_impersonation, ensure_not_production::ensure_not_production,
        ensure_platform_admin::ensure_platform_admin, ensure_tenant_membership::ensure_tenant_membership,
        ensure_two_factor::ensure_two_factor, ensure_user_enabled::ensure_user_enabled,
        identify_tenant::identify_tenant, is_platform_domain::is_platform_domain, log_impersonation::log_impersonation,
    },
    routes::register_tagged_routes,
};
use laravel::http::StatusCode;
use laravel::{auth::Authenticate, prelude::*};

pub fn routes(route: &mut Router) {
    // END USER ROUTES
    register_tagged_routes(
        route,
        super::RouteGroup::Web,
        Some((
            identify_tenant,
            Authenticate,
            ensure_user_enabled,
            ensure_two_factor,
            (log_impersonation, confine_impersonation),
            ensure_tenant_membership,
        )),
    );

    // ADMIN ONLY ROUTES, on the platform domain, across every tenant.
    register_tagged_routes(
        route,
        super::RouteGroup::Platform,
        Some((
            is_platform_domain,
            Authenticate,
            ensure_user_enabled,
            ensure_two_factor,
            (log_impersonation, confine_impersonation),
            ensure_platform_admin,
        )),
    );

    route
        .get("/docs/api", laravel_openapi::docs_ui)
        .middleware(ensure_not_production);
    route
        .get("/docs/api.json", laravel_openapi::docs_json)
        .middleware(ensure_not_production);

    route.fallback(async || laravel::abort(StatusCode::NOT_FOUND));
}
