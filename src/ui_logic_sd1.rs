//! The send and share logic every front end shares: LocalSend, Taildrop and the network share browser.
pub mod localsend;
pub mod providers;
pub mod send;
pub mod share;
pub mod taildrop;
pub mod wire;

pub use providers::{Provider, Role};
pub use send::{Phase, Send};
pub use share::ShareBrowser;
pub use wire::Event;
