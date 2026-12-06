use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{DocumentWorkflowParticipant, User};

/// Position and size are stored as fractions (0–1) of the page's width and height.
#[model]
pub struct DocumentWorkflowField {
    pub id: uuid::Uuid,
    pub document_workflow_participant_id: uuid::Uuid,

    pub r#type: String,

    pub page: i32,

    pub x: Decimal,
    pub y: Decimal,
    pub width: Decimal,
    pub height: Decimal,

    #[default]
    pub rotation: i16,
    #[default]
    pub scale: Decimal,
    #[default]
    pub required: bool,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub document_workflow_participant: BelongsTo<DocumentWorkflowParticipant>,
    #[belongs_to]
    pub deleted_by_user: BelongsTo<Option<User>>,
}

#[factory(DocumentWorkflowField)]
pub struct DocumentWorkflowFieldFactory;

impl DocumentWorkflowFieldFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowField> {
        create!(DocumentWorkflowField {
            document_workflow_participant: DocumentWorkflowParticipant::factory(),
            r#type: "signature",
            page: 1,
            x: (fake.decimal(0..1, 7) * fraction("0.7")).round(7),
            y: (fake.decimal(0..1, 7) * fraction("0.9")).round(7),
            width: fraction("0.25"),
            height: fraction("0.06"),
        })
    }

    pub fn on_page(self, page: i32) -> Self {
        self.state(move |field, _| field.page(page))
    }

    pub fn optional(self) -> Self {
        self.state(|field, _| field.required(false))
    }
}

fn fraction(text: &str) -> Decimal {
    text.parse().expect("factory fractions are valid decimals")
}
