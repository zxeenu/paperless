use app::models::{Document, DocumentKind, DocumentWorkflow, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn holding(tenant: &Tenant, permission: PermissionName) -> laravel::Result<User> {
    let user = member_of(tenant).await?;
    grant(tenant.id, &user, permission).await?;

    Ok(user)
}

async fn upload(tenant: &Tenant, owner: &User, filename: &'static str) -> laravel::Result<Document> {
    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .state(move |document, _| document.original_filename(filename))
        .create()
        .await
}

async fn workflow_by(owner: &User, document: &Document) -> laravel::Result<DocumentWorkflow> {
    DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, document)
        .for_(DocumentWorkflow::created_by_user, owner)
        .create()
        .await
}

#[laravel::test]
async fn viewers_see_every_document_with_its_owner(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = holding(&tenant, PermissionName::ViewAnyDocument).await?;
    let owner = member_of(&tenant).await?;
    let contract = upload(&tenant, &owner, "contract.pdf").await?;
    workflow_by(&owner, &contract).await?;

    // None of these belong on the list.
    let logo = upload(&tenant, &owner, "logo.png").await?;
    logo.versioned_update().kind(DocumentKind::Logo).await?;
    let deleted = upload(&tenant, &owner, "deleted.pdf").await?;
    deleted.versioned_update().deleted_at(Some(laravel::now())).await?;
    let elsewhere = Tenant::factory().create().await?;
    upload(&elsewhere, &member_of(&elsewhere).await?, "elsewhere.pdf").await?;

    app.get("/organization/documents")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/Documents")
        .equals("total", 1_u64)
        .equals("documents.0.id", contract.id.to_string())
        .equals("documents.0.owner.name", owner.name.clone())
        .equals("documents.0.owner.email", owner.email.clone())
        .equals("documents.0.workflow_counts.draft", 1_u64)
        .equals("can_download_any", false);

    Ok(())
}

#[laravel::test]
async fn documents_can_be_filtered_by_owner_and_filename(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = holding(&tenant, PermissionName::ViewAnyDocument).await?;
    let ada = member_of(&tenant).await?;
    let grace = member_of(&tenant).await?;
    let lease = upload(&tenant, &ada, "lease.pdf").await?;
    upload(&tenant, &ada, "invoice.pdf").await?;
    let grace_lease = upload(&tenant, &grace, "lease-renewal.pdf").await?;

    app.get(format!("/organization/documents?owner={}", ada.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 2_u64);

    app.get(format!("/organization/documents?owner={}&search=lease", ada.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 1_u64)
        .equals("documents.0.id", lease.id.to_string());

    app.get("/organization/documents?search=renewal")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 1_u64)
        .equals("documents.0.id", grace_lease.id.to_string());

    Ok(())
}

#[laravel::test]
async fn viewers_see_every_workflow_with_its_owner(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = holding(&tenant, PermissionName::ViewAnyWorkflow).await?;
    let ada = member_of(&tenant).await?;
    let grace = member_of(&tenant).await?;
    let adas = workflow_by(&ada, &upload(&tenant, &ada, "a.pdf").await?).await?;
    workflow_by(&grace, &upload(&tenant, &grace, "b.pdf").await?).await?;

    app.get("/organization/workflows")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/Workflows")
        .equals("total", 2_u64)
        .equals("status_counts.draft", 2_u64);

    app.get(format!("/organization/workflows?owner={}", ada.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 1_u64)
        .equals("workflows.0.id", adas.id.to_string())
        .equals("workflows.0.owner.name", ada.name.clone())
        .equals("workflows.0.owner.email", ada.email.clone());

    // Viewers can open the approvals of workflows they have no part in.
    app.get(format!("/workflows/{}/approvals", adas.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_organization_lists_need_their_permissions(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    // Each permission opens only its own list.
    let document_viewer = holding(&tenant, PermissionName::ViewAnyDocument).await?;
    let workflow_viewer = holding(&tenant, PermissionName::ViewAnyWorkflow).await?;
    let owner = member_of(&tenant).await?;
    let workflow = workflow_by(&owner, &upload(&tenant, &owner, "a.pdf").await?).await?;

    for (user, path) in [
        (&member, "/organization/documents"),
        (&member, "/organization/workflows"),
        (&workflow_viewer, "/organization/documents"),
        (&document_viewer, "/organization/workflows"),
    ] {
        app.get(path)
            .header("Host", &tenant.domain)
            .acting_as(user)
            .await
            .assert_forbidden();
    }

    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&document_viewer)
        .await
        .assert_forbidden();

    Ok(())
}
