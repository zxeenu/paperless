use laravel::config::Section;

#[derive(Clone, Section)]
pub struct Domains {
    #[env("PLATFORM_DOMAIN", required)]
    pub platform: String,
}
