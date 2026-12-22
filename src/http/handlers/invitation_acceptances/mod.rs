//! Where an invitation's link leads: the person gives their own name and a password, and only
//! then are their account and membership made.

pub mod create_page;
pub mod store_action;

use crate::models::UserCreationRequest;
use crate::tenancy::CurrentTenant;

/// The open invitation `token` belongs to, if it's for `tenant`, the organization at this domain.
async fn open_invitation(token: &str, tenant: Option<&CurrentTenant>) -> laravel::Result<Option<UserCreationRequest>> {
    let Some(CurrentTenant(tenant)) = tenant else {
        return Ok(None);
    };
    let invitation = UserCreationRequest::find_open(token).await?;

    Ok(invitation.filter(|invitation| invitation.tenant_id == tenant.id))
}
