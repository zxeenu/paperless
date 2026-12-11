use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";

/// The nonce in a policy's `script-src`.
fn nonce_of(policy: &str) -> String {
    policy
        .split("'nonce-")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .expect("the policy has a nonce")
        .to_string()
}

#[laravel::test]
async fn pages_report_what_their_policy_would_block_and_carry_its_nonce(app: Application) -> laravel::Result<()> {
    let response = app.get("/login").header("Host", PLATFORM).await;
    response
        .assert_ok()
        .assert_header_missing("content-security-policy")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin")
        .assert_header_contains("permissions-policy", "camera=()")
        .assert_header("cross-origin-opener-policy", "same-origin")
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header("x-content-type-options", "nosniff")
        // Only production promises HTTPS for a year.
        .assert_header_missing("strict-transport-security");

    let policy = response
        .header("content-security-policy-report-only")
        .expect("a report-only policy")
        .to_string();
    assert!(policy.contains("object-src 'none'"), "{policy}");
    assert!(policy.contains("report-uri /api/csp-reports"), "{policy}");

    // The page's own inline script carries the same nonce, and each request gets a new one.
    let nonce = nonce_of(&policy);
    response.assert_see(&format!("<script nonce=\"{nonce}\">"));
    let again = app.get("/login").header("Host", PLATFORM).await;
    let next = nonce_of(again.header("content-security-policy-report-only").expect("a policy"));
    assert_ne!(nonce, next);

    Ok(())
}

fn enforcing() -> Application {
    app::testing::configure().with_envs([("CSP_MODE", "enforce")]).create()
}

#[laravel::test(app = enforcing)]
async fn an_enforced_policy_blocks_rather_than_reports(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .header("Host", PLATFORM)
        .await
        .assert_ok()
        .assert_header_contains("content-security-policy", "script-src 'nonce-")
        .assert_header_missing("content-security-policy-report-only");

    Ok(())
}

#[laravel::test]
async fn browsers_can_report_violations(app: Application) -> laravel::Result<()> {
    app.post("/api/csp-reports")
        .header("Host", PLATFORM)
        .header("Content-Type", "application/csp-report")
        .body(r#"{"csp-report":{"blocked-uri":"https://evil.example/x.js","violated-directive":"script-src"}}"#)
        .await
        .assert_status(204);

    Ok(())
}
