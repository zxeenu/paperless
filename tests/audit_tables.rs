use app::grants::{self, AUDIT_TABLES, Difference};
use app::models::{
    Document, DocumentDownload, DocumentWorkflowAuditLog, DownloadAction, Folder, FolderLog, ImpersonationLog,
    LegalAcceptance, Tenant, User, UserLog,
};
use laravel::db::{self, AnyTransaction, Driver};
use laravel::model::create;
use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";

/// Runs `sql` as `app_user`, the user the app logs in as, rather than the tests' superuser.
async fn as_app_user(sql: &'static str) -> laravel::Result<()> {
    db::transaction(async |tx: &mut AnyTransaction<'_>| {
        tx.query("SET LOCAL ROLE app_user").statement().await?;
        tx.query(sql).statement().await?;
        Ok(())
    })
    .await
}

/// Whether `app_user` was refused `sql` for lack of privileges.
async fn refused(sql: &'static str) -> bool {
    as_app_user(sql)
        .await
        .is_err_and(|error| error.to_string().contains("permission denied"))
}

/// Database users are PostgreSQL's; the role is shared by every test database on the server, so
/// another test may have just created it.
async fn on_postgres_with_app_user() -> laravel::Result<bool> {
    if db::default_connection()?.driver() != Driver::Postgres {
        return Ok(false);
    }
    let _ = db::query!("CREATE ROLE app_user NOLOGIN").statement().await;

    Ok(true)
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
    let folder = Folder::factory()
        .for_tenant(tenant.id)
        .owned_by(user.id)
        .create()
        .await?;
    FolderLog::record(&folder, &user, "folder.created", None).await?;
    create!(LegalAcceptance {
        kind: app::legal::LegalDocumentKind::Terms,
        version: "2026-01-01",
        sha256: app::digest::sha256("# Terms"),
        user_id: user.id,
        user_name: user.name.clone(),
        user_email: user.email.clone(),
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn the_app_can_add_and_read_audit_entries_but_never_change_or_remove_them(
    _app: Application,
) -> laravel::Result<()> {
    if !on_postgres_with_app_user().await? {
        return Ok(());
    }
    let tenant = Tenant::factory().create().await?;
    one_entry_in_each(&tenant).await?;
    assert_eq!(grants::apply().await?, vec![]);

    for table in AUDIT_TABLES {
        assert!(grants::intended(table).contains(&"INSERT"), "{table} takes new entries");
    }
    assert!(as_app_user("SELECT count(*) FROM user_logs").await.is_ok());
    assert!(refused("UPDATE document_workflow_audit_logs SET action = 'workflow.approved'").await);
    assert!(refused("DELETE FROM document_workflow_audit_logs").await);
    assert!(refused("UPDATE user_logs SET actor_name = 'Someone else'").await);
    assert!(refused("DELETE FROM user_logs").await);
    assert!(refused("UPDATE impersonation_logs SET tenant_id = NULL").await);
    assert!(refused("DELETE FROM impersonation_logs").await);
    assert!(refused("UPDATE document_downloads SET user_email = NULL").await);
    assert!(refused("TRUNCATE document_downloads").await);
    assert!(refused("UPDATE folder_logs SET folder_name = 'Something else'").await);
    assert!(refused("DELETE FROM folder_logs").await);
    assert!(refused("UPDATE legal_acceptances SET user_email = 'someone@example.com'").await);
    assert!(refused("DELETE FROM legal_acceptances").await);
    assert!(refused("DELETE FROM migrations").await);

    // Every other table is the app's to change.
    assert!(as_app_user("UPDATE users SET name = name").await.is_ok());
    assert!(as_app_user("DELETE FROM sessions").await.is_ok());

    for table in AUDIT_TABLES {
        assert_eq!(db::table(table).count().await?, 1, "{table} kept its entry");
    }

    Ok(())
}

#[laravel::test]
async fn db_grants_puts_back_privileges_that_differ(app: Application) -> laravel::Result<()> {
    if !on_postgres_with_app_user().await? {
        app.command("db:grants").await.assert_successful();
        return Ok(());
    }
    assert_eq!(grants::apply().await?, vec![]);

    db::query!("GRANT UPDATE ON user_logs TO app_user").statement().await?;
    db::query!("REVOKE DELETE ON sessions FROM app_user")
        .statement()
        .await?;
    assert_eq!(
        grants::differences().await?,
        vec![
            Difference {
                table: "sessions".to_string(),
                missing: vec!["DELETE".to_string()],
                extra: vec![],
            },
            Difference {
                table: "user_logs".to_string(),
                missing: vec![],
                extra: vec!["UPDATE".to_string()],
            },
        ]
    );

    app.command("db:grants").await.assert_successful();
    assert_eq!(grants::differences().await?, vec![]);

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
