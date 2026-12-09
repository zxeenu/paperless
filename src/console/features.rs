use laravel::console::{Console, command};
use laravel::feature::{self, AnyFlag, Global, HasFeatures as _};

use crate::features;
use crate::models::Tenant;

/// Show where each feature stands: app-wide ones, or one organization's with `--tenant`.
#[command("feature:list")]
async fn feature_list(
    /// The organization's slug, to show its features.
    #[arg(long)]
    tenant: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    match tenant {
        Some(slug) => {
            let Some(tenant) = find_tenant(&slug, console).await? else {
                return Ok(1);
            };
            for flag in feature::defined().filter(AnyFlag::is_for::<Tenant>) {
                let on = tenant.features().active(flag.clone()).await?;
                console.line(format!("{}: {}", flag.name(), state(on)));
            }
        }
        None => {
            for flag in feature::defined() {
                if flag.is_for::<Global>() {
                    let on = feature::active(flag.clone()).await?;
                    console.line(format!("{}: {}", flag.name(), state(on)));
                } else if flag.is_for::<Tenant>() {
                    console.line(format!("{}: per organization (--tenant <slug>)", flag.name()));
                }
            }
        }
    }

    Ok(0)
}

/// Turn a feature on, app-wide such as `ops_telegram`, or for one organization with `--tenant`.
#[command("feature:enable")]
async fn feature_enable(
    /// The feature's name, from `feature:list`.
    name: String,
    /// The organization's slug, for a feature switched per organization.
    #[arg(long)]
    tenant: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    switch(name, tenant, true, console).await
}

/// Turn a feature off, app-wide or for one organization with `--tenant`.
#[command("feature:disable")]
async fn feature_disable(
    /// The feature's name, from `feature:list`.
    name: String,
    /// The organization's slug, for a feature switched per organization.
    #[arg(long)]
    tenant: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    switch(name, tenant, false, console).await
}

async fn switch(name: String, tenant: Option<String>, on: bool, console: &mut Console) -> laravel::Result<u8> {
    let Some(flag) = feature::find(&name) else {
        console.error(format!("There's no feature called `{name}`; see `feature:list`."));
        return Ok(1);
    };

    match tenant {
        Some(slug) => {
            if !flag.is_for::<Tenant>() {
                console.error(format!(
                    "`{name}` is switched app-wide, not per organization; leave out --tenant."
                ));
                return Ok(1);
            }
            let Some(tenant) = find_tenant(&slug, console).await? else {
                return Ok(1);
            };
            features::switch(flag, Some(&tenant), on, None).await?;
            console.success(format!("`{name}` is {} for {}.", state(on), tenant.name));
        }
        None => {
            if !flag.is_for::<Global>() {
                console.error(format!(
                    "`{name}` is switched per organization; name one with --tenant <slug>."
                ));
                return Ok(1);
            }
            features::switch(flag, None, on, None).await?;
            console.success(format!("`{name}` is {}.", state(on)));
        }
    }

    Ok(0)
}

async fn find_tenant(slug: &str, console: &mut Console) -> laravel::Result<Option<Tenant>> {
    let tenant = Tenant::query().filter(Tenant::slug.eq(slug)).first().await?;
    if tenant.is_none() {
        console.error(format!("There's no organization with the slug `{slug}`."));
    }

    Ok(tenant)
}

fn state(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}
