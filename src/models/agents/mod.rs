//! Models of the Agents API (public beta)
//!
//! Types the caller sends have a `new` constructor and `with_*` methods. Where
//! `null` has a meaning of its own, as in update requests, there is a `clear_*`
//! method that sends it, while a field that isn't set isn't sent. Unions end in an `Other` variant and structs
//! carry an `extra` map, so anything newer than this SDK is kept as JSON.

pub mod agent;
pub mod automations;
pub mod environments;
pub mod events;
pub mod input;
pub mod items;
pub mod managed_environments;
pub mod sessions;
pub mod settings;
pub mod stores;
pub mod tools;
pub mod turns;

pub use agent::*;
pub use automations::*;
pub use environments::*;
pub use events::*;
pub use input::*;
pub use items::*;
pub use managed_environments::*;
pub use sessions::*;
pub use settings::*;
pub use stores::*;
pub use tools::*;
pub use turns::*;
