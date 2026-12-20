//! Checking the password of an account somewhere other than sign-in, with sign-in's limit on
//! tries, so no page is a way around it.

use laravel::hash::{self, Password};
use laravel::rate_limit::{self, Limit};
use laravel::validation::InvalidInput;

use crate::models::User;

/// What tries at an account's password are counted under, wherever they come from.
pub fn account_key(email: &str) -> String {
    format!("login-account:{email}")
}

pub fn account_limit() -> Limit {
    Limit::per_hour(20)
}

/// Refuses (`422` on `current_password`) unless `password` is `user`'s, and (`429`) after too many
/// tries. Counted before the password is checked, so requests sent at once don't all get in under
/// the limit.
pub async fn ensure_current_password(user: &User, password: &Password) -> laravel::Result<()> {
    let key = account_key(&user.email);
    rate_limit::attempt(&key, account_limit()).await??;

    if !hash::check(password, &user.password).await {
        let mut errors = InvalidInput::new();
        errors.add("current_password", crate::tr!("users.thatPasswordIsntRight"));
        return Err(errors.into());
    }

    rate_limit::clear(&key).await
}
