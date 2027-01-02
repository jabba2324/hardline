//! The rules of Hardline, without any drawing. The server runs a [`Match`];
//! clients get a [`view::View`] of it and send back [`proto::Command`]s.

pub mod economy;
pub mod faction;
pub mod ground;
pub mod hex;
pub mod houses;
pub mod landmark;
pub mod lobby;
pub mod map;
pub mod ore;
pub mod pathfind;
pub mod proto;
pub mod relay;
pub mod rules;
pub mod sites;
pub mod tech;
pub mod texts;
pub mod units;
pub mod view;
pub mod weather;

pub use rules::Match;

/// Names a unit or building for as long as a match lasts.
pub type Id = u32;
