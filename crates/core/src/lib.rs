pub mod ipc;
pub mod profiles;
pub mod config;
pub mod debounce;
pub mod engine;
pub mod ignore;
pub mod merge;
pub mod net;
pub mod protocol;
pub mod screen;
pub mod session;
mod restore;
pub mod watcher;
pub mod writer;
pub mod store;
pub mod team;

pub type Result<T> = anyhow::Result<T>;
