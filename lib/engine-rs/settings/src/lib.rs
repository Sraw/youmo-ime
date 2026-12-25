//! The settings every platform shares (xplat X2): what each is, its default and range, and when its row is enabled
//! or shown ([schema]); the storage stays each platform's own. Also settings search ([search]) the device's
//! performance level ([device]), the data's age ([data_age]) and what opening the app shows ([guide]), ported from ime-core.

pub mod data_age;
pub mod device;
mod engine;
pub mod guide;
mod plain;
pub mod schema;
pub mod search;
mod table;

pub use schema::{schema, schema_json};
