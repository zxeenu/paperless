//! The outbox for email and Telegram. [`super::notify`] writes each delivery as `pending` in the
//! same transaction as the change it's about, so a rollback leaves neither. The scheduler runs
//! [`relay`] every few seconds: it claims due deliveries and queues a
//! [`SendNotification`](crate::jobs::SendNotification) for each, which sends it and marks it
//! sent, or records the error and when to try again, or `failed` once retries run out.
//!
//! Delivery is at least once, not exactly once: if a worker stops after the provider accepted a
//! message but before it's marked sent, the claim runs out and the message is sent again.

use laravel::db::sqlx::types::uuid;
use laravel::prelude::*;

use crate::jobs::SendNotification;
use crate::models::{DeliveryStatus, NotificationDelivery, SkipReason};

/// Attempts before a delivery is marked `failed`.
pub const MAX_ATTEMPTS: i32 = 6;

/// How long a queued job has to send a delivery before the relay queues it again.
pub const CLAIM_MINUTES: i64 = 10;

/// The most deliveries queued by one run of the relay.
const BATCH: u64 = 100;

/// The wait before the next attempt, after `attempts` have failed.
pub fn retry_delay(attempts: i32) -> laravel::time::Span {
    match attempts {
        ..=1 => 1.minutes(),
        2 => 5.minutes(),
        3 => 15.minutes(),
        4 => 1.hours(),
        _ => 3.hours(),
    }
}

/// Queues every pending delivery that's due and not claimed by a job still within its time,
/// claiming each so it's queued once. Run by the scheduler every few seconds.
pub async fn relay() -> laravel::Result<()> {
    let now = laravel::now();
    // Relays due deliveries for every organization.
    let due = NotificationDelivery::unscoped()
        .filter(due_at(now.timestamp()))
        .order_by(NotificationDelivery::next_attempt_at.asc())
        .limit(BATCH)
        .get()
        .await?;

    for delivery in due {
        let claim_id = laravel::str::uuid();
        let claimed = NotificationDelivery::scoped(delivery.tenant_id)
            .filter(NotificationDelivery::id.eq(delivery.id) & due_at(now.timestamp()))
            .update()
            .claim_id(Some(claim_id))
            .claimed_until(Some(now.plus(CLAIM_MINUTES.minutes())))
            .await?;
        if claimed == 1 {
            SendNotification {
                delivery_id: delivery.id,
                claim_id,
            }
            .dispatch()
            .await?;
        }
    }

    Ok(())
}

fn due_at(now: laravel::time::Timestamp) -> laravel::db::Condition {
    NotificationDelivery::status.eq(DeliveryStatus::Pending)
        & NotificationDelivery::next_attempt_at.le(now)
        & (NotificationDelivery::claimed_until.is_null() | NotificationDelivery::claimed_until.lt(now))
}

/// The delivery, if `claim_id` still holds it and it's still to be sent, with the claim renewed
/// for the send. `None` when it was sent already or the relay queued it again since.
pub async fn take(delivery_id: uuid::Uuid, claim_id: uuid::Uuid) -> laravel::Result<Option<NotificationDelivery>> {
    // The job carries only the delivery's id.
    let renewed = NotificationDelivery::unscoped()
        .filter(held(delivery_id, claim_id))
        .update()
        .claimed_until(Some(laravel::now().plus(CLAIM_MINUTES.minutes())))
        .await?;
    if renewed == 0 {
        return Ok(None);
    }

    NotificationDelivery::unscoped()
        .filter(NotificationDelivery::id.eq(delivery_id))
        .with((NotificationDelivery::tenant, NotificationDelivery::user))
        .first()
        .await
}

fn held(delivery_id: uuid::Uuid, claim_id: uuid::Uuid) -> laravel::db::Condition {
    NotificationDelivery::id.eq(delivery_id)
        & NotificationDelivery::status.eq(DeliveryStatus::Pending)
        & NotificationDelivery::claim_id.eq(Some(claim_id))
}

/// Why a send didn't go through.
pub enum Failure {
    /// Worth trying again, such as a provider that didn't answer.
    Retry(String),
    /// The channel can't reach them any more, such as Telegram being disconnected since.
    Skipped(SkipReason),
}

/// Records how the attempt went: sent, to be tried again after [`retry_delay`], skipped, or
/// `failed`.
pub async fn settle(delivery: &NotificationDelivery, outcome: Result<(), Failure>) -> laravel::Result<()> {
    let now = laravel::now();
    let attempts = delivery.attempts + 1;
    let update = NotificationDelivery::scoped(delivery.tenant_id)
        .filter(held(delivery.id, delivery.claim_id.unwrap_or_default()))
        .update()
        .attempts(attempts)
        .claim_id(None::<uuid::Uuid>)
        .claimed_until(None::<laravel::time::Timestamp>)
        .updated_at(now.clone());

    match outcome {
        Ok(()) => {
            update
                .status(DeliveryStatus::Sent)
                .sent_at(Some(now))
                .last_error(None::<String>)
                .await?;
        }
        Err(Failure::Skipped(reason)) => {
            update
                .status(DeliveryStatus::Skipped)
                .skip_reason(Some(reason))
                .next_attempt_at(None::<laravel::time::Timestamp>)
                .await?;
        }
        Err(Failure::Retry(error)) if attempts < MAX_ATTEMPTS => {
            update
                .last_error(Some(error))
                .next_attempt_at(Some(now.plus(retry_delay(attempts))))
                .await?;
        }
        Err(Failure::Retry(error)) => {
            tracing::warn!(delivery_id = %delivery.id, %error, attempts, "Gave up on a notification");
            update
                .status(DeliveryStatus::Failed)
                .last_error(Some(error))
                .next_attempt_at(None::<laravel::time::Timestamp>)
                .await?;
        }
    }

    Ok(())
}
