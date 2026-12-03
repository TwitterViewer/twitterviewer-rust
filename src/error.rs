use std::fmt;

use reqwest::StatusCode;
use serde_json::{Map, Value};

/// Shorthand for results returned by this crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Anything that can go wrong in a call.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The API answered with a non-2xx status.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// No complete response was received: DNS, connection, TLS or timeout failure.
    #[error("could not reach the API")]
    Transport(#[from] reqwest::Error),
    /// A successful status came with a body this crate cannot read, which usually means the base URL is wrong.
    #[error("unexpected response from the API: {0}")]
    UnexpectedResponse(String),
    /// The client was configured or called with a value that can never work. Nothing was sent.
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
}

impl Error {
    /// The API error, when the server answered with one.
    pub fn as_api(&self) -> Option<&ApiError> {
        match self {
            Error::Api(error) => Some(error),
            _ => None,
        }
    }

    /// HTTP status of an API error.
    pub fn status(&self) -> Option<StatusCode> {
        self.as_api().map(|error| error.status)
    }

    /// Error code of an API error.
    pub fn code(&self) -> Option<&ErrorCode> {
        self.as_api().and_then(|error| error.code.as_ref())
    }

    /// Seconds to wait before trying again, when the server says so.
    pub fn retry_after_sec(&self) -> Option<u64> {
        self.as_api().and_then(|error| error.retry_after_sec)
    }
}

/// A non-2xx answer of the API.
#[derive(Debug, Clone, thiserror::Error)]
#[error("API error {status}: {message}")]
#[non_exhaustive]
pub struct ApiError {
    /// HTTP status.
    pub status: StatusCode,
    /// `None` when the body is not an API error, for example a gateway error page.
    pub code: Option<ErrorCode>,
    /// Human readable description. Branch on `code` and `details`, not on this.
    pub message: String,
    /// Seconds to wait before trying again, when the server says so.
    pub retry_after_sec: Option<u64>,
    /// Extra data, such as `reason`, `required` and `balance` on a 402.
    pub details: Map<String, Value>,
}

macro_rules! error_codes {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        /// Error codes the service defines.
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum ErrorCode {
            $(
                #[doc = concat!("`", $name, "`")]
                $variant,
            )+
            /// A code added to the API after this version of the crate.
            Other(String),
        }

        impl ErrorCode {
            /// Every code this version knows.
            pub const KNOWN: &'static [ErrorCode] = &[$(ErrorCode::$variant),+];

            /// The code as it appears on the wire.
            pub fn as_str(&self) -> &str {
                match self {
                    $(ErrorCode::$variant => $name,)+
                    ErrorCode::Other(name) => name,
                }
            }
        }

        impl From<&str> for ErrorCode {
            fn from(name: &str) -> Self {
                match name {
                    $($name => ErrorCode::$variant,)+
                    other => ErrorCode::Other(other.to_owned()),
                }
            }
        }
    };
}

error_codes! {
    InvalidInput => "INVALID_INPUT",
    Unauthorized => "UNAUTHORIZED",
    Forbidden => "FORBIDDEN",
    NotFound => "NOT_FOUND",
    Protected => "PROTECTED",
    Suspended => "SUSPENDED",
    Conflict => "CONFLICT",
    LimitReached => "LIMIT_REACHED",
    RateLimited => "RATE_LIMITED",
    Upstream => "UPSTREAM",
    Unsupported => "UNSUPPORTED",
    Internal => "INTERNAL",
    TurnstileFailed => "TURNSTILE_FAILED",
    HumanCheckRequired => "HUMAN_CHECK_REQUIRED",
    InvalidOrExpiredToken => "INVALID_OR_EXPIRED_TOKEN",
    EmailSendFailed => "EMAIL_SEND_FAILED",
    EmailNotConfigured => "EMAIL_NOT_CONFIGURED",
    EmailBlocked => "EMAIL_BLOCKED",
    ServiceUnavailable => "SERVICE_UNAVAILABLE",
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
