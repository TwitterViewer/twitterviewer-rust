//! Fails when the vendored openapi.json and the crate drift apart.

mod common;

use std::collections::BTreeSet;
use std::path::Path;

use common::*;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use twitterviewer::models::{
    Article, Billing, Card, Media, Poll, Tweet, User, UserLite, VideoVariant,
};
use twitterviewer::{
    ConvertOptions, ConvertResult, CreditBalance, ErrorCode, Format, Paper, RepliesResult, Scope,
    Stats,
};
use wiremock::{Mock, MockServer};

fn read(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn spec() -> Value {
    read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("openapi.json"))
}

fn keys(value: &Value) -> BTreeSet<String> {
    value.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn vendored_spec_matches_the_shared_one() {
    let shared = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openapi.json");
    if !shared.is_file() {
        eprintln!("skipped: no shared openapi.json next to the repository");
        return;
    }
    assert_eq!(read(&shared), spec());
}

#[tokio::test]
async fn every_operation_has_a_method_that_calls_it() {
    let mut seen = BTreeSet::new();
    for (path, operations) in spec()["paths"].as_object().unwrap() {
        for (verb, operation) in operations.as_object().unwrap() {
            if operation["tags"]
                .as_array()
                .unwrap()
                .contains(&"CLI login".into())
            {
                continue;
            }
            let id = operation["operationId"].as_str().unwrap();
            let response = match id {
                "convert" | "convertByQuery" => ok(convert_result()),
                "listReplies" => ok(replies_result()),
                "getCredits" => ok(credit_balance()),
                "swapProfile" | "swapPost" => text("# x", "text/markdown"),
                other => panic!("no client method for operation {other}"),
            };
            let server = MockServer::start().await;
            Mock::given(wiremock::matchers::any())
                .respond_with(response)
                .mount(&server)
                .await;
            let client = client(&server);
            let none = ConvertOptions::new();

            match id {
                "convert" => client.convert("@NASA", &none).await.map(drop),
                "convertByQuery" => client.convert_by_query("@NASA", &none).await.map(drop),
                "listReplies" => client
                    .replies("https://x.com/a/status/1", None)
                    .await
                    .map(drop),
                "getCredits" => client.credits().await.map(drop),
                "swapProfile" => client.swap_profile("NASA", &none).await.map(drop),
                "swapPost" => client.swap_post("NASA", "20", &none).await.map(drop),
                _ => unreachable!(),
            }
            .unwrap();

            let request = &server.received_requests().await.unwrap()[0];
            assert_eq!(request.method.as_str(), verb.to_uppercase(), "{id}");
            let expected: Vec<&str> = path.split('/').collect();
            let actual: Vec<&str> = request.url.path().split('/').collect();
            assert_eq!(expected.len(), actual.len(), "{id}");
            for (want, got) in expected.iter().zip(&actual) {
                assert!(want.starts_with('{') || want == got, "{id}: {path}");
            }
            seen.insert(id.to_owned());
        }
    }
    assert_eq!(seen.len(), 6);
}

#[test]
fn error_codes_match() {
    let spec = spec();
    let expected: BTreeSet<&str> = spec["components"]["schemas"]["ErrorCode"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap())
        .collect();
    let known: BTreeSet<&str> = ErrorCode::KNOWN.iter().map(ErrorCode::as_str).collect();

    assert_eq!(expected, known);
    for code in ErrorCode::KNOWN {
        assert_eq!(&ErrorCode::from(code.as_str()), code);
    }
}

fn assert_model<T: DeserializeOwned + Serialize>(schema: &str, fixture: Value) {
    let model: T = serde_json::from_value(fixture).unwrap();
    let serialized = serde_json::to_value(model).unwrap();
    assert_eq!(
        keys(&spec()["components"]["schemas"][schema]["properties"]),
        keys(&serialized),
        "{schema}"
    );
}

#[test]
fn models_cover_every_schema_property() {
    let tweet = tweet(true);
    assert_model::<UserLite>("UserLite", user_lite());
    assert_model::<User>("User", user());
    assert_model::<Media>("Media", tweet["media"][0].clone());
    assert_model::<VideoVariant>("VideoVariant", tweet["media"][0]["variants"][0].clone());
    assert_model::<Article>("Article", tweet["article"].clone());
    assert_model::<Poll>("Poll", tweet["poll"].clone());
    assert_model::<Card>("Card", tweet["card"].clone());
    assert_model::<Billing>("Billing", convert_result()["credits"].clone());
    assert_model::<Tweet>("Tweet", tweet);
    assert_model::<ConvertResult>("ConvertResult", convert_result());
    assert_model::<RepliesResult>("RepliesResult", replies_result());
    assert_model::<CreditBalance>("CreditBalance", credit_balance());
}

#[test]
fn options_cover_the_convert_request() {
    let options = ConvertOptions::new()
        .scope(Scope::Thread)
        .format(Format::Json)
        .stats(Stats::All)
        .max(1)
        .replies(true)
        .reposts(true)
        .paper(Paper::A4);
    let mut sent = keys(&serde_json::to_value(options).unwrap());
    sent.insert("url".to_owned());

    assert_eq!(
        keys(&spec()["components"]["schemas"]["ConvertRequest"]["properties"]),
        sent
    );
}
