use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::{InvalidInput, Valid};
use route_macros::put;

use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, TenantPolicy, User};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct UpdateTimezoneRequest {
    /// An IANA name, such as `Indian/Maldives`, from the organization page's list.
    #[validate(required, max_length(64))]
    pub timezone: String,
}

/// Sets the organization's timezone. Signed copies made from then on show their times in it,
/// beside UTC. Only those who manage the organization may.
#[put(
    path = "/organization/timezone",
    group = Web,
    body = UpdateTimezoneRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Valid(request): Valid<UpdateTimezoneRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let timezone = request.timezone.trim();
    if !Tenant::is_timezone(timezone) {
        let mut errors = InvalidInput::new();
        errors.add("timezone", crate::tr!("organization.chooseATimezoneFrom"));
        return Err(errors.into());
    }

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    let mut tenant = Tenant::find_or_fail(tenant_id).await?;
    tenant.update().timezone(timezone.to_string()).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!(
                "organization.theOrganizationsTimezoneIs",
                timezone = timezone
            )),
        )
        .back())
}
