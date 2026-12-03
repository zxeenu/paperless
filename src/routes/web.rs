use crate::routes::register_tagged_routes;
use laravel::prelude::*;

pub fn routes(route: &mut Router) {
    register_tagged_routes(route, super::RouteGroup::Web);
    route.fallback(async || laravel::abort(404));
}
