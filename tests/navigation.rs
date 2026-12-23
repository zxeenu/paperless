use app::models::{PermissionName, Tenant};
use app::testing::{OnTenant, member_of, member_with};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn members_get_what_their_navigation_offers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_with(&tenant, &[PermissionName::ViewUsers]).await?;

    app.get("/navigation")
        .on(&tenant)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_json(json!({
            "can_view_users": true,
            "can_manage_roles": false,
            "can_manage_groups": false,
            "can_manage_organization": false,
            "can_view_all_documents": false,
            "can_view_all_workflows": false,
            "can_reassign_folders": false,
            "can_view_impersonation_logs": false,
            "can_manage_notifications": false,
            "show_folders": true,
            "unread_notifications": 0,
        }));

    Ok(())
}

#[laravel::test]
async fn only_members_get_an_organizations_navigation(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let outsider = member_of(&elsewhere).await?;

    app.get("/navigation")
        .on(&tenant)
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.get("/navigation")
        .on(&tenant)
        .header("Accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}
