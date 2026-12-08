pub mod destroy_action;
pub mod show_action;
pub mod store_action;

use laravel::http::UploadedFile;

/// A new logo. `image` checks the file's contents and refuses SVG, which can carry scripts.
#[laravel::input]
#[validate(authenticated)]
pub struct StoreLogoRequest {
    #[validate(required, image, max_kilobytes(1024))]
    pub logo: UploadedFile,
}
