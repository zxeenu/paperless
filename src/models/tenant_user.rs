use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Tenant, User};

#[model]
pub struct TenantUser {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub role: String,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl TenantUser {
    pub async fn is_member(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<bool> {
        TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user_id))
            .exists()
            .await
    }
}

#[factory(TenantUser)]
pub struct TenantUserFactory;

impl TenantUserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TenantUser> {
        create!(TenantUser {
            tenant_id: fake.uuid(),
            user_id: fake.uuid(),
            role: "member",
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |membership, _| membership.tenant_id(tenant_id))
    }

    pub fn for_user(self, user_id: uuid::Uuid) -> Self {
        self.state(move |membership, _| membership.user_id(user_id))
    }
}
