//! Durable TasselBot runtime foundation.

pub mod client;
pub mod domain;
pub mod error;
pub mod ipc;
pub mod model_framework;
pub mod model_provider;
pub mod paths;
pub mod policy;
pub mod provider;
pub mod runtime;
pub mod store;

pub use error::{Result, RuntimeError};
pub use paths::RuntimePaths;
pub use runtime::Runtime;
