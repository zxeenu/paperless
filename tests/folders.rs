// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Document, DocumentWorkflow, Folder, FolderDocument, FolderShare, FolderVisibility, Group, PermissionName, Shares,
    Tenant, TenantUser, User, WorkflowStatus,
};
use app::testing::grant;
use laravel::model::create;
use laravel::storage;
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

fn request(app: &Application, method: &str, path: String, tenant: &Tenant, user: &User) -> TestRequest {
    let request = match method {
        "POST" => app.post(path),
        "PUT" => app.put(path),
        "PATCH" => app.patch(path),
        "DELETE" => app.delete(path),
        _ => app.get(path),
    };

    request.header("Host", &tenant.domain).acting_as(user)
}

async fn folder_of(tenant: &Tenant, owner: &User) -> laravel::Result<Folder> {
    Folder::factory()
        .for_tenant(tenant.id)
        .owned_by(owner.id)
        .create()
        .await
}

async fn document_of(tenant: &Tenant, uploader: &User) -> laravel::Result<Document> {
    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(uploader.id)
        .create()
        .await
}

async fn file(folder: &Folder, document: &Document) -> laravel::Result<()> {
    create!(FolderDocument {
        tenant_id: folder.tenant_id,
        folder_id: folder.id,
        document_id: document.id,
        added_by_user_id: Some(folder.owner_user_id),
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn anyone_creates_private_folders(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;

    request(&app, "POST", "/folders".into(), &tenant, &owner)
        .json(json!({ "name": "Contracts" }))
        .await
        .assert_redirect();

    let folder = Folder::query()
        .filter(Folder::tenant_id.eq(tenant.id) & Folder::name.eq("Contracts"))
        .first()
        .await?
        .expect("the folder was created");
    assert_eq!(folder.owner_user_id, owner.id);
    assert_eq!(folder.visibility, FolderVisibility::Private);

    request(&app, "GET", "/folders".into(), &tenant, &owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Folders/Index")
        .has_count("folders", 1)
        .equals("folders.0.owned", true);
    request(&app, "GET", "/folders".into(), &tenant, &colleague)
        .await
        .assert_inertia()
        .has_count("folders", 0);
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &colleague)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn owners_file_their_own_documents(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let mine = document_of(&tenant, &owner).await?;
    let theirs = document_of(&tenant, &colleague).await?;

    request(
        &app,
        "POST",
        format!("/folders/{}/documents", folder.id),
        &tenant,
        &owner,
    )
    .json(json!({ "document_ids": [theirs.id] }))
    .await
    .assert_invalid(&["document_ids"]);

    request(
        &app,
        "POST",
        format!("/folders/{}/documents", folder.id),
        &tenant,
        &owner,
    )
    .json(json!({ "document_ids": [mine.id] }))
    .await
    .assert_redirect();

    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Folders/Show")
        .has_count("documents", 1)
        .equals("documents.0.id", mine.id.to_string())
        .has_count("addable_documents", 0);

    // Filing it again changes nothing.
    request(
        &app,
        "POST",
        format!("/folders/{}/documents", folder.id),
        &tenant,
        &owner,
    )
    .json(json!({ "document_ids": [mine.id] }))
    .await
    .assert_redirect();
    assert_eq!(
        FolderDocument::query()
            .filter(FolderDocument::folder_id.eq(folder.id))
            .count()
            .await?,
        1
    );

    // Those who may see every document may file anyone's.
    grant(tenant.id, &owner, PermissionName::ViewAnyDocument).await?;
    request(
        &app,
        "POST",
        format!("/folders/{}/documents", folder.id),
        &tenant,
        &owner,
    )
    .json(json!({ "document_ids": [theirs.id] }))
    .await
    .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_document_can_be_in_many_folders(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let document = document_of(&tenant, &owner).await?;

    for _ in 0..2 {
        file(&folder_of(&tenant, &owner).await?, &document).await?;
    }

    assert_eq!(
        FolderDocument::query()
            .filter(FolderDocument::document_id.eq(document.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn taking_a_document_out_keeps_the_filing(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let document = document_of(&tenant, &owner).await?;
    file(&folder, &document).await?;

    let path = format!("/folders/{}/documents/{}", folder.id, document.id);
    request(&app, "DELETE", path.clone(), &tenant, &owner)
        .await
        .assert_redirect();
    request(&app, "DELETE", path, &tenant, &owner).await.assert_not_found();

    let filing = FolderDocument::query()
        .filter(FolderDocument::folder_id.eq(folder.id))
        .first()
        .await?
        .expect("the filing is kept");
    assert_eq!(filing.deleted_by_user_id, Some(owner.id));

    // Filing it again adds a new row.
    request(
        &app,
        "POST",
        format!("/folders/{}/documents", folder.id),
        &tenant,
        &owner,
    )
    .json(json!({ "document_ids": [document.id] }))
    .await
    .assert_redirect();
    assert_eq!(
        FolderDocument::query()
            .filter(FolderDocument::folder_id.eq(folder.id))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn sharing_with_people_shows_them_the_folder_and_its_documents(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let document = document_of(&tenant, &owner).await?;
    file(&folder, &document).await?;
    storage::put(&document.storage_key, app::testing::pdf()).await?;

    let download = format!("/documents/{}/file", document.id);
    request(&app, "GET", download.clone(), &tenant, &colleague)
        .await
        .assert_forbidden();

    request(&app, "PUT", format!("/folders/{}/sharing", folder.id), &tenant, &owner)
        .json(json!({ "visibility": "private", "user_ids": [colleague.id] }))
        .await
        .assert_redirect();

    request(&app, "GET", "/folders".into(), &tenant, &colleague)
        .await
        .assert_inertia()
        .has_count("folders", 1)
        .equals("folders.0.owned", false);
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &colleague)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("documents", 1)
        .equals("sharing", json!(null))
        // Who else it's shared with shows to everyone it's shared with.
        .equals("shared_with.people", json!([colleague.name]))
        .equals("shared_with.groups", json!([]));
    request(&app, "GET", download.clone(), &tenant, &colleague)
        .await
        .assert_ok();

    // Viewers can't change it.
    request(&app, "PATCH", format!("/folders/{}", folder.id), &tenant, &colleague)
        .json(json!({ "name": "Mine now" }))
        .await
        .assert_forbidden();
    request(
        &app,
        "DELETE",
        format!("/folders/{}/documents/{}", folder.id, document.id),
        &tenant,
        &colleague,
    )
    .await
    .assert_forbidden();

    // Taking the document out hides it again.
    file_out(&app, &tenant, &owner, &folder, &document).await;
    request(&app, "GET", download, &tenant, &colleague)
        .await
        .assert_forbidden();

    Ok(())
}

async fn file_out(app: &Application, tenant: &Tenant, owner: &User, folder: &Folder, document: &Document) {
    request(
        app,
        "DELETE",
        format!("/folders/{}/documents/{}", folder.id, document.id),
        tenant,
        owner,
    )
    .await
    .assert_redirect();
}

#[laravel::test]
async fn folders_are_only_shared_with_other_members(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let outsider = User::factory().create().await?;
    let folder = folder_of(&tenant, &owner).await?;

    for user_id in [outsider.id, owner.id] {
        request(&app, "PUT", format!("/folders/{}/sharing", folder.id), &tenant, &owner)
            .json(json!({ "visibility": "private", "user_ids": [user_id] }))
            .await
            .assert_invalid(&["user_ids"]);
    }

    Ok(())
}

#[laravel::test]
async fn sharing_with_the_organization_needs_a_permission(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let sharing = format!("/folders/{}/sharing", folder.id);

    request(&app, "PUT", sharing.clone(), &tenant, &owner)
        .json(json!({ "visibility": "organization" }))
        .await
        .assert_forbidden();

    grant(tenant.id, &owner, PermissionName::ShareFoldersWithOrganization).await?;
    request(&app, "PUT", sharing, &tenant, &owner)
        .json(json!({ "visibility": "organization" }))
        .await
        .assert_redirect();

    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &colleague)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn sharing_with_a_group_needs_a_grant(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let hr_member = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let group = Group::factory().for_tenant(tenant.id).named("HR").create().await?;
    group.sync_members(&[hr_member.id]).await?;
    let sharing = format!("/folders/{}/sharing", folder.id);
    let share = json!({ "visibility": "private", "group_ids": [group.id] });

    request(&app, "PUT", sharing.clone(), &tenant, &owner)
        .json(share.clone())
        .await
        .assert_invalid(&["group_ids"]);

    group.sync_share_grants(&[owner.id]).await?;
    request(&app, "PUT", sharing.clone(), &tenant, &owner)
        .json(share.clone())
        .await
        .assert_redirect();

    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &hr_member)
        .await
        .assert_ok();

    // Losing the grant keeps what's shared, but taking the group off needs nothing.
    group.sync_share_grants(&[]).await?;
    request(&app, "PUT", sharing.clone(), &tenant, &owner)
        .json(share)
        .await
        .assert_redirect();
    request(&app, "PUT", sharing, &tenant, &owner)
        .json(json!({ "visibility": "private", "group_ids": [] }))
        .await
        .assert_redirect();
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &hr_member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn group_managers_may_share_with_any_group(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    grant(tenant.id, &owner, PermissionName::ManageGroups).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let group = Group::factory().for_tenant(tenant.id).create().await?;

    request(&app, "PUT", format!("/folders/{}/sharing", folder.id), &tenant, &owner)
        .json(json!({ "visibility": "private", "group_ids": [group.id] }))
        .await
        .assert_redirect();

    assert!(
        FolderShare::query()
            .filter(FolderShare::folder_id.eq(folder.id) & FolderShare::group_id.eq(group.id))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn deleted_groups_and_folders_share_nothing(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let hr_member = member_of(&tenant).await?;
    let mut folder = folder_of(&tenant, &owner).await?;
    let mut group = Group::factory().for_tenant(tenant.id).create().await?;
    group.sync_members(&[hr_member.id]).await?;
    folder
        .sync_shares(
            &Shares {
                group_ids: vec![group.id],
                ..Shares::default()
            },
            owner.id,
        )
        .await?;

    assert!(folder.is_visible_to(hr_member.id).await?);
    group.soft_delete(owner.id).await?;
    assert!(!folder.is_visible_to(hr_member.id).await?);

    request(&app, "DELETE", format!("/folders/{}", folder.id), &tenant, &owner)
        .await
        .assert_redirect_to("/folders");
    folder = Folder::find_or_fail(folder.id).await?;
    assert_eq!(folder.deleted_by_user_id, Some(owner.id));
    assert!(!folder.is_visible_to(owner.id).await?);
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn other_organizations_folders_stay_hidden(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let folder = Folder::factory()
        .for_tenant(tenant.id)
        .owned_by(owner.id)
        .for_organization()
        .create()
        .await?;

    let elsewhere = Tenant::factory().create().await?;
    let stranger = member_of(&elsewhere).await?;
    request(&app, "GET", format!("/folders/{}", folder.id), &elsewhere, &stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn documents_are_filed_from_the_documents_page(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let contracts = folder_of(&tenant, &owner).await?;
    let archive = folder_of(&tenant, &owner).await?;
    let theirs = folder_of(&tenant, &colleague).await?;
    let document = document_of(&tenant, &owner).await?;
    file(&contracts, &document).await?;

    request(&app, "GET", "/documents".into(), &tenant, &owner)
        .await
        .assert_inertia()
        .has_count("folders", 2)
        .equals("documents.0.folder_ids", json!([contracts.id]));

    let path = format!("/documents/{}/folders", document.id);
    request(&app, "POST", path.clone(), &tenant, &owner)
        .json(json!({ "folder_ids": [theirs.id] }))
        .await
        .assert_invalid(&["folder_ids"]);

    request(&app, "POST", path.clone(), &tenant, &owner)
        .json(json!({ "folder_ids": [contracts.id, archive.id] }))
        .await
        .assert_redirect();
    assert_eq!(
        FolderDocument::query()
            .filter(FolderDocument::document_id.eq(document.id))
            .count()
            .await?,
        2
    );

    // Only documents they may file.
    request(&app, "POST", path, &tenant, &colleague)
        .json(json!({ "folder_ids": [theirs.id] }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn document_properties_show_its_workflows_and_visible_folders(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let bystander = member_of(&tenant).await?;
    let document = document_of(&tenant, &owner).await?;
    let mine = folder_of(&tenant, &owner).await?;
    let hidden = folder_of(&tenant, &colleague).await?;
    file(&mine, &document).await?;
    file(&hidden, &document).await?;
    for status in [WorkflowStatus::Cancelled, WorkflowStatus::Draft] {
        DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, &document)
            .for_(DocumentWorkflow::created_by_user, &owner)
            .state(move |workflow, _| workflow.status(status))
            .create()
            .await?;
    }

    let path = format!("/documents/{}/properties", document.id);
    request(&app, "GET", path.clone(), &tenant, &owner)
        .await
        .assert_ok()
        .assert_json_path_where("workflow_counts.draft", |count: u64| count == 1)
        .assert_json_path_where("workflow_counts.cancelled", |count: u64| count == 1)
        .assert_json_path_where("workflows", |workflows: Vec<serde_json::Value>| workflows.len() == 2)
        .assert_json_path_where("folders", |folders: Vec<serde_json::Value>| {
            folders.len() == 1 && folders[0]["id"] == json!(mine.id)
        });

    // The colleague sees it through their own folder, but not the owner's.
    request(&app, "GET", path.clone(), &tenant, &colleague)
        .await
        .assert_ok()
        .assert_json_path_where("folders", |folders: Vec<serde_json::Value>| {
            folders.len() == 1 && folders[0]["id"] == json!(hidden.id)
        });
    request(&app, "GET", path, &tenant, &bystander).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn names_are_stored_without_invisible_characters(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let create = |name: String| request(&app, "POST", "/folders".into(), &tenant, &owner).json(json!({ "name": name }));

    // A right-to-left override, a zero-width space, a NUL byte, a tab and doubled spaces.
    create("  Board\u{202E} pa\u{200B}pers\u{0000}\t 2026  ".to_string())
        .await
        .assert_redirect();
    assert!(
        Folder::query()
            .filter(Folder::tenant_id.eq(tenant.id) & Folder::name.eq("Board papers 2026"))
            .exists()
            .await?
    );

    // Nothing visible left is no name at all; one character over the limit is refused.
    create("\u{200B}\u{202E}\u{0007}".to_string())
        .await
        .assert_status(422)
        .assert_invalid(&["name"]);
    create("a".repeat(101))
        .await
        .assert_status(422)
        .assert_invalid(&["name"]);
    create("a".repeat(100)).await.assert_redirect();

    Ok(())
}
