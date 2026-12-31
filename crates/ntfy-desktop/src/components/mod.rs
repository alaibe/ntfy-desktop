//! The pieces the pages in `views` are built from. They change nothing themselves: a press sends a `Command`.

mod buttons;
mod composer;
mod empty;
mod form;
mod layout;
mod marks;
mod message;
mod topic_chips;

pub use buttons::{button, icon_button, icon_toggle};
pub use composer::composer;
pub use empty::empty;
pub use form::{input, outcome};
pub use layout::{header, page, scroller, section, setting};
pub use marks::{dot, label, lit, note, rule, status_tag, tag};
pub use message::{age, message};
pub use topic_chips::topic_chips;
