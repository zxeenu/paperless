use laravel::queue::{Queueable, job};

use crate::seal;

/// Tells the ops group when signed copies can't be sealed or the seal's certificate is about to
/// expire. Daily, and on the queue because the scheduler doesn't have the seal's key.
#[derive(Queueable)]
pub struct CheckSeal;

#[job]
impl CheckSeal {
    pub async fn handle(self) -> laravel::Result<()> {
        seal::alert_problems().await
    }
}
