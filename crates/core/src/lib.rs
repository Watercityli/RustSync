pub mod config;
pub mod debounce;
pub mod ignore;
pub mod merge;
pub mod net;
pub mod protocol;
pub mod session;
mod restore;
pub mod writer;
pub mod store;

pub type Result<T> = anyhow::Result<T>;
