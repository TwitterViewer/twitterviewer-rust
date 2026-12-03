#![allow(dead_code)] // each test binary uses a part of these helpers

use std::time::Duration;

use serde_json::{json, Value};
use twitterviewer::{Client, ClientBuilder};
use wiremock::{MockServer, ResponseTemplate};

pub const KEY: &str = "tv_live_00000000000000000000000000000000";

pub fn builder(server: &MockServer) -> ClientBuilder {
    Client::builder()
        .api_key(KEY)
        .base_url(format!("{}/", server.uri()))
        .retry_base_delay(Duration::from_millis(1))
}

pub fn client(server: &MockServer) -> Client {
    builder(server).build().unwrap()
}

pub fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

pub fn text(body: &str, content_type: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.as_bytes().to_vec(), content_type)
}

pub fn api_error(status: u16, code: &str, retry_after_sec: Option<u64>) -> ResponseTemplate {
    let mut error = json!({ "code": code, "message": "Nope" });
    if let Some(seconds) = retry_after_sec {
        error["retryAfterSec"] = json!(seconds);
    }
    ResponseTemplate::new(status).set_body_json(json!({ "error": error }))
}

pub fn user_lite() -> Value {
    json!({
        "id": "11348282", "handle": "NASA", "name": "NASA", "avatarUrl": null, "verified": true,
        "verifiedType": "government", "protected": false
    })
}

pub fn user() -> Value {
    let mut user = user_lite();
    let rest = json!({
        "bannerUrl": null, "bio": "Exploring", "location": "Earth", "website": "https://nasa.gov",
        "followers": 90000000, "following": 100, "postsCount": 70000, "likesCount": null,
        "mediaCount": 25000, "createdAt": "2007-12-19T20:20:32.000Z", "pinnedTweetIds": ["1"]
    });
    user.as_object_mut()
        .unwrap()
        .extend(rest.as_object().unwrap().clone());
    user
}

pub fn tweet(quoting: bool) -> Value {
    json!({
        "id": "20", "url": "https://x.com/NASA/status/20", "author": user_lite(), "text": "Hello 🚀",
        "lang": "en", "createdAt": "2026-11-30T10:00:00.000Z", "replyCount": 1, "repostCount": 2,
        "likeCount": 3, "quoteCount": 0, "bookmarkCount": null, "viewCount": 100,
        "media": [{
            "id": "m1", "kind": "video", "url": "https://pbs.twimg.com/c.jpg", "width": 1280,
            "height": 720, "altText": null, "durationMs": 1500,
            "variants": [{
                "url": "https://video.twimg.com/v.mp4", "contentType": "video/mp4", "bitrate": 832000,
                "width": 640, "height": 360
            }]
        }],
        "quoted": if quoting { tweet(false) } else { Value::Null },
        "repostedBy": null, "inReplyTo": { "tweetId": "19", "handle": "NASA" }, "conversationId": "19",
        "pinned": false,
        "article": { "id": "a1", "title": "T", "markdown": "# T", "coverUrl": null, "url": "https://x.com/a" },
        "poll": {
            "options": [{ "label": "Yes", "votes": 5 }], "totalVotes": 5,
            "endsAt": "2026-12-02T00:00:00Z", "ended": false
        },
        "card": {
            "url": "https://example.com", "title": "Example", "description": null, "domain": "example.com",
            "imageUrl": null
        },
        "communityNote": null, "sensitive": false
    })
}

pub fn convert_result() -> Value {
    json!({
        "kind": "thread", "title": "Hello", "sourceUrl": "https://x.com/NASA/status/20", "author": user(),
        "markdown": "# Hello", "text": "Hello", "posts": [tweet(true)], "replies": [], "postsReturned": 2,
        "wordCount": 1, "credits": { "charged": 2, "remaining": 48 }
    })
}

pub fn replies_result() -> Value {
    json!({
        "sourceUrl": "https://x.com/NASA/status/20", "replies": [tweet(false)], "postsReturned": 1,
        "credits": { "charged": 1, "remaining": 45 }
    })
}

pub fn credit_balance() -> Value {
    json!({
        "total": 3045, "unlimited": false,
        "plan": { "remaining": 3000, "granted": 3000, "expiresAt": "2027-01-01T00:00:00Z" },
        "purchased": { "remaining": 45 }
    })
}
