use laravel::Enum;
use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Json;
use laravel::http::{Request, StatusCode};
use laravel::rate_limit::{self, Limit};
use laravel::routing::Bound;
use laravel::session::Session;
use laravel::validation::{Rule, Rules, Valid, ValidatesRequest};
use route_macros::post;
use serde::{Deserialize, Serialize};

use crate::http::handlers::workflows::approval::{self, Decided, Decision};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::messages::Message;
use crate::models::{
    ConfigKey, DocumentWorkflow, DynamicTenantConfig, IdentityConfirmation, User, UserAlias, WorkflowAction,
    WorkflowStatus,
};
use crate::two_factor;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    Approve,
    Reject,
}

#[laravel::input]
#[derive(schemars::JsonSchema)]
pub struct DecisionRequest {
    #[validate(required)]
    pub decision: DecisionKind,
    /// Why the document is rejected; required to reject.
    #[validate(max_length(1000))]
    pub reason: Option<String>,
    /// A code from their authenticator app, or their password if they don't use one, when the
    /// organization asks signatories to confirm it's them.
    #[validate(max_length(1000))]
    pub confirmation: Option<String>,
    /// What the signatory typed into each of their text boxes, to approve.
    #[serde(default)]
    #[validate(max_items(200))]
    pub texts: Vec<TypedText>,
}

impl ValidatesRequest for DecisionRequest {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(match self.decision {
            DecisionKind::Approve => rules,
            DecisionKind::Reject => rules.field(
                "reason",
                [Rule::required().message(crate::tr!("workflows.giveAReasonForRejecting"))],
            ),
        })
    }
}

#[laravel::input]
#[derive(schemars::JsonSchema)]
pub struct TypedText {
    pub field_id: uuid::Uuid,
    /// Kept to one line; see `MAX_TEXT_CHARS` for the most a box takes. Blank leaves it empty.
    #[validate(max_length(1000))]
    pub value: Option<String>,
}

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct DecisionResponse {
    pub id: uuid::Uuid,
    pub status: WorkflowStatus,
    pub message: Message,
}

/// Approves or rejects the workflow as a signatory in its active level. What approving involves,
/// such as signing, depends on the workflow's type.
#[post(
    path = "/workflows/{document_workflow}/decision",
    group = Web,
    body = DecisionRequest,
    responses(
        StatusCode::OK,
        StatusCode::FORBIDDEN,
        StatusCode::CONFLICT,
        StatusCode::PRECONDITION_REQUIRED,
        StatusCode::UNPROCESSABLE_ENTITY,
        StatusCode::TOO_MANY_REQUESTS
    ),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<DocumentWorkflow>::new()),
    middleware(LockModel::<DocumentWorkflow>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    session: Session,
    Bound(workflow): Bound<DocumentWorkflow>,
    Valid(request): Valid<DecisionRequest>,
) -> laravel::Result<Json<DecisionResponse>> {
    let decision = match request.decision {
        DecisionKind::Approve => Decision::Approve,
        // `rules` requires a reason to reject.
        DecisionKind::Reject => Decision::Reject {
            reason: request.reason.unwrap_or_default(),
        },
    };

    // Before asking who they are: no code is worth typing for a workflow that's finished.
    workflow.ensure_allows(WorkflowAction::Decide)?;
    UserAlias::ensure_named_for_audit_trail(user.id, &workflow.audit_trail_languages).await?;

    let confirmed_with = if DynamicTenantConfig::flag(workflow.tenant_id, ConfigKey::ConfirmIdentityWhenSigning).await?
    {
        Some(confirm_identity(&session, &user, request.confirmation.as_deref()).await?)
    } else {
        None
    };

    let approving = matches!(decision, Decision::Approve);
    let workflow = approval::decide(
        workflow.id,
        &user,
        Decided {
            decision,
            confirmed_with,
            texts: request
                .texts
                .into_iter()
                .map(|typed| (typed.field_id, typed.value.unwrap_or_default()))
                .collect(),
        },
    )
    .await?;

    let message = match (approving, workflow.status) {
        (true, WorkflowStatus::Approved) => Message::info(crate::tr!("workflows.youSignedTheLast")),
        (true, _) => Message::info(crate::tr!("workflows.yourApprovalIsRecorded")),
        (false, _) => Message::info(crate::tr!("workflows.youRejectedTheWorkflow")),
    };

    Ok(Json(DecisionResponse {
        id: workflow.id,
        status: workflow.status,
        message,
    }))
}

/// How the signatory confirmed it's them: recently in this session, or with the code or password
/// they sent now. Without either, 428 asks for one; a wrong one is 422.
async fn confirm_identity(
    session: &Session,
    user: &User,
    answer: Option<&str>,
) -> laravel::Result<IdentityConfirmation> {
    if let Some(with) = two_factor::recently_confirmed(session, user) {
        return Ok(with);
    }

    let with = two_factor::confirms_with(user);
    let Some(answer) = answer.map(str::trim).filter(|answer| !answer.is_empty()) else {
        laravel::abort!(
            StatusCode::PRECONDITION_REQUIRED,
            match with {
                IdentityConfirmation::TwoFactor => crate::tr!("workflows.enterTheCodeToConfirm"),
                IdentityConfirmation::Password => crate::tr!("workflows.enterYourPasswordToConfirm"),
            }
        );
    };

    // Per person, the same allowance as the sign-in code, so a password can't be guessed here.
    // Counted before the answer is checked, so requests sent at once don't all get in under it.
    let minute_key = format!("confirm-identity:{}", user.id);
    let hour_key = format!("confirm-identity-hour:{}", user.id);
    rate_limit::attempt(&minute_key, Limit::per_minute(5)).await??;
    rate_limit::attempt(&hour_key, Limit::per_hour(10)).await??;

    // Reloaded: a code used since the session started must not count again.
    let mut user = User::find_or_fail(user.id).await?;
    let Some(with) = two_factor::confirm_identity(session, &mut user, answer).await? else {
        laravel::abort!(
            StatusCode::UNPROCESSABLE_ENTITY,
            match with {
                IdentityConfirmation::TwoFactor => crate::tr!("workflows.thatCodeIsntRight"),
                IdentityConfirmation::Password => crate::tr!("workflows.thatPasswordIsntRight"),
            }
        );
    };

    rate_limit::clear(&minute_key).await?;
    rate_limit::clear(&hour_key).await?;
    Ok(with)
}
