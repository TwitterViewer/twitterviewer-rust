use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_DISPOSITION, CONTENT_TYPE,
};
use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::error::{ApiError, Error, ErrorCode, Result};
use crate::models::{ConvertResult, CreditBalance, Document, RepliesResult};
use crate::options::{ConvertOptions, Format};

/// Where requests go unless configured otherwise.
pub const DEFAULT_BASE_URL: &str = "https://twitterviewer.ai";

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(90);
const DEFAULT_MAX_RETRIES: u32 = 2;
const DEFAULT_RETRY_BASE_DELAY: Duration = Duration::from_millis(500);
const MAX_BACKOFF: Duration = Duration::from_secs(8);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// A 429 or 5xx asking to wait longer than this is returned instead of retried.
const MAX_RETRY_AFTER_SEC: u64 = 120;
const USER_AGENT: &str = concat!("twitterviewer-rust/", env!("CARGO_PKG_VERSION"));

/// Client of the TwitterViewer API. Cloning is cheap and clones share the connection pool.
#[derive(Clone)]
pub struct Client {
    http: reqwest::Client,
    authorization: HeaderValue,
    base_url: String,
    timeout: Duration,
    max_retries: u32,
    retry_base_delay: Duration,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

/// Configures a [`Client`].
///
/// The API needs a Plus plan: without it every call returns an API error with status 402, code `LIMIT_REACHED` and
/// `details["reason"]` set to `PLUS_REQUIRED`.
///
/// ```
/// use std::time::Duration;
/// use twitterviewer::Client;
///
/// # fn run() -> twitterviewer::Result<()> {
/// let client = Client::builder()
///     .api_key("tv_live_...")
///     .timeout(Duration::from_secs(30))
///     .max_retries(4)
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Default)]
#[must_use]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    retry_base_delay: Option<Duration>,
    http: Option<reqwest::Client>,
}

impl ClientBuilder {
    /// The API key. Defaults to the `TWITTERVIEWER_API_KEY` environment variable.
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Defaults to `TWITTERVIEWER_BASE_URL`, then [`DEFAULT_BASE_URL`].
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Time allowed for one attempt, from connecting to the last byte. Default: 90 seconds. Connecting is
    /// further limited to 10 seconds unless you supply your own HTTP client.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Retries after a 429, 5xx (except 501) or network error. Default: 2. Zero disables them.
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// First backoff delay; it doubles on every retry, up to 8 seconds. Default: 500 ms. A `retryAfterSec`
    /// sent by the server takes precedence.
    pub fn retry_base_delay(mut self, delay: Duration) -> Self {
        self.retry_base_delay = Some(delay);
        self
    }

    /// Use your own [`reqwest::Client`], for example to set a proxy.
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// Builds the client.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidArgument`] when there is no API key or the key, base URL or timeout cannot be used.
    pub fn build(self) -> Result<Client> {
        let api_key = self
            .api_key
            .or_else(|| std::env::var("TWITTERVIEWER_API_KEY").ok())
            .map(|key| key.trim().to_owned())
            .filter(|key| !key.is_empty())
            .ok_or_else(|| {
                invalid("an API key is required: call api_key() or set TWITTERVIEWER_API_KEY")
            })?;
        let mut authorization = HeaderValue::from_str(&format!("Bearer {api_key}"))
            .map_err(|_| invalid("the API key contains characters that cannot be sent"))?;
        authorization.set_sensitive(true);

        let base_url = self
            .base_url
            .or_else(|| std::env::var("TWITTERVIEWER_BASE_URL").ok())
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned());
        let base_url = base_url.trim_end_matches('/').to_owned();
        if !Url::parse(&base_url).is_ok_and(|url| matches!(url.scheme(), "http" | "https")) {
            return Err(invalid("the base URL must be an http or https address"));
        }

        let timeout = self.timeout.unwrap_or(DEFAULT_TIMEOUT);
        if timeout.is_zero() {
            return Err(invalid("the timeout must be greater than zero"));
        }

        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT.min(timeout))
                .build()?,
        };

        Ok(Client {
            http,
            authorization,
            base_url,
            timeout,
            max_retries: self.max_retries.unwrap_or(DEFAULT_MAX_RETRIES),
            retry_base_delay: self.retry_base_delay.unwrap_or(DEFAULT_RETRY_BASE_DELAY),
        })
    }
}

#[derive(Serialize)]
struct ConvertBody<'a> {
    url: &'a str,
    #[serde(flatten)]
    options: &'a ConvertOptions,
}

struct Reply {
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Client {
    /// A client with default settings.
    ///
    /// # Errors
    ///
    /// See [`ClientBuilder::build`].
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::builder().api_key(api_key).build()
    }

    /// A client configured by `TWITTERVIEWER_API_KEY` and, optionally, `TWITTERVIEWER_BASE_URL`.
    ///
    /// # Errors
    ///
    /// See [`ClientBuilder::build`].
    pub fn from_env() -> Result<Self> {
        Self::builder().build()
    }

    /// Starts configuring a client.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Converts a post, thread or profile (`POST /api/v1/convert`) and returns structured data.
    ///
    /// The format option only changes the `markdown` field ([`Format::Obsidian`]); use
    /// [`convert_to_pdf`](Self::convert_to_pdf) for PDF.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn convert(&self, url: &str, options: &ConvertOptions) -> Result<ConvertResult> {
        reject_pdf(options)?;
        let request = self
            .request(Method::POST, "/api/v1/convert", Format::Json)
            .json_body(&ConvertBody { url, options })?;
        self.json(request).await
    }

    /// The same conversion through `GET /api/v1/convert`.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn convert_by_query(
        &self,
        url: &str,
        options: &ConvertOptions,
    ) -> Result<ConvertResult> {
        reject_pdf(options)?;
        let request = self
            .request(Method::GET, "/api/v1/convert", Format::Json)
            .query(&[("url", url)])
            .query(options);
        self.json(request).await
    }

    /// Converts a link and returns only the document body: Markdown (default), Obsidian Markdown or plain text.
    ///
    /// # Errors
    ///
    /// Any [`Error`]; [`Error::InvalidArgument`] for [`Format::Json`] and [`Format::Pdf`].
    pub async fn convert_to_text(&self, url: &str, options: &ConvertOptions) -> Result<Document> {
        let format = options.format.unwrap_or(Format::Markdown);
        if matches!(format, Format::Json | Format::Pdf) {
            return Err(invalid(
                "convert_to_text accepts Markdown, Obsidian or Text; use convert or convert_to_pdf",
            ));
        }
        self.convert_document(url, options.clone().format(format), format)
            .await
    }

    /// Converts a link to a PDF rendered by the server.
    ///
    /// # Errors
    ///
    /// Any [`Error`]; [`Error::InvalidArgument`] when the options name another format.
    pub async fn convert_to_pdf(&self, url: &str, options: &ConvertOptions) -> Result<Document> {
        if options.format.is_some_and(|format| format != Format::Pdf) {
            return Err(invalid(
                "convert_to_pdf always returns a PDF; leave the format option empty",
            ));
        }
        self.convert_document(url, options.clone().format(Format::Pdf), Format::Pdf)
            .await
    }

    /// Reads the replies under a post. `max` is 1 to 100 (default 20).
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn replies(&self, url: &str, max: impl Into<Option<u32>>) -> Result<RepliesResult> {
        let request = self
            .request(Method::GET, "/api/v1/replies", Format::Json)
            .query(&[("url", url)])
            .max(max.into());
        self.json(request).await
    }

    /// The credit balance. Costs no credits.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn credits(&self) -> Result<CreditBalance> {
        let request = self.request(Method::GET, "/api/v1/credits", Format::Json);
        self.json(request).await
    }

    /// Recent posts of a profile, addressed like on x.com. Returns Markdown unless the options name another
    /// format.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn swap_profile(&self, handle: &str, options: &ConvertOptions) -> Result<Document> {
        let path = format!("/api/v1/swap/{}", path_handle(handle)?);
        self.swap(&path, options).await
    }

    /// A post or thread, addressed like on x.com. Returns Markdown unless the options name another format.
    ///
    /// # Errors
    ///
    /// Any [`Error`].
    pub async fn swap_post(
        &self,
        handle: &str,
        post_id: &str,
        options: &ConvertOptions,
    ) -> Result<Document> {
        if !(1..=25).contains(&post_id.len()) || !post_id.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid("post_id must be the numeric id of a post"));
        }
        let path = format!("/api/v1/swap/{}/status/{post_id}", path_handle(handle)?);
        self.swap(&path, options).await
    }

    async fn swap(&self, path: &str, options: &ConvertOptions) -> Result<Document> {
        let format = options.format.unwrap_or(Format::Markdown);
        let request = self.request(Method::GET, path, format).query(options);
        self.document(request, format).await
    }

    async fn convert_document(
        &self,
        url: &str,
        options: ConvertOptions,
        format: Format,
    ) -> Result<Document> {
        let request = self
            .request(Method::POST, "/api/v1/convert", format)
            .json_body(&ConvertBody {
                url,
                options: &options,
            })?;
        self.document(request, format).await
    }

    /// `format` decides the Accept header: the convert operation sends Markdown and text as a plain body only
    /// when Accept asks for it.
    fn request(&self, method: Method, path: &str, format: Format) -> RequestBuilder {
        self.http
            .request(method, format!("{}{path}", self.base_url))
            .header(AUTHORIZATION, self.authorization.clone())
            .header(ACCEPT, format.media_type())
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .timeout(self.timeout)
    }

    async fn json<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T> {
        let reply = self.send(request).await?;
        serde_json::from_slice(&reply.body)
            .map_err(|error| Error::UnexpectedResponse(error.to_string()))
    }

    async fn document(&self, request: RequestBuilder, format: Format) -> Result<Document> {
        let Reply { headers, body } = self.send(request).await?;
        let content_type = header(&headers, CONTENT_TYPE.as_str()).unwrap_or_default();
        let expected = format.media_type();
        if !content_type.to_ascii_lowercase().starts_with(expected) {
            return Err(Error::UnexpectedResponse(format!(
                "expected {expected}, got \"{content_type}\"; check the base URL"
            )));
        }
        let filename = header(&headers, CONTENT_DISPOSITION.as_str()).and_then(|v| filename(&v));
        let number = |name: &str| header(&headers, name).and_then(|value| value.parse().ok());
        Ok(Document {
            filename,
            credits_charged: number("x-credits-charged"),
            credits_remaining: number("x-credits-remaining"),
            rate_limit_remaining: number("x-ratelimit-remaining"),
            posts_returned: number("x-posts-returned"),
            content_type,
            body,
        })
    }

    /// Sends the request, retrying 429, 5xx (except 501) and network errors, and returns a 2xx reply.
    /// Repeating a request is safe: the API returns the first result again without charging it twice.
    async fn send(&self, request: RequestBuilder) -> Result<Reply> {
        let request = request.build()?;
        let mut attempt = 0;
        loop {
            // Bodies are in memory, so a request can always be cloned.
            let this_try = request
                .try_clone()
                .ok_or_else(|| invalid("the request cannot be repeated"))?;
            let can_retry = attempt < self.max_retries;
            let wait = match self.attempt(this_try).await {
                Ok((status, reply)) if status.is_success() => return Ok(reply),
                Ok((status, reply)) => {
                    let error = api_error(status, &reply);
                    // 501 means no data source can serve the request, so asking again does not help.
                    let retryable = status == StatusCode::TOO_MANY_REQUESTS
                        || (status.is_server_error() && status != StatusCode::NOT_IMPLEMENTED);
                    let too_long = error
                        .retry_after_sec
                        .is_some_and(|s| s > MAX_RETRY_AFTER_SEC);
                    if !can_retry || !retryable || too_long {
                        return Err(error.into());
                    }
                    error
                        .retry_after_sec
                        .map_or_else(|| self.backoff(attempt), Duration::from_secs)
                }
                Err(error) => {
                    if !can_retry || error.is_builder() || error.is_redirect() {
                        return Err(error.into());
                    }
                    self.backoff(attempt)
                }
            };
            tokio::time::sleep(wait).await;
            attempt += 1;
        }
    }

    async fn attempt(
        &self,
        request: reqwest::Request,
    ) -> std::result::Result<(StatusCode, Reply), reqwest::Error> {
        let response = self.http.execute(request).await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.bytes().await?.to_vec();
        Ok((status, Reply { headers, body }))
    }

    /// Exponential backoff with up to 25% jitter.
    fn backoff(&self, attempt: u32) -> Duration {
        let delay = self
            .retry_base_delay
            .saturating_mul(2_u32.saturating_pow(attempt))
            .min(MAX_BACKOFF);
        // The clock's sub-second part is random enough to spread retries without a dependency.
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        delay.mul_f64(1.0 - f64::from(nanos % 1000) / 4000.0)
    }
}

trait RequestBuilderExt: Sized {
    fn json_body<T: Serialize>(self, body: &T) -> Result<Self>;
    fn max(self, max: Option<u32>) -> Self;
}

impl RequestBuilderExt for RequestBuilder {
    fn json_body<T: Serialize>(self, body: &T) -> Result<Self> {
        let bytes = serde_json::to_vec(body).map_err(|error| invalid(&error.to_string()))?;
        Ok(self.header(CONTENT_TYPE, "application/json").body(bytes))
    }

    fn max(self, max: Option<u32>) -> Self {
        match max {
            Some(max) => self.query(&[("max", max)]),
            None => self,
        }
    }
}

fn api_error(status: StatusCode, reply: &Reply) -> ApiError {
    let body: Value = serde_json::from_slice(&reply.body).unwrap_or_default();
    let error = &body["error"];
    ApiError {
        status,
        code: error["code"].as_str().map(ErrorCode::from),
        message: error["message"].as_str().map_or_else(
            || format!("the API answered with HTTP {}", status.as_u16()),
            str::to_owned,
        ),
        retry_after_sec: error["retryAfterSec"]
            .as_u64()
            .or_else(|| header(&reply.headers, "retry-after").and_then(|value| value.parse().ok())),
        details: error["details"]
            .as_object()
            .cloned()
            .unwrap_or_else(Map::new),
    }
}

fn header(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
}

/// Prefers the UTF-8 name (RFC 5987 `filename*`) over the ASCII fallback. Never returns a path.
fn filename(disposition: &str) -> Option<String> {
    let parameter = |prefix: &str| {
        disposition.split(';').map(str::trim).find_map(|part| {
            let head = part.get(..prefix.len())?;
            head.eq_ignore_ascii_case(prefix)
                .then(|| &part[prefix.len()..])
        })
    };
    let name = parameter("filename*=UTF-8''")
        .and_then(percent_decode)
        .or_else(|| parameter("filename=").map(|value| value.trim_matches('"').to_owned()))?;
    Some(name.replace(['/', '\\', '\0'], "-"))
}

/// `None` when an escape is malformed or the result is not UTF-8.
fn percent_decode(value: &str) -> Option<String> {
    let mut parts = value.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        let hex = part
            .get(..2)
            .filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        bytes.push(u8::from_str_radix(hex, 16).ok()?);
        bytes.extend_from_slice(&part.as_bytes()[2..]);
    }
    String::from_utf8(bytes).ok()
}

fn invalid(message: &str) -> Error {
    Error::InvalidArgument(message.to_owned())
}

fn reject_pdf(options: &ConvertOptions) -> Result<()> {
    if options.format == Some(Format::Pdf) {
        return Err(invalid("use convert_to_pdf to get a PDF"));
    }
    Ok(())
}

fn path_handle(handle: &str) -> Result<&str> {
    let name = handle.strip_prefix('@').unwrap_or(handle);
    let valid = (1..=15).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if valid {
        Ok(name)
    } else {
        Err(invalid(
            "handle must be an X username: 1 to 15 letters, digits or underscores",
        ))
    }
}
