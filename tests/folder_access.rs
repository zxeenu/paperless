// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    DeliveryStatus, Document, DocumentWorkflow, Folder, FolderDocument, FolderLog, FolderShare, Group,
    NotificationChannel, NotificationDelivery, NotificationType, PermissionName, SkipReason, Tenant, TenantUser, User,
    WorkflowStatus,
};
use app::testing::grant;
use laravel::db::sqlx::types::uuid;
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

async fn share(app: &Application, tenant: &Tenant, owner: &User, folder: &Folder, body: serde_json::Value) {
    request(app, "PUT", format!("/folders/{}/sharing", folder.id), tenant, owner)
        .json(body)
        .await
        .assert_redirect();
}

async fn actions(folder: &Folder) -> laravel::Result<Vec<String>> {
    Ok(FolderLog::query()
        .filter(FolderLog::folder_id.eq(folder.id))
        .order_by(FolderLog::created_at.asc())
        .get()
        .await?
        .into_iter()
        .map(|log| log.action)
        .collect())
}

#[laravel::test]
async fn the_owner_chooses_who_may_add_documents(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let adder = member_of(&tenant).await?;
    let viewer = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let owners = document_of(&tenant, &owner).await?;
    file(&folder, &owners).await?;
    let adders = document_of(&tenant, &adder).await?;
    let viewers = document_of(&tenant, &viewer).await?;

    // Only people it's shared with can be let add.
    request(&app, "PUT", format!("/folders/{}/sharing", folder.id), &tenant, &owner)
        .json(json!({ "visibility": "private", "user_ids": [viewer.id], "adding_user_ids": [adder.id] }))
        .await
        .assert_status(422)
        .assert_invalid(&["adding_user_ids"]);

    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "user_ids": [adder.id, viewer.id], "adding_user_ids": [adder.id] }),
    )
    .await;

    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &adder)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can.add_documents", true)
        .equals("can.view_history", false)
        .has_count("addable_documents", 1)
        .equals("documents.0.removable", false);
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &viewer)
        .await
        .assert_inertia()
        .equals("can.add_documents", false)
        .has_count("addable_documents", 0);

    let add = |user: &User, document: &Document| {
        request(&app, "POST", format!("/folders/{}/documents", folder.id), &tenant, user)
            .json(json!({ "document_ids": [document.id] }))
    };
    add(&viewer, &viewers).await.assert_forbidden();
    // Those who may add, add only their own uploads.
    add(&adder, &owners).await.assert_status(422);
    add(&adder, &adders).await.assert_redirect();
    assert!(folder.is_visible_to(viewer.id).await?);

    // Whoever added a document may take it out again, but not anyone else's.
    let take_out = |user: &User, document: &Document| {
        request(
            &app,
            "DELETE",
            format!("/folders/{}/documents/{}", folder.id, document.id),
            &tenant,
            user,
        )
    };
    take_out(&adder, &owners).await.assert_forbidden();
    take_out(&viewer, &adders).await.assert_forbidden();
    take_out(&adder, &adders).await.assert_redirect();

    // From the Documents page, the folder is offered to those who may add.
    request(
        &app,
        "POST",
        format!("/documents/{}/folders", adders.id),
        &tenant,
        &adder,
    )
    .json(json!({ "folder_ids": [folder.id] }))
    .await
    .assert_redirect();
    request(
        &app,
        "POST",
        format!("/documents/{}/folders", viewers.id),
        &tenant,
        &viewer,
    )
    .json(json!({ "folder_ids": [folder.id] }))
    .await
    .assert_status(422)
    .assert_invalid(&["folder_ids"]);
    request(&app, "GET", "/documents".into(), &tenant, &adder)
        .await
        .assert_inertia()
        .has_count("folders", 1);

    // Taking away leave to add keeps them sharing it.
    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "user_ids": [adder.id, viewer.id] }),
    )
    .await;
    add(&adder, &adders).await.assert_forbidden();
    assert!(folder.is_visible_to(adder.id).await?);

    assert_eq!(
        actions(&folder).await?,
        [
            "sharing.updated",
            "document.added",
            "document.removed",
            "document.added",
            "sharing.updated"
        ]
    );

    Ok(())
}

#[laravel::test]
async fn groups_may_be_let_add_documents(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;
    grant(tenant.id, &owner, PermissionName::ManageGroups).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let group = Group::factory().for_tenant(tenant.id).create().await?;
    group.sync_members(&[member.id]).await?;
    let document = document_of(&tenant, &member).await?;

    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "group_ids": [group.id], "adding_group_ids": [group.id] }),
    )
    .await;
    request(
        &app,
        "POST",
        format!("/folders/{}/documents", folder.id),
        &tenant,
        &member,
    )
    .json(json!({ "document_ids": [document.id] }))
    .await
    .assert_redirect();

    let share = FolderShare::query()
        .filter(FolderShare::folder_id.eq(folder.id))
        .first()
        .await?
        .expect("the folder is shared with the group");
    assert!(share.can_add_documents);

    Ok(())
}

#[laravel::test]
async fn uploads_can_go_straight_into_folders(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let uploader = member_of(&tenant).await?;
    let mine = folder_of(&tenant, &uploader).await?;
    let adding = folder_of(&tenant, &owner).await?;
    let viewing = folder_of(&tenant, &owner).await?;
    share(
        &app,
        &tenant,
        &owner,
        &adding,
        json!({ "visibility": "private", "user_ids": [uploader.id], "adding_user_ids": [uploader.id] }),
    )
    .await;
    share(
        &app,
        &tenant,
        &owner,
        &viewing,
        json!({ "visibility": "private", "user_ids": [uploader.id] }),
    )
    .await;

    let upload = |folder_ids: Vec<uuid::Uuid>| {
        request(&app, "POST", "/documents/upload/start".into(), &tenant, &uploader).json(json!({
            "original_filename": "contract.pdf",
            "content_type": "application/pdf",
            "size_bytes": 1024,
            "folder_ids": folder_ids,
        }))
    };

    upload(vec![mine.id, viewing.id])
        .await
        .assert_status(422)
        .assert_invalid(&["folder_ids"]);
    assert_eq!(
        Document::query()
            .filter(Document::tenant_id.eq(tenant.id))
            .count()
            .await?,
        0
    );

    let key = upload(vec![mine.id, adding.id]).await.assert_created().json()["key"]
        .as_str()
        .expect("a storage key")
        .to_string();
    let document = Document::query()
        .filter(Document::storage_key.eq(&key))
        .first()
        .await?
        .expect("the upload made a document");

    for folder in [&mine, &adding] {
        assert!(
            FolderDocument::query()
                .filter(FolderDocument::folder_id.eq(folder.id) & FolderDocument::document_id.eq(document.id))
                .exists()
                .await?
        );
    }
    // It shows in the folder only once its upload has finished.
    request(&app, "GET", format!("/folders/{}", adding.id), &tenant, &owner)
        .await
        .assert_inertia()
        .has_count("documents", 0);

    Ok(())
}

#[laravel::test]
async fn folders_can_show_their_documents_workflows(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let head = member_of(&tenant).await?;
    let outsider = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &owner).await?;
    let document = document_of(&tenant, &owner).await?;
    let drafted = document_of(&tenant, &owner).await?;
    file(&folder, &document).await?;
    file(&folder, &drafted).await?;
    let workflow_on = |document: &Document, status: WorkflowStatus| {
        DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, document)
            .for_(DocumentWorkflow::created_by_user, &owner)
            .state(move |workflow, _| workflow.status(status))
            .create()
    };
    let pending = workflow_on(&document, WorkflowStatus::Pending).await?;
    let draft = workflow_on(&drafted, WorkflowStatus::Draft).await?;
    let approvals = |workflow: &DocumentWorkflow, user: &User| {
        request(
            &app,
            "GET",
            format!("/workflows/{}/approvals", workflow.id),
            &tenant,
            user,
        )
    };

    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "user_ids": [head.id] }),
    )
    .await;
    approvals(&pending, &head).await.assert_forbidden();
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &head)
        .await
        .assert_inertia()
        .equals("folder.show_workflows", false)
        .has_count("workflows", 0);

    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "user_ids": [head.id], "show_workflows": true }),
    )
    .await;
    approvals(&pending, &head).await.assert_ok();
    // Drafts stay their creator's, and nobody else gains anything.
    approvals(&draft, &head).await.assert_forbidden();
    approvals(&pending, &outsider).await.assert_forbidden();
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &head)
        .await
        .assert_inertia()
        .equals("folder.show_workflows", true)
        .has_count("workflows", 1)
        .equals("workflows.0.id", pending.id.to_string());

    // Taking the document out of the folder takes its workflows away with it.
    request(
        &app,
        "DELETE",
        format!("/folders/{}/documents/{}", folder.id, document.id),
        &tenant,
        &owner,
    )
    .await
    .assert_redirect();
    approvals(&pending, &head).await.assert_forbidden();

    let log = FolderLog::query()
        .filter(FolderLog::folder_id.eq(folder.id) & FolderLog::action.eq("sharing.updated"))
        .order_by(FolderLog::created_at.desc())
        .first()
        .await?
        .expect("turning workflows on is recorded");
    assert_eq!(log.details(), ["Shows workflows: no → yes"]);

    Ok(())
}

#[laravel::test]
async fn admins_give_folders_new_owners(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    let owner = member_of(&tenant).await?;
    let successor = member_of(&tenant).await?;
    let stranger = User::factory().create().await?;
    let mut folder = folder_of(&tenant, &owner).await?;
    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "user_ids": [successor.id] }),
    )
    .await;
    let change = |user: &User, new_owner: &User| {
        request(&app, "PUT", format!("/folders/{}/owner", folder.id), &tenant, user)
            .json(json!({ "user_id": new_owner.id }))
    };

    // Owners don't hand folders over themselves.
    change(&owner, &successor).await.assert_forbidden();
    request(&app, "GET", "/organization/folders".into(), &tenant, &admin)
        .await
        .assert_forbidden();

    grant(tenant.id, &admin, PermissionName::ReassignFolders).await?;
    change(&admin, &stranger)
        .await
        .assert_status(422)
        .assert_invalid(&["user_id"]);
    change(&admin, &owner)
        .await
        .assert_status(422)
        .assert_invalid(&["user_id"]);
    change(&admin, &successor).await.assert_redirect();

    folder = Folder::query().find_or_fail(folder.id).await?;
    assert_eq!(folder.owner_user_id, successor.id);
    // The previous owner loses it, and the new owner's share is no longer needed.
    assert!(!folder.is_visible_to(owner.id).await?);
    assert!(
        !FolderShare::query()
            .filter(FolderShare::folder_id.eq(folder.id))
            .exists()
            .await?
    );
    request(&app, "GET", format!("/folders/{}", folder.id), &tenant, &successor)
        .await
        .assert_inertia()
        .equals("folder.owned", true);

    let log = FolderLog::query()
        .filter(FolderLog::folder_id.eq(folder.id) & FolderLog::action.eq("owner.changed"))
        .first()
        .await?
        .expect("the change is recorded");
    assert_eq!(log.actor_id, Some(admin.id));
    assert_eq!(
        log.details(),
        [format!(
            "Owner: {} ({}) → {} ({})",
            owner.name, owner.email, successor.name, successor.email
        )]
    );

    // Both are told, in the inbox and by email.
    let told = |user: &User, channel: NotificationChannel| {
        NotificationDelivery::query()
            .filter(
                NotificationDelivery::user_id.eq(user.id)
                    & NotificationDelivery::r#type.eq(NotificationType::FolderOwnerChanged)
                    & NotificationDelivery::channel.eq(channel),
            )
            .first()
    };
    let gained = told(&successor, NotificationChannel::InApp)
        .await?
        .expect("the new owner is told");
    assert_eq!(gained.title, format!("{} is now yours", folder.name));
    assert_eq!(gained.path, Some(format!("/folders/{}", folder.id)));
    assert!(told(&successor, NotificationChannel::Email).await?.is_some());
    let lost = told(&owner, NotificationChannel::InApp)
        .await?
        .expect("the previous owner is told");
    assert_eq!(lost.title, format!("{} was given to {}", folder.name, successor.name));
    assert_eq!(lost.path, None);

    Ok(())
}

#[laravel::test]
async fn an_owner_who_left_is_not_told(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ReassignFolders).await?;
    let leaver = member_of(&tenant).await?;
    let successor = member_of(&tenant).await?;
    let folder = folder_of(&tenant, &leaver).await?;
    TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(leaver.id))
        .delete()
        .await?;

    request(&app, "PUT", format!("/folders/{}/owner", folder.id), &tenant, &admin)
        .json(json!({ "user_id": successor.id }))
        .await
        .assert_redirect();

    let deliveries = NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(leaver.id)
                & NotificationDelivery::r#type.eq(NotificationType::FolderOwnerChanged),
        )
        .get()
        .await?;
    assert!(!deliveries.is_empty());
    assert!(deliveries.iter().all(|delivery| {
        delivery.status == DeliveryStatus::Skipped && delivery.skip_reason == Some(SkipReason::NotMember)
    }));

    Ok(())
}

#[laravel::test]
async fn admins_find_folders_whose_owner_left(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ReassignFolders).await?;
    let stayer = member_of(&tenant).await?;
    let leaver = member_of(&tenant).await?;
    folder_of(&tenant, &stayer).await?;
    let orphan = folder_of(&tenant, &leaver).await?;
    TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id) & TenantUser::user_id.eq(leaver.id))
        .delete()
        .await?;
    let other = Tenant::factory().create().await?;
    let elsewhere = member_of(&other).await?;
    folder_of(&other, &elsewhere).await?;

    request(&app, "GET", "/organization/folders".into(), &tenant, &admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/Folders")
        .has_count("folders", 2);
    request(
        &app,
        "GET",
        "/organization/folders?orphaned=true".into(),
        &tenant,
        &admin,
    )
    .await
    .assert_inertia()
    .has_count("folders", 1)
    .equals("folders.0.id", orphan.id.to_string())
    .equals("folders.0.owner_is_member", false);

    Ok(())
}

#[laravel::test]
async fn the_owner_and_admins_see_a_folders_history(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ReassignFolders).await?;

    request(&app, "POST", "/folders".into(), &tenant, &owner)
        .json(json!({ "name": "Contracts" }))
        .await
        .assert_redirect();
    let folder = Folder::query()
        .filter(Folder::tenant_id.eq(tenant.id))
        .first()
        .await?
        .expect("the folder was created");
    request(&app, "PATCH", format!("/folders/{}", folder.id), &tenant, &owner)
        .json(json!({ "name": "Signed contracts" }))
        .await
        .assert_redirect();
    share(
        &app,
        &tenant,
        &owner,
        &folder,
        json!({ "visibility": "private", "user_ids": [colleague.id], "adding_user_ids": [colleague.id] }),
    )
    .await;
    let document = document_of(&tenant, &owner).await?;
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
    request(&app, "DELETE", format!("/folders/{}", folder.id), &tenant, &owner)
        .await
        .assert_redirect();

    let history = format!("/folders/{}/history", folder.id);
    request(&app, "GET", history.clone(), &tenant, &colleague)
        .await
        .assert_forbidden();
    request(&app, "GET", history.clone(), &tenant, &owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Folders/History")
        .has_count("entries", 5)
        .equals("folder.deleted", true)
        .equals("entries.0.summary", "Folder deleted")
        .equals("entries.1.summary", format!("Added {}", document.original_filename))
        .equals("entries.3.summary", "Renamed")
        .equals("entries.4.summary", "Folder created")
        .equals("entries.4.actor_name", owner.name.clone());
    request(&app, "GET", history.clone(), &tenant, &admin).await.assert_ok();
    request(&app, "GET", history, &tenant, &owner)
        .header("Cookie", "language=dv")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("entries.0.summary", "ފޯލްޑަރު ފޮހެލި")
        .equals(
            "entries.1.summary",
            format!("\u{2068}{}\u{2069} އިތުރުކުރި", document.original_filename),
        );

    let sharing = FolderLog::query()
        .filter(FolderLog::folder_id.eq(folder.id) & FolderLog::action.eq("sharing.updated"))
        .first()
        .await?
        .expect("sharing is recorded");
    let shared_with = format!("{} ({})", colleague.name, colleague.email);
    assert_eq!(
        sharing.details(),
        [
            format!("Shared with {shared_with}"),
            format!("{shared_with} may add documents")
        ]
    );

    Ok(())
}

#[laravel::test]
async fn another_organizations_folder_stays_out_of_reach(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ReassignFolders).await?;
    let other = Tenant::factory().create().await?;
    let their_owner = member_of(&other).await?;
    let theirs = folder_of(&other, &their_owner).await?;

    request(&app, "GET", format!("/folders/{}/history", theirs.id), &tenant, &admin)
        .await
        .assert_not_found();
    request(&app, "PUT", format!("/folders/{}/owner", theirs.id), &tenant, &admin)
        .json(json!({ "user_id": admin.id }))
        .await
        .assert_not_found();

    Ok(())
}
