use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use super::{MemberOption, member_options};
use crate::models::{Group, GroupMember, GroupPolicy, GroupShareGrant, User};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct GroupsPageProps {
    pub title: String,
    pub groups: Vec<GroupListItem>,
    /// The organization's members, to put in groups and let share with them.
    pub members: Vec<MemberOption>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct GroupListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub description: Option<String>,
    pub members: Vec<MemberOption>,
    /// Who may share folders with the group, besides those who manage groups.
    pub sharers: Vec<MemberOption>,
}

/// The organization's groups, alphabetically, with their members and who may share with them.
#[get(path = "/groups", group = Web, props = GroupsPageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(GroupPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    let groups = Group::scoped(tenant_id)
        .filter(Group::active_in(tenant_id))
        .order_by(Group::name.asc())
        .get()
        .await?;
    let group_ids: Vec<uuid::Uuid> = groups.iter().map(|group| group.id).collect();

    let memberships = GroupMember::scoped(tenant_id)
        .filter(GroupMember::group_id.is_in(&group_ids))
        .get()
        .await?;
    let grants = GroupShareGrant::scoped(tenant_id)
        .filter(GroupShareGrant::group_id.is_in(&group_ids))
        .get()
        .await?;
    let members = member_options(tenant_id).await?;

    let people = |user_ids: Vec<uuid::Uuid>| -> Vec<MemberOption> {
        members
            .iter()
            .filter(|member| user_ids.contains(&member.id))
            .cloned()
            .collect()
    };

    let groups = groups
        .into_iter()
        .map(|group| GroupListItem {
            id: group.id,
            members: people(
                memberships
                    .iter()
                    .filter(|membership| membership.group_id == group.id)
                    .map(|membership| membership.user_id)
                    .collect(),
            ),
            sharers: people(
                grants
                    .iter()
                    .filter(|grant| grant.group_id == group.id)
                    .map(|grant| grant.user_id)
                    .collect(),
            ),
            name: group.name,
            description: group.description,
        })
        .collect();

    Ok(inertia::render(
        "Groups/Index",
        GroupsPageProps {
            title: "Groups".to_string(),
            groups,
            members,
        },
    ))
}
