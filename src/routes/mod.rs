pub mod api;
pub mod channels;
pub mod contracts;
pub mod web;

use laravel::routing::Router;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RouteGroup {
    Web,
    Api,
}

pub struct RouteRegistration {
    pub group: RouteGroup,
    pub register: fn(&mut Router),
}

inventory::collect!(RouteRegistration);

pub fn register_tagged_routes(router: &mut Router, group: RouteGroup) {
    for registration in inventory::iter::<RouteRegistration> {
        if registration.group == group {
            (registration.register)(router);
        }
    }
}

pub struct RouteContract {
    pub method: &'static str,
    pub url: &'static str,
    pub validation: &'static str,
    pub response: fn() -> String,
}

crate::inventory::collect!(RouteContract);
