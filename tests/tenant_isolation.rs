//! One organization must never reach another's records, even through someone who belongs to
//! both. Ada is an admin with every permission in organization A, and also a member of B who
//! uploaded, created or asked for everything of B's used here. On A's domain her own permissions
//! would allow every request, so only the organization scoping can refuse them.

use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowRecall,
    NotificationDelivery, NotificationType, PermissionAssignment, PermissionName, RecallStatus, Role, RoleAssignment,
    Tenant, TenantOwned, TenantUser, User, WorkflowStatus,
};
use app::notifications::{Notification, notify};
use app::testing::grant;
use laravel::testing::prelude::*;
use laravel::{broadcast, mail};
use serde_json::{Value, json};

async fn member_of(tenant: &Tenant, user: &User) -> laravel::Result<()> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(())
}

async fn holding_everything(tenant: &Tenant, user: &User) -> laravel::Result<()> {
    for name in PermissionName::ALL {
        grant(tenant.id, user, name).await?;
    }

    Ok(())
}

struct World {
    a: Tenant,
    b: Tenant,
    ada: User,
    /// Only in B.
    bea: User,
    document: Document,
    draft: DocumentWorkflow,
    running: DocumentWorkflow,
    approved: DocumentWorkflow,
    recall: DocumentWorkflowRecall,
    role: Role,
    role_assignment: RoleAssignment,
    permission_assignment: PermissionAssignment,
    role_in_a: Role,
}

async fn world() -> laravel::Result<World> {
    let a = Tenant::factory().create().await?;
    let b = Tenant::factory().create().await?;
    let ada = User::factory().create().await?;
    let bea = User::factory().create().await?;
    member_of(&a, &ada).await?;
    member_of(&b, &ada).await?;
    member_of(&b, &bea).await?;
    holding_everything(&a, &ada).await?;
    holding_everything(&b, &ada).await?;

    let uploaded = || Document::factory().for_tenant(b.id).uploaded_by(ada.id).create();
    let document = uploaded().await?;

    let draft = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &uploaded().await?)
        .for_(DocumentWorkflow::created_by_user, &ada)
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &draft)
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &ada)
        .create()
        .await?;

    let running = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &uploaded().await?)
        .for_(DocumentWorkflow::created_by_user, &ada)
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &running)
        .active()
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &ada)
        .create()
        .await?;

    let signed = uploaded().await?;
    let approved = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &uploaded().await?)
        .for_(DocumentWorkflow::created_by_user, &ada)
        .state(move |workflow, _| {
            workflow
                .status(WorkflowStatus::Approved)
                .signed_document_id(Some(signed.id))
        })
        .create()
        .await?;

    let recalling = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &uploaded().await?)
        .for_(DocumentWorkflow::created_by_user, &ada)
        .state(|workflow, _| workflow.status(WorkflowStatus::RecallPending))
        .create()
        .await?;
    let recall = DocumentWorkflowRecall::factory()
        .for_(DocumentWorkflowRecall::document_workflow, &recalling)
        .for_(DocumentWorkflowRecall::requested_by_user, &ada)
        .create()
        .await?;

    let role = Role::factory().for_tenant(b.id).create().await?;
    let role_assignment = RoleAssignment::factory()
        .for_(RoleAssignment::role, &role)
        .for_(RoleAssignment::user, &bea)
        .create()
        .await?;
    let permission_assignment = PermissionAssignment::query()
        .filter(PermissionAssignment::tenant_id.eq(b.id) & PermissionAssignment::user_id.eq(ada.id))
        .first()
        .await?
        .expect("Ada's grants in B");
    let role_in_a = Role::factory().for_tenant(a.id).create().await?;

    Ok(World {
        a,
        b,
        ada,
        bea,
        document,
        draft,
        running,
        approved,
        recall,
        role,
        role_assignment,
        permission_assignment,
        role_in_a,
    })
}

#[laravel::test]
async fn nothing_of_another_organization_is_reachable_by_id(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let _mail = mail::fake();
    let w = world().await?;
    let save_workflow = json!({ "name": "Taken", "levels": [{ "name": "Review", "user_ids": [w.ada.id] }] });

    let requests: Vec<(&str, String, Value)> = vec![
        (
            "PATCH",
            format!("/documents/{}", w.document.id),
            json!({ "original_filename": "taken.pdf", "version": w.document.version }),
        ),
        ("GET", format!("/documents/{}/download-link", w.document.id), json!({})),
        (
            "POST",
            format!("/documents/{}/workflows", w.document.id),
            save_workflow.clone(),
        ),
        ("GET", format!("/workflows/{}", w.draft.id), json!({})),
        ("PUT", format!("/workflows/{}", w.draft.id), save_workflow),
        (
            "PUT",
            format!("/workflows/{}/fields", w.draft.id),
            json!({ "fields": [] }),
        ),
        (
            "GET",
            format!("/workflows/{}/signature-placement", w.draft.id),
            json!({}),
        ),
        ("POST", format!("/workflows/{}/start", w.draft.id), json!({})),
        ("DELETE", format!("/workflows/{}", w.draft.id), json!({})),
        ("GET", format!("/workflows/{}/approvals", w.running.id), json!({})),
        ("GET", format!("/workflows/{}/review", w.running.id), json!({})),
        (
            "POST",
            format!("/workflows/{}/decision", w.running.id),
            json!({ "decision": "reject", "reason": "Taken." }),
        ),
        (
            "POST",
            format!("/workflows/{}/recalls", w.running.id),
            json!({ "reason": "Taken." }),
        ),
        (
            "POST",
            format!("/workflows/{}/signed-document", w.approved.id),
            json!({}),
        ),
        (
            "GET",
            format!("/workflows/{}/signed-document/download-link", w.approved.id),
            json!({}),
        ),
        (
            "PUT",
            format!("/workflow-recalls/{}", w.recall.id),
            json!({ "decision": "refuse" }),
        ),
        ("DELETE", format!("/workflow-recalls/{}", w.recall.id), json!({})),
        (
            "PATCH",
            format!("/roles/{}", w.role.id),
            json!({ "name": "Taken", "permissions": [] }),
        ),
        ("POST", format!("/roles/{}/copies", w.role.id), json!({})),
        ("POST", format!("/roles/{}/protection", w.role.id), json!({})),
        ("DELETE", format!("/roles/{}/protection", w.role.id), json!({})),
        ("DELETE", format!("/roles/{}", w.role.id), json!({})),
        (
            "PATCH",
            format!("/role-assignments/{}", w.role_assignment.id),
            json!({ "expires_at": null, "active": false }),
        ),
        (
            "DELETE",
            format!("/role-assignments/{}", w.role_assignment.id),
            json!({}),
        ),
        (
            "PATCH",
            format!("/permission-assignments/{}", w.permission_assignment.id),
            json!({ "expires_at": null, "active": false }),
        ),
        (
            "DELETE",
            format!("/permission-assignments/{}", w.permission_assignment.id),
            json!({}),
        ),
        (
            "PATCH",
            format!("/users/{}", w.bea.id),
            json!({ "name": "Taken", "email": "taken@example.com" }),
        ),
        ("GET", format!("/users/{}/access", w.bea.id), json!({})),
        ("POST", format!("/users/{}/impersonation", w.bea.id), json!({})),
        ("POST", format!("/users/{}/password-reset", w.bea.id), json!({})),
        ("POST", format!("/users/{}/password-reset-link", w.bea.id), json!({})),
        (
            "POST",
            format!("/users/{}/permission-assignments", w.bea.id),
            json!({ "permission": "users.view" }),
        ),
        (
            "POST",
            format!("/users/{}/role-assignments", w.bea.id),
            json!({ "role_id": w.role_in_a.id }),
        ),
        ("DELETE", format!("/users/{}/membership", w.bea.id), json!({})),
    ];

    let mut reached = Vec::new();
    for (method, path, body) in requests {
        let request = match method {
            "GET" => app.get(&path),
            "POST" => app.post(&path),
            "PUT" => app.put(&path),
            "PATCH" => app.patch(&path),
            _ => app.delete(&path),
        };
        let response = request
            .header("Host", &w.a.domain)
            .header("Accept", "application/json")
            .acting_as(&w.ada)
            .json(body)
            .await;

        let status = response.status().as_u16();
        if status != 404 && status != 403 {
            reached.push(format!("{method} {path} answered {status}"));
        }
    }
    assert!(reached.is_empty(), "reached B from A:\n{}", reached.join("\n"));

    // And nothing of B's changed.
    let document = Document::find_or_fail(w.document.id).await?;
    assert_eq!(document.original_filename, w.document.original_filename);
    assert_eq!(
        DocumentWorkflow::query()
            .filter(DocumentWorkflow::original_document_id.eq(w.document.id))
            .count()
            .await?,
        0
    );
    let draft = DocumentWorkflow::find_or_fail(w.draft.id).await?;
    assert_eq!(
        (draft.status, draft.deleted_at.is_none()),
        (WorkflowStatus::Draft, true)
    );
    assert_eq!(
        DocumentWorkflow::find_or_fail(w.running.id).await?.status,
        WorkflowStatus::Pending
    );
    assert_eq!(
        DocumentWorkflowRecall::find_or_fail(w.recall.id).await?.status,
        RecallStatus::Pending
    );
    let role = Role::find_or_fail(w.role.id).await?;
    assert_eq!((role.name, role.deleted_at.is_none()), (w.role.name.clone(), true));
    let assignment = RoleAssignment::find_or_fail(w.role_assignment.id).await?;
    assert!(assignment.deactivated_at.is_none() && assignment.deleted_at.is_none());
    let grant = PermissionAssignment::find_or_fail(w.permission_assignment.id).await?;
    assert!(grant.deactivated_at.is_none() && grant.deleted_at.is_none());
    assert_eq!(User::find_or_fail(w.bea.id).await?.name, w.bea.name);
    assert!(TenantUser::is_member(w.b.id, w.bea.id).await?);
    assert!(!TenantUser::is_member(w.a.id, w.bea.id).await?);

    Ok(())
}

#[laravel::test]
async fn lists_show_only_the_current_organization(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let _mail = mail::fake();
    let w = world().await?;
    notify(
        w.b.id,
        &[w.ada.id],
        Notification {
            r#type: NotificationType::SignatureRequested,
            title: "B's news".to_string(),
            body: "Only for B.".to_string(),
            path: None,
        },
    )
    .await?;

    let page = |path: &str| app.get(path).header("Host", &w.a.domain).acting_as(&w.ada);

    page("/documents").await.assert_inertia().has_count("documents", 0);
    page("/workflows").await.assert_inertia().has_count("workflows", 0);
    page("/organization/documents")
        .await
        .assert_inertia()
        .has_count("documents", 0);
    page("/organization/workflows")
        .await
        .assert_inertia()
        .has_count("workflows", 0);
    page("/organization/notifications")
        .await
        .assert_inertia()
        .has_count("deliveries", 0);
    page("/notifications?channel=all")
        .await
        .assert_inertia()
        .has_count("notifications", 0);
    page("/dashboard")
        .await
        .assert_inertia()
        .equals("unread_notifications", 0);
    page("/users")
        .await
        .assert_inertia()
        .satisfies("users", |users: Vec<Value>| {
            users.iter().all(|user| user["email"] != w.bea.email.as_str())
        });
    page("/roles")
        .await
        .assert_inertia()
        .satisfies("roles", |roles: Vec<Value>| {
            roles.iter().all(|role| role["id"] != w.role.id.to_string().as_str())
        });
    page("/organization")
        .await
        .assert_inertia()
        .satisfies("recall_approval.members", |members: Vec<Value>| {
            members.iter().all(|member| member["email"] != w.bea.email.as_str())
        });
    app.get("/eligible-signatories")
        .header("Host", &w.a.domain)
        .header("Accept", "application/json")
        .acting_as(&w.ada)
        .await
        .assert_ok()
        .assert_json_path_where("signatories", |signatories: Vec<Value>| {
            signatories
                .iter()
                .all(|signatory| signatory["email"] != w.bea.email.as_str())
        });

    // Marking B's notification read from A does nothing.
    let delivery = NotificationDelivery::inbox(w.b.id, w.ada.id)
        .first()
        .await?
        .expect("B's notification");
    app.post("/notification-reads")
        .header("Host", &w.a.domain)
        .acting_as(&w.ada)
        .json(json!({ "id": delivery.id }))
        .await;
    assert!(NotificationDelivery::find_or_fail(delivery.id).await?.read_at.is_none());

    Ok(())
}

#[laravel::test]
async fn members_of_one_organization_cannot_use_anothers_domain(app: Application) -> laravel::Result<()> {
    let w = world().await?;

    for path in ["/dashboard", "/documents", "/workflows", "/notifications"] {
        let status = app
            .get(path)
            .header("Host", &w.a.domain)
            .acting_as(&w.bea)
            .await
            .status()
            .as_u16();
        assert!(
            !(200..300).contains(&status),
            "{path} on A answered {status} for a member of only B"
        );
    }

    Ok(())
}

fn app_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "paperless-test"),
            ("REVERB_APP_KEY", "paperless-test-key"),
            ("REVERB_APP_SECRET", "paperless-test-secret"),
        ])
        .create()
}

#[laravel::test(app = app_with_reverb)]
async fn only_members_hear_an_organizations_document_and_workflow_changes(app: Application) -> laravel::Result<()> {
    let a = Tenant::factory().create().await?;
    let b = Tenant::factory().create().await?;
    let bea = User::factory().create().await?;
    member_of(&b, &bea).await?;

    for topic in ["documents", "workflows"] {
        let subscribe = |tenant: &Tenant| {
            app.post("/broadcasting/auth").acting_as(&bea).json(json!({
                "socket_id": "1234.5678",
                "channel_name": format!("private-tenants.{}.{topic}", tenant.id),
            }))
        };

        subscribe(&b).await.assert_ok();
        subscribe(&a).await.assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn records_are_refused_for_another_organization(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    document.ensure_belongs_to(tenant.id)?;
    let error = document
        .ensure_belongs_to(other.id)
        .expect_err("another organization's document");
    assert!(error.to_string().contains("A Document of organization"));

    Ok(())
}
