//! `TWITTERVIEWER_API_KEY=tv_live_... cargo run --example quickstart`

use twitterviewer::{Client, ConvertOptions};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::from_env()?;

    let thread = client
        .convert("https://x.com/jack/status/20", &ConvertOptions::new())
        .await?;

    println!("{}", thread.markdown);
    println!(
        "charged {} credits, {} left",
        thread.credits.charged, thread.credits.remaining
    );
    Ok(())
}
