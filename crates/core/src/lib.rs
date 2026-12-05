pub mod config;
pub mod debounce;
pub mod ignore;
pub mod merge;
mod restore;
pub mod writer;
pub mod store;

pub type Result<T> = anyhow::Result<T>;
