mod common;

use std::io::Read;
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use serde_json::{json, Value};
use twitterviewer::{
    Client, ConvertOptions, Error, ErrorCode, Format, Paper, Scope, Stats, StatusCode,
};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// Answers every request with `response`.
async fn serve(response: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(response)
        .mount(&server)
        .await;
    server
}

/// Answers each response once, in order.
async fn serve_in_order(responses: Vec<ResponseTemplate>) -> MockServer {
    let server = MockServer::start().await;
    for response in responses {
        Mock::given(wiremock::matchers::any())
            .respond_with(response)
            .up_to_n_times(1)
            .mount(&server)
            .await;
    }
    server
}

async fn request_count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

async fn last_query(server: &MockServer) -> Vec<(String, String)> {
    let requests = server.received_requests().await.unwrap();
    requests
        .last()
        .unwrap()
        .url
        .query_pairs()
        .into_owned()
        .collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[tokio::test]
async fn convert_posts_json_and_parses_the_result() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/convert"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .and(header("accept", "application/json"))
        .and(header("content-type", "application/json"))
        .and(header(
            "user-agent",
            concat!("twitterviewer-rust/", env!("CARGO_PKG_VERSION")),
        ))
        .and(body_json(json!({
            "url": "https://x.com/NASA/status/20", "scope": "conversation", "format": "obsidian",
            "stats": "root", "max": 50, "replies": true, "reposts": false
        })))
        .respond_with(ok(convert_result()))
        .expect(1)
        .mount(&server)
        .await;
    let options = ConvertOptions::new()
        .scope(Scope::Conversation)
        .format(Format::Obsidian)
        .stats(Stats::Root)
        .max(50)
        .replies(true)
        .reposts(false);

    let result = client(&server)
        .convert("https://x.com/NASA/status/20", &options)
        .await
        .unwrap();

    assert_eq!(result.kind, "thread");
    assert_eq!(result.credits.charged, 2);
    assert_eq!(result.author.lite().handle, "NASA");
    assert_eq!(result.author.full().unwrap().followers, Some(90_000_000));
    let tweet = &result.posts[0];
    assert_eq!(tweet.quoted.as_ref().unwrap().id, "20");
    assert_eq!(tweet.media[0].duration_ms, Some(1500.0));
    assert_eq!(tweet.media[0].variants[0].content_type, "video/mp4");
    assert_eq!(tweet.poll.as_ref().unwrap().options[0].label, "Yes");
    assert_eq!(tweet.in_reply_to.as_ref().unwrap().tweet_id, "19");
}

#[tokio::test]
async fn convert_sends_only_what_is_set_and_tolerates_unknown_and_absent_fields() {
    let mut body = convert_result();
    body["author"] = user_lite();
    body["someFutureField"] = json!(true);
    let post = body["posts"][0].as_object_mut().unwrap();
    for optional in ["article", "poll", "card", "communityNote", "sensitive"] {
        post.remove(optional);
    }
    let server = MockServer::start().await;
    Mock::given(body_json(json!({ "url": "@NASA" })))
        .respond_with(ok(body))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server)
        .convert("@NASA", &ConvertOptions::new())
        .await
        .unwrap();

    assert!(result.author.full().is_none());
    assert!(result.posts[0].poll.is_none());
}

#[tokio::test]
async fn convert_by_query_uses_get() {
    let server = serve(ok(convert_result())).await;
    let options = ConvertOptions::new().max(5).replies(false).reposts(true);

    client(&server)
        .convert_by_query("https://x.com/NASA", &options)
        .await
        .unwrap();

    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!(request.method.as_str(), "GET");
    assert_eq!(request.url.path(), "/api/v1/convert");
    assert_eq!(
        last_query(&server).await,
        pairs(&[
            ("url", "https://x.com/NASA"),
            ("max", "5"),
            ("replies", "false"),
            ("reposts", "true")
        ])
    );
}

#[tokio::test]
async fn convert_to_text_returns_the_body_and_headers() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(header("accept", "text/markdown"))
        .and(body_json(json!({ "url": "@NASA", "format": "markdown" })))
        .respond_with(
            text("# Hello 🚀", "text/markdown; charset=utf-8")
                .insert_header("x-credits-charged", "1")
                .insert_header("x-credits-remaining", "49")
                .insert_header("x-ratelimit-remaining", "9")
                .insert_header("x-posts-returned", "1"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let document = client(&server)
        .convert_to_text("@NASA", &ConvertOptions::new())
        .await
        .unwrap();

    assert_eq!(document.text().unwrap(), "# Hello 🚀");
    assert_eq!(document.credits_charged, Some(1));
    assert_eq!(document.credits_remaining, Some(49));
    assert_eq!(document.rate_limit_remaining, Some(9));
    assert_eq!(document.posts_returned, Some(1));
    assert_eq!(document.filename, None);
}

#[tokio::test]
async fn convert_to_plain_text() {
    let server = serve(text("Hello", "text/plain; charset=utf-8")).await;

    let document = client(&server)
        .convert_to_text("@NASA", &ConvertOptions::new().format(Format::Text))
        .await
        .unwrap();

    assert_eq!(document.text().unwrap(), "Hello");
    assert_eq!(document.rate_limit_remaining, None);
}

#[tokio::test]
async fn convert_to_pdf_returns_binary() {
    let pdf: &[u8] = b"%PDF-1.7\n\x00\x01\xff\xfe";
    let server = MockServer::start().await;
    Mock::given(header("accept", "application/pdf"))
        .and(body_json(
            json!({ "url": "@NASA", "format": "pdf", "paper": "letter" }),
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw(pdf.to_vec(), "application/pdf")
                .insert_header("content-disposition", "inline; filename=\"Hello.pdf\"")
                .insert_header("x-credits-charged", "2"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let document = client(&server)
        .convert_to_pdf("@NASA", &ConvertOptions::new().paper(Paper::Letter))
        .await
        .unwrap();

    assert_eq!(document.body, pdf);
    assert_eq!(document.filename.as_deref(), Some("Hello.pdf"));
    assert_eq!(document.credits_charged, Some(2));
    assert!(document.text().is_err());
}

#[tokio::test]
async fn pdf_filename_prefers_utf8_and_never_is_a_path() {
    for (disposition, expected) in [
        (
            "inline; filename=\"thread.pdf\"; filename*=UTF-8''%E5%AE%87%E5%AE%99-1.pdf",
            "\u{5B87}\u{5B99}-1.pdf",
        ),
        (
            "inline; filename*=UTF-8''..%2F..%5Cetc.pdf",
            "..-..-etc.pdf",
        ),
        (
            "inline; filename=\"a.pdf\"; filename*=UTF-8''%FF.pdf",
            "a.pdf",
        ),
        (
            "inline; filename=\"b.pdf\"; filename*=UTF-8''%+1.pdf",
            "b.pdf",
        ),
    ] {
        let server = serve(
            text("%PDF", "application/pdf").insert_header("content-disposition", disposition),
        )
        .await;

        let document = client(&server)
            .convert_to_pdf("@NASA", &ConvertOptions::new())
            .await
            .unwrap();

        assert_eq!(document.filename.as_deref(), Some(expected));
    }
}

#[tokio::test]
async fn replies_omits_max_when_none() {
    let server = serve(ok(replies_result())).await;

    let result = client(&server)
        .replies("https://x.com/NASA/status/20", None)
        .await
        .unwrap();

    assert_eq!(result.replies.len(), 1);
    assert_eq!(
        last_query(&server).await,
        pairs(&[("url", "https://x.com/NASA/status/20")])
    );
}

#[tokio::test]
async fn credits_returns_the_balance() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/credits"))
        .respond_with(ok(credit_balance()))
        .mount(&server)
        .await;

    let balance = client(&server).credits().await.unwrap();

    assert_eq!(balance.total, 3045);
    assert_eq!(balance.plan.granted, 3000);
    assert_eq!(balance.purchased.remaining, 45);
}

#[tokio::test]
async fn swap_profile_strips_the_at_sign() {
    let server = MockServer::start().await;
    Mock::given(path("/api/v1/swap/NASA"))
        .and(query_param("max", "3"))
        .respond_with(text("# NASA", "text/markdown; charset=utf-8"))
        .expect(1)
        .mount(&server)
        .await;

    let document = client(&server)
        .swap_profile("@NASA", &ConvertOptions::new().max(3))
        .await
        .unwrap();

    assert_eq!(document.text().unwrap(), "# NASA");
}

#[tokio::test]
async fn swap_post_as_json() {
    let server = serve(ok(convert_result())).await;
    let options = ConvertOptions::new()
        .format(Format::Json)
        .scope(Scope::Post);

    let document = client(&server)
        .swap_post("NASA", "20", &options)
        .await
        .unwrap();

    assert_eq!(document.to_convert_result().unwrap().title, "Hello");
    assert_eq!(
        server.received_requests().await.unwrap()[0].url.path(),
        "/api/v1/swap/NASA/status/20"
    );
}

#[tokio::test]
async fn api_errors_carry_status_code_message_and_details() {
    let server = serve(ResponseTemplate::new(402).set_body_json(json!({ "error": {
        "code": "LIMIT_REACHED", "message": "Not enough credits",
        "details": { "reason": "INSUFFICIENT_CREDITS", "required": 5, "balance": 0 }
    }})))
    .await;

    let error = client(&server)
        .replies("https://x.com/a/status/1", None)
        .await
        .unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::PAYMENT_REQUIRED));
    assert_eq!(error.code(), Some(&ErrorCode::LimitReached));
    assert_eq!(error.retry_after_sec(), None);
    let api = error.as_api().unwrap();
    assert_eq!(api.message, "Not enough credits");
    assert_eq!(api.details["reason"], Value::from("INSUFFICIENT_CREDITS"));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn client_errors_are_not_retried() {
    for (status, code) in [
        (400, "INVALID_INPUT"),
        (401, "UNAUTHORIZED"),
        (403, "PROTECTED"),
        (404, "NOT_FOUND"),
        (410, "SUSPENDED"),
        (418, "SOMETHING_NEW"),
    ] {
        let server = serve(api_error(status, code, None)).await;

        let error = client(&server).credits().await.unwrap_err();

        assert_eq!(error.status().unwrap().as_u16(), status);
        assert_eq!(error.code().unwrap().as_str(), code);
        assert_eq!(request_count(&server).await, 1);
    }
}

#[tokio::test]
async fn rate_limit_waits_for_retry_after_sec() {
    let server = serve_in_order(vec![
        api_error(429, "RATE_LIMITED", Some(1)),
        ok(credit_balance()),
    ])
    .await;
    let started = Instant::now();

    client(&server).credits().await.unwrap();

    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn retry_after_header_is_used_when_the_body_has_none() {
    let server = serve_in_order(vec![
        ResponseTemplate::new(429).insert_header("retry-after", "1"),
        ok(credit_balance()),
    ])
    .await;
    let started = Instant::now();

    client(&server).credits().await.unwrap();

    assert!(started.elapsed() >= Duration::from_secs(1));
}

#[tokio::test]
async fn long_retry_after_is_returned_instead_of_waiting() {
    let server = serve(api_error(429, "RATE_LIMITED", Some(3600))).await;

    let error = client(&server).credits().await.unwrap_err();

    assert_eq!(error.retry_after_sec(), Some(3600));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn server_errors_are_retried_then_returned() {
    let server = serve(api_error(502, "UPSTREAM", None)).await;

    let error = client(&server).credits().await.unwrap_err();

    assert_eq!(error.code(), Some(&ErrorCode::Upstream));
    assert_eq!(request_count(&server).await, 3);
}

#[tokio::test]
async fn backoff_doubles() {
    let server = serve(api_error(500, "INTERNAL", None)).await;
    let client = builder(&server)
        .retry_base_delay(Duration::from_millis(100))
        .build()
        .unwrap();
    let started = Instant::now();

    client.credits().await.unwrap_err();

    // 100 ms + 200 ms, each shortened by at most 25% jitter.
    assert!(started.elapsed() >= Duration::from_millis(225));
}

#[tokio::test]
async fn post_body_is_resent_on_retry() {
    let server = serve_in_order(vec![
        api_error(503, "SERVICE_UNAVAILABLE", None),
        ok(convert_result()),
    ])
    .await;

    client(&server)
        .convert("@NASA", &ConvertOptions::new())
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].body, requests[1].body);
}

#[tokio::test]
async fn timeouts_are_retried_then_returned() {
    let server = serve(ok(credit_balance()).set_delay(Duration::from_secs(5))).await;
    let client = builder(&server)
        .timeout(Duration::from_millis(100))
        .max_retries(1)
        .build()
        .unwrap();

    let error = client.credits().await.unwrap_err();

    assert!(matches!(&error, Error::Transport(cause) if cause.is_timeout()));
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn connection_errors_are_transport_errors() {
    let client = Client::builder()
        .api_key(KEY)
        .base_url("http://127.0.0.1:1")
        .retry_base_delay(Duration::from_millis(1))
        .build()
        .unwrap();

    let error = client.credits().await.unwrap_err();

    assert!(matches!(error, Error::Transport(cause) if cause.is_connect()));
}

#[tokio::test]
async fn zero_retries() {
    let server = serve(api_error(500, "INTERNAL", None)).await;
    let client = builder(&server).max_retries(0).build().unwrap();

    client.credits().await.unwrap_err();

    assert_eq!(request_count(&server).await, 1);
}

/// A server that reads each request and hangs up without answering. Returns its address and a request counter.
fn hang_up_server() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut buffer = [0; 4096];
            let _ = stream.unwrap().read(&mut buffer);
            seen.fetch_add(1, Ordering::SeqCst);
        }
    });
    (address, count)
}

async fn call(client: &Client, operation: &str) -> twitterviewer::Result<()> {
    let none = ConvertOptions::new();
    match operation {
        "convert" => client.convert("@NASA", &none).await.map(drop),
        "replies" => client
            .replies("https://x.com/a/status/1", None)
            .await
            .map(drop),
        _ => client.credits().await.map(drop),
    }
}

const OPERATIONS: [&str; 3] = ["convert", "replies", "credits"];

#[tokio::test]
async fn every_operation_retries_dropped_connections() {
    for operation in OPERATIONS {
        let (address, count) = hang_up_server();
        let client = Client::builder()
            .api_key(KEY)
            .base_url(address)
            .retry_base_delay(Duration::from_millis(1))
            .build()
            .unwrap();

        let error = call(&client, operation).await.unwrap_err();

        assert!(matches!(error, Error::Transport(_)));
        assert_eq!(count.load(Ordering::SeqCst), 3, "{operation}");
    }
}

#[tokio::test]
async fn every_operation_retries_timeouts_gateway_pages_and_in_progress() {
    for operation in OPERATIONS {
        let body = match operation {
            "convert" => convert_result(),
            "replies" => replies_result(),
            _ => credit_balance(),
        };
        let server = serve_in_order(vec![
            ok(body.clone()).set_delay(Duration::from_secs(5)),
            ResponseTemplate::new(502).set_body_raw("<html></html>", "text/html"),
            ResponseTemplate::new(429),
            api_error(503, "SERVICE_UNAVAILABLE", Some(1)),
            ok(body),
        ])
        .await;
        let client = builder(&server)
            .timeout(Duration::from_millis(200))
            .max_retries(4)
            .build()
            .unwrap();
        let started = Instant::now();

        call(&client, operation).await.unwrap();

        assert!(
            started.elapsed() >= Duration::from_secs(1),
            "waits retryAfterSec"
        );
        assert_eq!(request_count(&server).await, 5, "{operation}");
    }
}

#[tokio::test]
async fn unsupported_is_not_retried() {
    let server = serve(api_error(501, "UNSUPPORTED", None)).await;

    let error = client(&server).credits().await.unwrap_err();

    assert_eq!(error.code(), Some(&ErrorCode::Unsupported));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn non_json_error_page() {
    let server = serve(ResponseTemplate::new(502).set_body_raw("<html></html>", "text/html")).await;

    let error = client(&server).credits().await.unwrap_err();

    assert_eq!(error.status(), Some(StatusCode::BAD_GATEWAY));
    assert_eq!(error.code(), None);
    assert_eq!(
        error.to_string(),
        "API error 502 Bad Gateway: the API answered with HTTP 502"
    );
}

#[tokio::test]
async fn html_on_success_is_rejected() {
    let server = serve(text("<html></html>", "text/html")).await;
    let client = client(&server);

    let json = client.credits().await.unwrap_err();
    let pdf = client
        .convert_to_pdf("@NASA", &ConvertOptions::new())
        .await
        .unwrap_err();

    assert!(matches!(json, Error::UnexpectedResponse(_)));
    assert!(matches!(pdf, Error::UnexpectedResponse(_)));
}

#[tokio::test]
async fn invalid_calls_send_nothing() {
    let server = serve(ok(convert_result())).await;
    let client = client(&server);
    let none = ConvertOptions::new();
    let pdf = ConvertOptions::new().format(Format::Pdf);
    let json = ConvertOptions::new().format(Format::Json);
    let markdown = ConvertOptions::new().format(Format::Markdown);

    let errors = [
        client.convert("@a", &pdf).await.map(drop),
        client.convert_by_query("@a", &pdf).await.map(drop),
        client.convert_to_text("@a", &json).await.map(drop),
        client.convert_to_pdf("@a", &markdown).await.map(drop),
        client.swap_profile("../credits", &none).await.map(drop),
        client.swap_post("NASA", "20/..", &none).await.map(drop),
    ];

    for result in errors {
        assert!(matches!(result, Err(Error::InvalidArgument(_))));
    }
    assert_eq!(request_count(&server).await, 0);
}

#[test]
fn bad_configuration_is_rejected() {
    let invalid = [
        Client::builder().api_key("  "),
        Client::builder().api_key("a\nb"),
        Client::builder().api_key(KEY).base_url("localhost:3400"),
        Client::builder().api_key(KEY).timeout(Duration::ZERO),
    ];

    for builder in invalid {
        assert!(matches!(builder.build(), Err(Error::InvalidArgument(_))));
    }
}

#[test]
fn debug_output_hides_the_key() {
    let client = Client::new(KEY).unwrap();

    let debug = format!("{client:?}");

    assert!(debug.contains("https://") || debug.contains("http://"));
    assert!(!debug.contains(KEY));
    assert!(debug.contains("timeout: 90s"), "default timeout");
}
