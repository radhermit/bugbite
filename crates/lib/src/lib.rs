pub mod args;
pub mod cache;
pub mod config;
pub mod error;
pub mod objects;
#[cfg(feature = "output")]
pub mod output;
pub mod query;
pub mod serde;
pub mod service;
pub mod template;
#[cfg(feature = "test")]
pub mod test;
pub mod time;
pub mod tls;
pub mod traits;
pub mod tty;
pub mod utils;
pub mod version;

pub use self::error::Error;

/// A `Result` alias where the `Err` case is `pkgcraft::Error`.
pub type Result<T> = std::result::Result<T, Error>;
