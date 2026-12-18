use laravel::auth::{Authenticated, Authorizable};
use laravel::http::Json;
use laravel::routing::Bound;
use route_macros::get;

use super::workflows_page::{WorkflowListItem, list_item, with_list_details};
use crate::http::middleware::EnsureTenantOwnership;
use crate::models::{DocumentWorkflow, DocumentWorkflowPolicy, User};

/// One workflow as the workflows list shows it, so the list can refresh a row when the workflow
/// changes. `404` once it's discarded, `403` for someone who may no longer see it.
#[get(
    path = "/workflows/{document_workflow}/list-item",
    group = Web,
    responses(StatusCode::OK, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    Bound(workflow): Bound<DocumentWorkflow>,
) -> laravel::Result<Json<WorkflowListItem>> {
    workflow.ensure_exists()?;
    user.authorize(DocumentWorkflowPolicy::view, &workflow).await?;

    let workflow = with_list_details(DocumentWorkflow::scoped(workflow.tenant_id))
        .filter(DocumentWorkflow::id.eq(workflow.id))
        .first_or_fail()
        .await?;

    Ok(Json(list_item(&user, &workflow).await?))
}
