//! What every client has in common, whatever its interface. A [`Session`] is a
//! seat in a match, online or practising alone. An interface shows what is in
//! it, and turns clicks, keys or words into [`Action`]s, the only way to do
//! anything:
//!
//! ```text
//! mouse, keys, buttons (graphical) --+
//! words on a command line -----------+--> Action --> Session --> server, or a match of its own
//! tool calls from a program ---------+
//! ```

mod action;
mod offer;
mod session;
mod show;

pub use action::{Action, WORDS, parse_hex};
pub use hardline_net::{Form, index, lan};
pub use offer::{Item, Offer};
pub use session::{Answer, Seat, Session, State, browse, find_match, look_up, nearby, open_in_background};
