//! Kept in its own test binary with a single test: it changes the process environment.

mod common;

use twitterviewer::{Client, Error};
use wiremock::matchers::{header, path};
use wiremock::{Mock, MockServer};

#[test]
fn configuration_comes_from_the_environment() {
    std::env::remove_var("TWITTERVIEWER_API_KEY");
    assert!(matches!(Client::from_env(), Err(Error::InvalidArgument(_))));

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(MockServer::start());
    runtime.block_on(
        Mock::given(path("/api/v1/credits"))
            .and(header("authorization", "Bearer tv_live_env"))
            .respond_with(common::ok(common::credit_balance()))
            .expect(1)
            .mount(&server),
    );
    std::env::set_var("TWITTERVIEWER_API_KEY", "tv_live_env");
    std::env::set_var("TWITTERVIEWER_BASE_URL", server.uri());

    let client = Client::from_env().unwrap();

    runtime.block_on(client.credits()).unwrap();
}
