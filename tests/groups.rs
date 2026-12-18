// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{Group, GroupMember, GroupShareGrant, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::json;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn group_manager(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_of(tenant).await?;
    grant(tenant.id, &user, PermissionName::ManageGroups).await?;

    Ok(user)
}

fn request(app: &Application, method: &str, path: String, tenant: &Tenant, user: &User) -> TestRequest {
    let request = match method {
        "POST" => app.post(path),
        "PATCH" => app.patch(path),
        "DELETE" => app.delete(path),
        _ => app.get(path),
    };

    request.header("Host", &tenant.domain).acting_as(user)
}

#[laravel::test]
async fn managers_create_groups_with_members_and_sharers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = group_manager(&tenant).await?;
    let alice = member_of(&tenant).await?;
    let bob = member_of(&tenant).await?;

    request(&app, "POST", "/groups".into(), &tenant, &manager)
        .json(json!({
            "name": "HR",
            "description": "Human resources.",
            "member_ids": [alice.id, bob.id],
            "sharer_ids": [alice.id],
        }))
        .await
        .assert_redirect();

    let group = Group::query()
        .filter(Group::tenant_id.eq(tenant.id) & Group::name.eq("HR"))
        .first()
        .await?
        .expect("the group was created");
    assert_eq!(
        GroupMember::query()
            .filter(GroupMember::group_id.eq(group.id))
            .count()
            .await?,
        2
    );
    assert_eq!(
        GroupShareGrant::query()
            .filter(GroupShareGrant::group_id.eq(group.id))
            .pluck(GroupShareGrant::user_id)
            .await?,
        [alice.id]
    );

    request(&app, "GET", "/groups".into(), &tenant, &manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Groups/Index")
        .has_count("groups", 1)
        .equals("groups.0.name", "HR")
        .has_count("groups.0.members", 2)
        .has_count("groups.0.sharers", 1);

    // Names are unique among the organization's groups.
    request(&app, "POST", "/groups".into(), &tenant, &manager)
        .json(json!({ "name": "HR" }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn groups_only_take_members_of_the_organization(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = group_manager(&tenant).await?;
    let outsider = User::factory().create().await?;

    request(&app, "POST", "/groups".into(), &tenant, &manager)
        .json(json!({ "name": "HR", "member_ids": [outsider.id], "sharer_ids": [outsider.id] }))
        .await
        .assert_invalid(&["member_ids", "sharer_ids"]);

    Ok(())
}

#[laravel::test]
async fn updating_a_group_changes_its_members_and_sharers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = group_manager(&tenant).await?;
    let alice = member_of(&tenant).await?;
    let bob = member_of(&tenant).await?;
    let group = Group::factory().for_tenant(tenant.id).create().await?;
    group.sync_members(&[alice.id]).await?;
    group.sync_share_grants(&[alice.id]).await?;

    request(&app, "PATCH", format!("/groups/{}", group.id), &tenant, &manager)
        .json(json!({ "name": "People", "member_ids": [bob.id], "sharer_ids": [] }))
        .await
        .assert_redirect();

    assert_eq!(Group::find_or_fail(group.id).await?.name, "People");
    assert_eq!(
        GroupMember::query()
            .filter(GroupMember::group_id.eq(group.id))
            .pluck(GroupMember::user_id)
            .await?,
        [bob.id]
    );
    assert!(
        !GroupShareGrant::query()
            .filter(GroupShareGrant::group_id.eq(group.id))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn deleting_a_group_keeps_it_but_hides_it(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = group_manager(&tenant).await?;
    let group = Group::factory().for_tenant(tenant.id).named("HR").create().await?;

    request(&app, "DELETE", format!("/groups/{}", group.id), &tenant, &manager)
        .await
        .assert_redirect();

    let deleted = Group::find_or_fail(group.id).await?;
    assert!(deleted.deleted_at.is_some());
    assert_eq!(deleted.deleted_by_user_id, Some(manager.id));

    request(&app, "GET", "/groups".into(), &tenant, &manager)
        .await
        .assert_inertia()
        .has_count("groups", 0);
    request(&app, "PATCH", format!("/groups/{}", group.id), &tenant, &manager)
        .json(json!({ "name": "HR" }))
        .await
        .assert_not_found();

    // Its name is free again.
    request(&app, "POST", "/groups".into(), &tenant, &manager)
        .json(json!({ "name": "HR" }))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn groups_need_the_manage_groups_permission(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let group = Group::factory().for_tenant(tenant.id).create().await?;

    request(&app, "GET", "/groups".into(), &tenant, &member)
        .await
        .assert_forbidden();
    request(&app, "POST", "/groups".into(), &tenant, &member)
        .json(json!({ "name": "HR" }))
        .await
        .assert_forbidden();
    request(&app, "PATCH", format!("/groups/{}", group.id), &tenant, &member)
        .json(json!({ "name": "HR" }))
        .await
        .assert_forbidden();
    request(&app, "DELETE", format!("/groups/{}", group.id), &tenant, &member)
        .await
        .assert_forbidden();

    // Another organization's groups stay hidden.
    let elsewhere = Tenant::factory().create().await?;
    let manager = group_manager(&elsewhere).await?;
    request(&app, "PATCH", format!("/groups/{}", group.id), &elsewhere, &manager)
        .json(json!({ "name": "HR" }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn leaving_the_organization_takes_people_out_of_its_groups(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = group_manager(&tenant).await?;
    let alice = member_of(&tenant).await?;
    let group = Group::factory().for_tenant(tenant.id).create().await?;
    group.sync_members(&[alice.id]).await?;
    group.sync_share_grants(&[alice.id]).await?;

    TenantUser::remove(tenant.id, alice.id, manager.id).await?;

    assert!(
        !GroupMember::query()
            .filter(GroupMember::user_id.eq(alice.id))
            .exists()
            .await?
    );
    assert!(
        !GroupShareGrant::query()
            .filter(GroupShareGrant::user_id.eq(alice.id))
            .exists()
            .await?
    );

    Ok(())
}
