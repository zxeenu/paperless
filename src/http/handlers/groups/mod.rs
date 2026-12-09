pub mod destroy_action;
pub mod groups_page;
pub mod store_action;
pub mod update_action;

use laravel::db::sqlx::types::uuid;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{Group, TenantUser, User};

/// A group's name, its members, and who may share with it, as the group form sends them.
#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct SaveGroupRequest {
    #[validate(required, max_length(100))]
    pub name: String,
    #[validate(max_length(255))]
    pub description: Option<String>,
    #[serde(default)]
    #[validate(distinct)]
    pub member_ids: Vec<uuid::Uuid>,
    /// Who may share folders with the group, provided they hold `folders.share_groups`.
    #[serde(default)]
    #[validate(distinct)]
    pub sharer_ids: Vec<uuid::Uuid>,
}

impl SaveGroupRequest {
    /// Refuses names other groups use, and people who aren't members of the organization.
    pub(crate) async fn ensure_valid(&self, tenant_id: uuid::Uuid, except: Option<uuid::Uuid>) -> laravel::Result<()> {
        let mut errors = InvalidInput::new();

        let taken = Group::query()
            .filter(Group::active_in(tenant_id) & Group::name.eq(self.name.trim()))
            .filter(except.map(|id| Group::id.ne(id)))
            .exists()
            .await?;
        if taken {
            errors.add("name", "Another group already has this name.");
        }

        let members = TenantUser::query()
            .filter(TenantUser::tenant_id.eq(tenant_id))
            .pluck(TenantUser::user_id)
            .await?;
        if self.member_ids.iter().any(|id| !members.contains(id)) {
            errors.add("member_ids", "Only members of the organization can be in a group.");
        }
        if self.sharer_ids.iter().any(|id| !members.contains(id)) {
            errors.add("sharer_ids", "Only members of the organization can share with a group.");
        }

        if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
    }

    pub(crate) fn description(&self) -> Option<String> {
        self.description
            .clone()
            .filter(|description| !description.trim().is_empty())
    }
}

/// A member as group and folder forms show and offer them.
#[derive(Clone, Serialize, schemars::JsonSchema)]
pub struct MemberOption {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

impl From<&User> for MemberOption {
    fn from(user: &User) -> Self {
        MemberOption {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
        }
    }
}

/// The organization's members, by name.
pub async fn member_options(tenant_id: uuid::Uuid) -> laravel::Result<Vec<MemberOption>> {
    let user_ids = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id))
        .pluck(TenantUser::user_id)
        .await?;

    Ok(User::query()
        .filter(User::id.is_in(&user_ids))
        .order_by(User::name.asc())
        .get()
        .await?
        .iter()
        .map(MemberOption::from)
        .collect())
}
