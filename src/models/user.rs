use laravel::Enum;
use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::sqlx::types::uuid;
use laravel::hash::PasswordHash;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{
    Document, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowParticipant, DocumentWorkflowRecall,
    TenantUser, UserSignatureDocument,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    Customer,
    PlatformAdmin,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[default]
    pub role: UserRole,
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
        self.role == UserRole::PlatformAdmin
    }

    pub fn is_customer(&self) -> bool {
        self.role == UserRole::Customer
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            role: UserRole::Customer,
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.role(UserRole::PlatformAdmin))
    }
}
