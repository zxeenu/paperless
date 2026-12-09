use laravel::queue::{Queueable, job};

use crate::ops;
use crate::telegram::{self, OpsTopic};

/// Tells the ops group the platform is alive. Sent through the queue, so its arrival also shows
/// the scheduler, the queue worker and the database are all working.
#[derive(Queueable)]
pub struct SendHeartbeat;

#[job]
impl SendHeartbeat {
    pub async fn handle(self) -> laravel::Result<()> {
        telegram::post_to_ops(OpsTopic::Heartbeat, &ops::heartbeat().await?).await
    }
}
