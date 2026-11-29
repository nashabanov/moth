pub mod catalog;
pub mod share_link;

pub mod vless {
    pub use crate::share_link::parse;
}
