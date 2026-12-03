//! Runs against a real server only when `TWITTERVIEWER_BASE_URL` and `TWITTERVIEWER_API_KEY` are both set.
//! Costs a few credits.

use twitterviewer::{Client, ConvertOptions, ErrorCode};

fn live_client() -> Option<Client> {
    let set = |name| std::env::var(name).is_ok_and(|value| !value.is_empty());
    if set("TWITTERVIEWER_BASE_URL") && set("TWITTERVIEWER_API_KEY") {
        Some(Client::from_env().unwrap())
    } else {
        eprintln!("skipped: set TWITTERVIEWER_BASE_URL and TWITTERVIEWER_API_KEY");
        None
    }
}

#[tokio::test]
async fn live_credits() {
    let Some(client) = live_client() else { return };

    assert!(client.credits().await.unwrap().total >= 0);
}

#[tokio::test]
async fn live_convert() {
    let Some(client) = live_client() else { return };
    let url = "https://x.com/jack/status/20";
    let options = ConvertOptions::new();

    let document = client.convert_to_text(url, &options).await.unwrap();
    assert!(!document.body.is_empty());
    assert!(!client
        .convert(url, &options)
        .await
        .unwrap()
        .posts
        .is_empty());
}

#[tokio::test]
async fn live_invalid_key() {
    if live_client().is_none() {
        return;
    }
    let client = Client::new(format!("tv_live_{}", "0".repeat(32))).unwrap();

    let error = client.credits().await.unwrap_err();

    assert_eq!(error.code(), Some(&ErrorCode::Unauthorized));
}
