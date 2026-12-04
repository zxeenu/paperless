use crate::routes::register_tagged_routes;
use laravel::{http::MiddlewareGroup, prelude::*};

pub fn routes(route: &mut Router) {
    register_tagged_routes(route, super::RouteGroup::Api, Some(MiddlewareGroup::default()));
}
