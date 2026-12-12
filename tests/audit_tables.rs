use app::models::{
    Document, DocumentDownload, DocumentWorkflowAuditLog, DownloadAction, ImpersonationLog, Tenant, User, UserLog,
};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";

const AUDIT_TABLES: [&str; 4] = [
    "document_workflow_audit_logs",
    "user_logs",
    "impersonation_logs",
    "document_downloads",
];

/// Whether the statement was refused as a change to an audit table.
macro_rules! refused {
    ($sql:literal) => {
        match db::query!($sql).statement().await {
            Ok(_) => false,
            Err(error) => error.to_string().contains("is an audit table"),
        }
    };
}

async fn one_entry_in_each(tenant: &Tenant) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    DocumentWorkflowAuditLog::factory().create().await?;
    UserLog::record(user.id, Some(tenant.id), Some(user.id), "member.added", None).await?;
    create!(ImpersonationLog {
        tenant_id: Some(tenant.id),
        impersonator_id: user.id,
        user_id: user.id,
        impersonator_name: user.name.clone(),
        impersonator_email: user.email.clone(),
        user_name: user.name.clone(),
        user_email: user.email.clone(),
        method: "GET",
        path: "/documents",
        status: 200,
        ip_address: None::<String>,
    })
    .await?;
    DocumentDownload::record(&user, &document, &document, None, DownloadAction::Downloaded).await?;

    Ok(())
}

#[laravel::test]
async fn audit_entries_can_be_added_but_never_changed_or_removed(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    one_entry_in_each(&tenant).await?;

    assert!(refused!(
        "UPDATE document_workflow_audit_logs SET action = 'workflow.approved'"
    ));
    assert!(refused!("DELETE FROM document_workflow_audit_logs"));
    assert!(refused!("UPDATE user_logs SET actor_name = 'Someone else'"));
    assert!(refused!("DELETE FROM user_logs"));
    assert!(refused!("UPDATE impersonation_logs SET tenant_id = NULL"));
    assert!(refused!("DELETE FROM impersonation_logs"));
    assert!(refused!("UPDATE document_downloads SET user_email = NULL"));
    assert!(refused!("DELETE FROM document_downloads"));

    for table in AUDIT_TABLES {
        assert_eq!(db::table(table).count().await?, 1, "{table} kept its entry");
    }

    Ok(())
}

#[laravel::test]
async fn deleting_an_organization_keeps_its_logs(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let former_member = User::factory().create().await?;
    UserLog::record(
        former_member.id,
        Some(tenant.id),
        Some(admin.id),
        "member.removed",
        None,
    )
    .await?;
    create!(ImpersonationLog {
        tenant_id: Some(tenant.id),
        impersonator_id: admin.id,
        user_id: former_member.id,
        impersonator_name: admin.name.clone(),
        impersonator_email: admin.email.clone(),
        user_name: former_member.name.clone(),
        user_email: former_member.email.clone(),
        method: "GET",
        path: "/documents",
        status: 200,
        ip_address: None::<String>,
    })
    .await?;

    app.delete(format!("/platform/tenants/{}", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert!(Tenant::find(tenant.id).await?.is_none());
    assert_eq!(
        UserLog::query()
            .filter(UserLog::tenant_id.eq(Some(tenant.id)))
            .count()
            .await?,
        1
    );
    assert_eq!(
        ImpersonationLog::query()
            .filter(ImpersonationLog::tenant_id.eq(Some(tenant.id)))
            .count()
            .await?,
        1
    );

    Ok(())
}
