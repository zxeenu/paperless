use crate::routes::register_tagged_routes;
use laravel::{auth::Authenticate, prelude::*};

pub fn routes(route: &mut Router) {
    register_tagged_routes(route, super::RouteGroup::Web, Some(Authenticate));
    route.fallback(async || laravel::abort(404));
}
