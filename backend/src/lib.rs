pub mod application;
pub mod composition;
pub mod domain;
pub mod infrastructure;
pub mod mock_users;
pub mod presentation;
pub mod telemetry;
// Stable compatibility exports; implementation dependencies point inward.
pub use composition::app;
pub use domain::entities as models;
pub use infrastructure::{matching, store};
pub mod api {
    pub use crate::composition::app;
}
