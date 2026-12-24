use crate::{
    http::middleware::{
        confine_impersonation::confine_impersonation, ensure_legal_acceptance::ensure_legal_acceptance,
        ensure_not_production::ensure_not_production, ensure_platform_admin::ensure_platform_admin,
        ensure_tenant_membership::ensure_tenant_membership, ensure_two_factor::ensure_two_factor,
        ensure_user_enabled::ensure_user_enabled, identify_tenant::identify_tenant,
        log_impersonation::log_impersonation,
    },
    routes::register_tagged_routes,
};
use laravel::http::StatusCode;
use laravel::{auth::Authenticate, prelude::*};

/// `platform` is the platform domain, where the platform admin pages are.
pub fn routes(route: &mut Router, platform: &str) {
    // END USER ROUTES
    register_tagged_routes(
        route,
        super::RouteGroup::Web,
        (
            identify_tenant,
            Authenticate,
            ensure_user_enabled,
            ensure_two_factor,
            (log_impersonation, confine_impersonation),
            // Agreeing is recorded in the organization, so it's asked for once membership is known.
            (ensure_tenant_membership, ensure_legal_acceptance),
        ),
    );

    // ADMIN ONLY ROUTES, across every tenant. They exist only on the platform domain: on any
    // other host no route matches, so it's a 404 before a session or a sign-in is looked at.
    route.domain(platform).group(|route| {
        register_tagged_routes(
            route,
            super::RouteGroup::Platform,
            (
                Authenticate,
                ensure_user_enabled,
                ensure_two_factor,
                (log_impersonation, confine_impersonation),
                ensure_platform_admin,
            ),
        );
    });

    route
        .get("/docs/api", laravel_openapi::docs_ui)
        .middleware(ensure_not_production);
    route
        .get("/docs/api.json", laravel_openapi::docs_json)
        .middleware(ensure_not_production);

    route.fallback(async || laravel::abort(StatusCode::NOT_FOUND));
}
