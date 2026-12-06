# TwitterViewer for Rust

Official async Rust client for the [TwitterViewer API](https://twitterviewer.ai/docs/api): read public X (Twitter) posts, threads, profiles and replies as JSON, Markdown, text or PDF. All access is read-only. TwitterViewer is an independent service, not the official X API.

**Just want to read X in a browser?** [TwitterViewer.app](https://twitterviewer.app) is the TwitterViewer web app: paste a post link or @username to read public X posts, threads, replies and profiles, no X account needed. [twitterviewer.ai](https://twitterviewer.ai) is the developer API that this SDK calls.

Built on `reqwest` with rustls; runs on Tokio. Minimum Rust version: 1.85.

## Installation

```bash
cargo add twitterviewer
cargo add tokio --features macros,rt-multi-thread
```

## Quickstart

The API needs a Plus plan: every call from an account without it fails with `402 LIMIT_REACHED` and `details.reason` = `PLUS_REQUIRED` (API, MCP and CLI access are all part of Plus). Create an API key at <https://twitterviewer.ai/account/api> and export it as `TWITTERVIEWER_API_KEY`.

```rust,no_run
use twitterviewer::{Client, ConvertOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?; // or Client::new("tv_live_...")?

    let thread = client
        .convert("https://x.com/jack/status/20", &ConvertOptions::new())
        .await?;

    println!("{}", thread.markdown);
    println!("charged {}, {} left", thread.credits.charged, thread.credits.remaining);
    Ok(())
}
```

## Configuration

```rust,no_run
use std::time::Duration;
use twitterviewer::Client;

# fn main() -> twitterviewer::Result<()> {
let client = Client::builder()
    .api_key("tv_live_...")
    .base_url("https://twitterviewer.ai")
    .timeout(Duration::from_secs(30))
    .max_retries(4)
    .build()?;
# Ok(())
# }
```

| Builder method | Default | Meaning |
| --- | --- | --- |
| `api_key` | `TWITTERVIEWER_API_KEY` | Required. |
| `base_url` | `TWITTERVIEWER_BASE_URL`, then `https://twitterviewer.ai` | |
| `timeout` | 90 s | Per attempt. |
| `max_retries` | 2 | Retries after a transient failure; see [Errors and retries](#errors-and-retries). `0` disables them. |
| `retry_base_delay` | 500 ms | First backoff delay. |
| `http_client` | new `reqwest::Client` | Bring your own, for example with a proxy. |

`Client` is cheap to clone and safe to share between tasks.

## Methods

### Convert

`url` is a link to an X post or profile, or an `@handle`. Profile links return recent posts.

```rust,no_run
use twitterviewer::{Client, ConvertOptions, Format, Paper, Scope, Stats};

# async fn run(client: Client) -> Result<(), Box<dyn std::error::Error>> {
// Structured result (POST /api/v1/convert)
let options = ConvertOptions::new().scope(Scope::Conversation);
let result = client.convert("https://x.com/jack/status/20", &options).await?;
for post in &result.posts {
    println!("{}: {}", post.author.handle, post.text);
}

// The same through GET /api/v1/convert
let options = ConvertOptions::new().max(50).reposts(true);
let profile = client.convert_by_query("@NASA", &options).await?;

// Only the document body: Markdown (default), Obsidian Markdown or plain text
let options = ConvertOptions::new().format(Format::Obsidian).stats(Stats::Off);
let document = client.convert_to_text("@NASA", &options).await?;
std::fs::write("nasa.md", &document.body)?;

// PDF, rendered by the server
let options = ConvertOptions::new().paper(Paper::Letter);
let pdf = client.convert_to_pdf("https://x.com/jack/status/20", &options).await?;
std::fs::write(pdf.filename.as_deref().unwrap_or("thread.pdf"), &pdf.body)?;
# Ok(())
# }
```

| Option | Values | Server default |
| --- | --- | --- |
| `scope` | `Thread`, `Post`, `Conversation` (post links) | `Thread` |
| `format` | depends on the method | |
| `stats` | `All`, `Root`, `Off` | `All` |
| `max` | 1 to 200 (profile links) | 20 |
| `replies` | include replies (profile links) | `false` |
| `reposts` | include reposts (profile links) | `false` |
| `paper` | `A4`, `Letter` (PDF) | `A4` |

A `Document` has `body`, `content_type`, `filename` (PDF), `credits_charged`, `credits_remaining`, `rate_limit_remaining` and `posts_returned` (Markdown and text). `text()` returns the body as `&str`.

### Replies

```rust,no_run
# async fn run(client: twitterviewer::Client) -> twitterviewer::Result<()> {
let result = client.replies("https://x.com/jack/status/20", 50).await?;
for reply in &result.replies {
    println!("{}", reply.text);
}
# Ok(())
# }
```

### Credits

```rust,no_run
# async fn run(client: twitterviewer::Client) -> twitterviewer::Result<()> {
let balance = client.credits().await?; // costs no credits
println!("{} {} {}", balance.total, balance.plan.remaining, balance.purchased.remaining);
# Ok(())
# }
```

### Domain swap

The same conversion addressed like an x.com URL. Returns a Markdown `Document` unless the options name another format.

```rust,no_run
use twitterviewer::{Client, ConvertOptions, Format};

# async fn run(client: Client) -> twitterviewer::Result<()> {
let markdown = client.swap_profile("NASA", &ConvertOptions::new().max(10)).await?;
println!("{}", markdown.text()?);

let json = ConvertOptions::new().format(Format::Json);
let data = client.swap_post("jack", "20", &json).await?.to_convert_result()?;
# Ok(())
# }
```

## Errors and retries

Every method returns `twitterviewer::Result<T>`.

| `Error` variant | When |
| --- | --- |
| `Api(ApiError)` | Non-2xx answer. Has `status`, `code`, `message`, `retry_after_sec`, `details`. |
| `Transport(reqwest::Error)` | No complete response (DNS, connection, TLS, timeout). |
| `UnexpectedResponse` | A 2xx body that cannot be read, usually a wrong base URL. |
| `InvalidArgument` | A value that can never work; nothing was sent. |

```rust,no_run
use twitterviewer::{Client, Error, ErrorCode};

# async fn run(client: Client) {
match client.replies("https://x.com/jack/status/20", None).await {
    Ok(result) => println!("{} replies", result.replies.len()),
    Err(Error::Api(error)) if error.code == Some(ErrorCode::LimitReached) => {
        // PLUS_REQUIRED or INSUFFICIENT_CREDITS
        println!("{}", error.details["reason"]);
    }
    Err(error) => eprintln!("{error}"),
}
# }
```

Every method is retried the same way, up to `max_retries` times:

- **429 and 5xx**, with or without an API error body (gateway error pages included).
- **Network errors**: failed connections, timeouts and dropped connections.

How retrying behaves:

- The wait is `retryAfterSec` when the server sends it, otherwise exponential backoff (about 0.5 s, 1 s, 2 s, at most 8 s).
- While an identical request is still running, the API waits for it; after a minute it answers 503 with `details.reason` = `IN_PROGRESS` and `retryAfterSec`, which is retried like any other 503.
- 402, other 4xx answers and 501 (`UNSUPPORTED`) are never retried.
- A wait longer than 120 seconds is not performed; the error is returned with `retry_after_sec` set.
- The default HTTP client also limits connecting to 10 seconds.

Retrying does not cost credits twice: see [Credits](#credits).

## Credits

**1 credit = 1 post returned.** A quoted post counts as one more post; author profiles are free. Errors and empty results are free.

A repeated request by the same account within 10 minutes returns the first result and is not charged again, so retrying is safe. The same request means:

- convert and swap: the same link (case-insensitive) with the same scope, `max`, `replies` and `reposts`. Format and stats do not matter; PDF is tracked separately.
- replies: the same post id and `max`.

If that result was partial (limited by the balance, or a free website preview of a conversion) and the account now has credits, the request is treated as new and charged. Every authenticated request, including `credits()`, counts toward the per-minute rate limit. Full rules: <https://twitterviewer.ai/docs/api>.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo package --allow-dirty
```

Integration tests return early unless both variables are set (they spend a few credits):

```bash
TWITTERVIEWER_BASE_URL=http://localhost:3400 TWITTERVIEWER_API_KEY=tv_live_... cargo test --test live -- --nocapture
```

`openapi.json` is the contract; a test fails when an operation has no method.

## License

MIT
