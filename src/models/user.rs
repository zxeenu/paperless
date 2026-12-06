use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::sqlx::types::uuid;
use laravel::hash::PasswordHash;
use laravel::model::{Changes, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use std::str::FromStr;

use crate::models::user_role::UserRole;
use crate::models::{
    Document, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowParticipant, DocumentWorkflowRecall,
    TenantUser, UserSignatureDocument,
};

#[model(hooks)]
#[derive(Authenticatable)]
pub struct User {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    pub role: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<TenantUser>,
    #[has_many(foreign_key = "created_by_user_id")]
    pub uploaded_documents: HasMany<Document>,
    #[has_many]
    pub signature_documents: HasMany<UserSignatureDocument>,
    #[has_many(foreign_key = "created_by_user_id")]
    pub created_workflows: HasMany<DocumentWorkflow>,
    #[has_many]
    pub workflow_participations: HasMany<DocumentWorkflowParticipant>,
    #[has_many]
    pub workflow_comments: HasMany<DocumentWorkflowComment>,
    #[has_many(foreign_key = "requested_by_user_id")]
    pub requested_recalls: HasMany<DocumentWorkflowRecall>,
}

impl User {
    pub fn is_platform_admin(&self) -> bool {
        self.parsed_role() == Some(UserRole::PlatformAdmin)
    }

    pub fn is_customer(&self) -> bool {
        self.parsed_role() == Some(UserRole::Customer)
    }

    pub fn parsed_role(&self) -> Option<UserRole> {
        UserRole::from_str(&self.role).ok()
    }
}

impl Hooks for User {
    async fn creating(user: &mut Draft<Self>) -> laravel::Result<()> {
        let valid_role = user
            .get(User::role)
            .is_some_and(|role| UserRole::from_str(role).is_ok());

        laravel::abort_if(!valid_role, 422)?;

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(User::role) {
            let valid_role = UserRole::from_str(&self.role).is_ok();

            laravel::abort_if(!valid_role, 422)?;
        }

        Ok(())
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            role: UserRole::Customer.as_str().to_string(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::PlatformAdmin.as_str().to_string()))
    }
}
