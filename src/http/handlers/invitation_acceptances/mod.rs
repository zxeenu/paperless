//! Where an invitation's link leads: the person gives their own name and a password, and only
//! then are their account and membership made.

pub mod create_page;
pub mod store_action;

use crate::models::UserCreationRequest;
use crate::tenancy::current_tenant_id;

/// The open invitation `token` belongs to, if it's for the organization at this domain.
async fn open_invitation(token: &str) -> laravel::Result<Option<UserCreationRequest>> {
    let invitation = UserCreationRequest::find_open(token).await?;

    Ok(invitation.filter(|invitation| Some(invitation.tenant_id) == current_tenant_id()))
}
