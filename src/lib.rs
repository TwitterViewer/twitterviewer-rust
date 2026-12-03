//! Async client for the [TwitterViewer API](https://twitterviewer.ai/docs/api): read public X (Twitter) posts,
//! threads, profiles and replies as JSON, Markdown, text or PDF.
//!
//! ```no_run
//! use twitterviewer::{Client, ConvertOptions};
//!
//! # async fn run() -> twitterviewer::Result<()> {
//! let client = Client::from_env()?; // TWITTERVIEWER_API_KEY
//! let thread = client
//!     .convert("https://x.com/jack/status/20", &ConvertOptions::new())
//!     .await?;
//! println!("{} ({} credits)", thread.markdown, thread.credits.charged);
//! # Ok(())
//! # }
//! ```
//!
//! 1 credit = 1 post returned. Requests that fail are not charged.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod client;
mod error;
pub mod models;
mod options;

pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL};
pub use error::{ApiError, Error, ErrorCode, Result};
pub use models::{ConvertResult, CreditBalance, Document, RepliesResult};
pub use options::{ConvertOptions, Format, Paper, Scope, Stats};
pub use reqwest::StatusCode;

/// Compiles the examples in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
