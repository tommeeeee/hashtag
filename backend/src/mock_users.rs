//! In-memory catalog of canonical mock users (200 seeded profiles) for seamless dev/staging identity resolution.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockUserCatalogItem {
    pub id: String,
    pub phone: String,
    pub display_name: String,
    pub email: String,
    pub birth_date: String,
    pub age: u32,
    pub gender: String,
    pub occupation: String,
    pub education: String,
    pub country: String,
    pub status: String,
    pub hobbies: Vec<String>,
    pub avatar_url: String,
    pub photos: Vec<MockUserPhoto>,
    #[serde(default)]
    pub visual_archetypes: Vec<String>,
    #[serde(default)]
    pub visual_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MockUserPhoto {
    pub id: String,
    pub url: String,
    pub is_primary: bool,
}

static CATALOG: LazyLock<Vec<MockUserCatalogItem>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("mock_users_catalog.json")).unwrap_or_default()
});

/// Retrieve a mock user by normalized E.164 phone number.
pub fn find_mock_user_by_phone(phone: &str) -> Option<MockUserCatalogItem> {
    CATALOG.iter().find(|u| u.phone == phone).cloned()
}

/// Retrieve a mock user by canonical UUID.
pub fn find_mock_user_by_id(id: &Uuid) -> Option<MockUserCatalogItem> {
    let id_str = id.to_string();
    CATALOG.iter().find(|u| u.id == id_str).cloned()
}

/// Retrieve all 200 mock user catalog items.
pub fn all_mock_users() -> &'static [MockUserCatalogItem] {
    &CATALOG
}
