//! For people who don't know where to sign in: the platform emails them a link to the sign-in page
//! of each organization they belong to. It signs nobody in; they sign in there as usual.

pub mod create_page;
pub mod store_action;

use laravel::mail::Mailable;
use serde::Serialize;

/// An organization's name and where its members sign in.
#[derive(Serialize)]
pub struct SignInPage {
    pub name: String,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "Where to sign in to Paperless")]
pub struct SignInPagesEmail {
    pub name: String,
    pub pages: Vec<SignInPage>,
}
