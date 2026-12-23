use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, row};
use laravel::time::Timestamp;
use model_macros::tenant_owned;

use crate::models::permission::allow_with;
use crate::models::{PermissionName, Tenant, User};

/// A named set of an organization's members, such as HR, that folders can be shared with.
/// Deleted groups keep their members and grants, but grant nothing.
#[tenant_owned]
#[model]
pub struct Group {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub name: String,
    pub description: Option<String>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[has_many]
    pub members: HasMany<GroupMember>,
    #[has_many]
    pub share_grants: HasMany<GroupShareGrant>,
}

impl Group {
    /// Matches the tenant's groups that haven't been deleted.
    pub fn active_in(tenant_id: uuid::Uuid) -> Condition {
        Group::tenant_id.eq(tenant_id) & Group::deleted_at.is_null()
    }

    /// Matches the tenant's groups that haven't been deleted and that the user is in.
    pub fn with_member(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> Condition {
        let memberships = GroupMember::scoped(tenant_id)
            .filter(GroupMember::user_id.eq(user_id))
            .select_column(GroupMember::group_id);

        Group::active_in(tenant_id) & Group::id.is_in(memberships)
    }

    /// Deleted groups are treated as if they didn't exist.
    pub fn ensure_exists(&self) -> laravel::Result<()> {
        laravel::abort_if(self.deleted_at.is_some(), StatusCode::NOT_FOUND)
    }

    pub async fn soft_delete(&mut self, by_user_id: uuid::Uuid) -> laravel::Result<()> {
        self.update()
            .deleted_at(Some(laravel::now().timestamp()))
            .deleted_by_user_id(Some(by_user_id))
            .await?;

        Ok(())
    }

    /// The groups in the tenant the user may share things with: every group for those who manage
    /// groups, otherwise the ones an admin granted them.
    pub async fn shareable_by(user: &User, tenant_id: uuid::Uuid) -> laravel::Result<Vec<Group>> {
        let mut groups = Group::scoped(tenant_id).filter(Group::active_in(tenant_id));
        if !user.has_permission(tenant_id, PermissionName::ManageGroups).await? {
            let granted = GroupShareGrant::scoped(tenant_id)
                .filter(GroupShareGrant::user_id.eq(user.id))
                .select_column(GroupShareGrant::group_id);
            groups = groups.filter(Group::id.is_in(granted));
        }

        groups.order_by(Group::name.asc()).get().await
    }

    /// Makes exactly `user_ids` the group's members.
    pub async fn sync_members(&self, user_ids: &[uuid::Uuid]) -> laravel::Result<()> {
        GroupMember::scoped(self.tenant_id)
            .filter(GroupMember::group_id.eq(self.id) & GroupMember::user_id.is_not_in(user_ids))
            .delete()
            .await?;
        let current = GroupMember::scoped(self.tenant_id)
            .filter(GroupMember::group_id.eq(self.id))
            .pluck(GroupMember::user_id)
            .await?;

        GroupMember::insert(missing_from(&current, user_ids).into_iter().map(|user_id| {
            row!(GroupMember {
                tenant_id: self.tenant_id,
                group_id: self.id,
                user_id: user_id,
            })
        }))
        .await?;

        Ok(())
    }

    /// Makes exactly `user_ids` the people who may share with the group.
    pub async fn sync_share_grants(&self, user_ids: &[uuid::Uuid]) -> laravel::Result<()> {
        GroupShareGrant::scoped(self.tenant_id)
            .filter(GroupShareGrant::group_id.eq(self.id) & GroupShareGrant::user_id.is_not_in(user_ids))
            .delete()
            .await?;
        let current = GroupShareGrant::scoped(self.tenant_id)
            .filter(GroupShareGrant::group_id.eq(self.id))
            .pluck(GroupShareGrant::user_id)
            .await?;

        GroupShareGrant::insert(missing_from(&current, user_ids).into_iter().map(|user_id| {
            row!(GroupShareGrant {
                tenant_id: self.tenant_id,
                group_id: self.id,
                user_id: user_id,
            })
        }))
        .await?;

        Ok(())
    }
}

/// The `user_ids` not in `current`, each once, in their order.
fn missing_from(current: &[uuid::Uuid], user_ids: &[uuid::Uuid]) -> Vec<uuid::Uuid> {
    let mut missing = Vec::new();
    for &user_id in user_ids {
        if !current.contains(&user_id) && !missing.contains(&user_id) {
            missing.push(user_id);
        }
    }
    missing
}

/// Puts a member of the organization in a group.
#[tenant_owned]
#[model]
pub struct GroupMember {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub group_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub group: BelongsTo<Group>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

/// Lets a member share things with a group. Not needed by those who manage groups.
#[tenant_owned]
#[model]
pub struct GroupShareGrant {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub group_id: uuid::Uuid,
    pub user_id: uuid::Uuid,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub group: BelongsTo<Group>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

/// Who may manage the tenant's groups, their members, and who may share with them.
pub struct GroupPolicy;

#[policy]
impl GroupPolicy {
    pub async fn manage(user: &User) -> laravel::Result<Access> {
        allow_with(user, PermissionName::ManageGroups, "users.notAllowedToManageGroups").await
    }
}

#[factory(Group)]
pub struct GroupFactory;

impl GroupFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Group> {
        create!(Group {
            tenant: Tenant::factory(),
            name: format!("Group {}", fake.uuid()),
            description: None::<String>,
        })
    }

    pub fn for_tenant(self, tenant_id: uuid::Uuid) -> Self {
        self.state(move |group, _| group.tenant_id(tenant_id))
    }

    pub fn named(self, name: &'static str) -> Self {
        self.state(move |group, _| group.name(name))
    }
}
