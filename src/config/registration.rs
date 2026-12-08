use laravel::config::Section;

#[derive(Clone, Section)]
pub struct Registration {
    /// Lets anyone create an account and an organization from the landing page.
    #[env("REGISTRATION_ENABLED", default = false)]
    pub enabled: bool,
}
