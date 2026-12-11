use laravel::config::Section;

/// The Content-Security-Policy and the other security headers every page gets.
#[derive(Clone, Section)]
pub struct SecurityHeaders {
    /// `enforce` sends `Content-Security-Policy`, so browsers block anything outside it;
    /// `report` sends `Content-Security-Policy-Report-Only`, so they only report it (to
    /// `POST /api/csp-reports`, which logs it); `off` sends neither.
    #[env("CSP_MODE", default = "report")]
    pub csp_mode: String,
}
