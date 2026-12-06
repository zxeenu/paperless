use std::time::Duration;

use app::models::{Document, Lockable, Tenant};
use laravel::testing::prelude::*;

#[laravel::test]
async fn models_can_be_locked(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    let lock = document.lock(Duration::from_secs(60))?;

    assert!(lock.acquire().await?);

    lock.release().await?;

    Ok(())
}

#[laravel::test]
async fn a_model_cannot_be_locked_twice_simultaneously(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    let first = document.lock(Duration::from_secs(60))?;
    let second = document.lock(Duration::from_secs(60))?;

    assert!(first.acquire().await?);
    assert!(!second.acquire().await?);

    first.release().await?;

    assert!(second.acquire().await?);

    second.release().await?;

    Ok(())
}

#[laravel::test]
async fn different_models_can_be_locked_independently(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let first_document = Document::factory().for_tenant(tenant.id).create().await?;
    let second_document = Document::factory().for_tenant(tenant.id).create().await?;

    let first_lock = first_document.lock(Duration::from_secs(60))?;
    let second_lock = second_document.lock(Duration::from_secs(60))?;

    assert!(first_lock.acquire().await?);
    assert!(second_lock.acquire().await?);

    first_lock.release().await?;
    second_lock.release().await?;

    Ok(())
}
