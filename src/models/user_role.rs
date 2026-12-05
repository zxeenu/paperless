#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserRole {
    Customer,
    PlatformAdmin,
}

impl UserRole {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::PlatformAdmin => "platform_admin",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "customer" => Some(Self::Customer),
            "platform_admin" => Some(Self::PlatformAdmin),
            _ => None,
        }
    }
}
