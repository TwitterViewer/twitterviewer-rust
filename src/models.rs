//! Response types. Unknown fields are ignored, so new API fields do not break older versions of this crate.
//! Timestamps are RFC 3339 strings.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// The short form of an X account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct UserLite {
    /// Account id.
    pub id: String,
    /// Username without `@`.
    pub handle: String,
    /// Display name.
    pub name: String,
    /// Profile picture address.
    pub avatar_url: Option<String>,
    /// Whether the account is verified.
    pub verified: bool,
    /// `blue`, `business` or `government`.
    pub verified_type: Option<String>,
    /// Whether the posts are protected.
    pub protected: bool,
}

/// The full profile of an X account. The fields shared with the short form are in [`User::lite`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct User {
    /// Id, handle, name and verification.
    #[serde(flatten)]
    pub lite: UserLite,
    /// Header image address.
    pub banner_url: Option<String>,
    /// Profile description.
    pub bio: String,
    /// Location as written by the account.
    pub location: Option<String>,
    /// Website link.
    pub website: Option<String>,
    /// Follower count.
    pub followers: Option<i64>,
    /// Following count.
    pub following: Option<i64>,
    /// Number of posts.
    pub posts_count: Option<i64>,
    /// Number of likes given.
    pub likes_count: Option<i64>,
    /// Number of media posts.
    pub media_count: Option<i64>,
    /// When the account was created.
    pub created_at: Option<String>,
    /// Ids of pinned posts.
    pub pinned_tweet_ids: Vec<String>,
}

/// Author of a conversion: the full profile when available, otherwise the short form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum Author {
    /// Full profile.
    Full(Box<User>),
    /// Short form.
    Lite(UserLite),
}

impl Author {
    /// The fields every author has.
    pub fn lite(&self) -> &UserLite {
        match self {
            Author::Full(user) => &user.lite,
            Author::Lite(user) => user,
        }
    }

    /// The full profile, when available.
    pub fn full(&self) -> Option<&User> {
        match self {
            Author::Full(user) => Some(user),
            Author::Lite(_) => None,
        }
    }
}

/// One rendition of a video or GIF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct VideoVariant {
    /// File address.
    pub url: String,
    /// `video/mp4` or `application/x-mpegURL`.
    pub content_type: String,
    /// Bits per second.
    pub bitrate: Option<f64>,
    /// Width in pixels.
    pub width: Option<i64>,
    /// Height in pixels.
    pub height: Option<i64>,
}

/// A photo, video or GIF attached to a post.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Media {
    /// Media id.
    pub id: String,
    /// `photo`, `video` or `gif`.
    pub kind: String,
    /// Photo address; cover image for video and GIF.
    pub url: String,
    /// Width in pixels.
    pub width: Option<i64>,
    /// Height in pixels.
    pub height: Option<i64>,
    /// Alternative text.
    pub alt_text: Option<String>,
    /// Length of a video in milliseconds.
    pub duration_ms: Option<f64>,
    /// Renditions of a video or GIF.
    pub variants: Vec<VideoVariant>,
}

/// A long-form X article.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Article {
    /// Article id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Body as Markdown; preview text when the body is not available.
    pub markdown: String,
    /// Cover image address.
    pub cover_url: Option<String>,
    /// Article address.
    pub url: String,
}

/// One choice of a poll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PollOption {
    /// Choice text.
    pub label: String,
    /// Votes for this choice.
    pub votes: Option<i64>,
}

/// A poll attached to a post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Poll {
    /// The choices.
    pub options: Vec<PollOption>,
    /// Votes in total.
    pub total_votes: Option<i64>,
    /// When voting closes.
    pub ends_at: Option<String>,
    /// Whether voting has closed.
    pub ended: bool,
}

/// A link preview card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Card {
    /// Link address.
    pub url: String,
    /// Title.
    pub title: Option<String>,
    /// Description.
    pub description: Option<String>,
    /// Domain of the link.
    pub domain: Option<String>,
    /// Preview image address.
    pub image_url: Option<String>,
}

/// The post a reply answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ReplyTarget {
    /// Id of the answered post.
    pub tweet_id: String,
    /// Its author.
    pub handle: String,
}

/// A post on X.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Tweet {
    /// Post id.
    pub id: String,
    /// Post address.
    pub url: String,
    /// Who wrote it.
    pub author: UserLite,
    /// Text of the post.
    pub text: String,
    /// Language code.
    pub lang: Option<String>,
    /// When it was posted.
    pub created_at: String,
    /// Number of replies.
    pub reply_count: Option<i64>,
    /// Number of reposts.
    pub repost_count: Option<i64>,
    /// Number of likes.
    pub like_count: Option<i64>,
    /// Number of quotes.
    pub quote_count: Option<i64>,
    /// Number of bookmarks.
    pub bookmark_count: Option<i64>,
    /// Number of views.
    pub view_count: Option<i64>,
    /// Attached photos and videos.
    pub media: Vec<Media>,
    /// The quoted post.
    pub quoted: Option<Box<Tweet>>,
    /// Who reposted it, for reposts.
    pub reposted_by: Option<UserLite>,
    /// The answered post, for replies.
    pub in_reply_to: Option<ReplyTarget>,
    /// Id of the conversation.
    pub conversation_id: Option<String>,
    /// Whether it is pinned.
    pub pinned: bool,
    /// Long-form article.
    #[serde(default)]
    pub article: Option<Article>,
    /// Poll.
    #[serde(default)]
    pub poll: Option<Poll>,
    /// Link preview.
    #[serde(default)]
    pub card: Option<Card>,
    /// Community note text.
    #[serde(default)]
    pub community_note: Option<String>,
    /// Marked as sensitive content.
    #[serde(default)]
    pub sensitive: Option<bool>,
}

/// Credits used by one call. 1 credit = 1 post returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Billing {
    /// Credits charged by this call.
    pub charged: i64,
    /// Credits left; a very large fixed number for unlimited accounts.
    pub remaining: i64,
}

/// A converted post, thread, conversation or profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ConvertResult {
    /// `post`, `thread`, `conversation` or `profile`.
    pub kind: String,
    /// Document title.
    pub title: String,
    /// The x.com address.
    pub source_url: String,
    /// Author of the posts.
    pub author: Author,
    /// The document as Markdown, or Obsidian Markdown when the format is Obsidian.
    pub markdown: String,
    /// The same content as plain text.
    pub text: String,
    /// The author's posts.
    pub posts: Vec<Tweet>,
    /// Filled only for the conversation scope.
    pub replies: Vec<Tweet>,
    /// Posts, replies and quoted posts; the credit cost of a first request.
    pub posts_returned: i64,
    /// Words in the document.
    pub word_count: i64,
    /// Billing of this call.
    pub credits: Billing,
}

/// Replies under a post.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RepliesResult {
    /// Address of the post.
    pub source_url: String,
    /// The replies.
    pub replies: Vec<Tweet>,
    /// Number of replies. Quoted posts are not counted here but are charged.
    pub posts_returned: i64,
    /// Billing of this call.
    pub credits: Billing,
}

/// This month's subscription credits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PlanCredits {
    /// Credits left this month.
    pub remaining: i64,
    /// Credits granted this month.
    pub granted: i64,
    /// When these credits reset.
    pub expires_at: Option<String>,
}

/// Credits that never expire, including the sign-up credits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PurchasedCredits {
    /// Credits left.
    pub remaining: i64,
}

/// Credit balance by source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CreditBalance {
    /// Credits available.
    pub total: i64,
    /// Whether the account has no limit.
    pub unlimited: bool,
    /// Subscription credits.
    pub plan: PlanCredits,
    /// Non-expiring credits.
    pub purchased: PurchasedCredits,
}

/// A raw response body (Markdown, plain text, PDF or JSON) with the metadata sent in the response headers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Document {
    /// The bytes as received.
    pub body: Vec<u8>,
    /// Content type of the body.
    pub content_type: String,
    /// Suggested file name in UTF-8, PDF only. Contains no path separators.
    pub filename: Option<String>,
    /// Credits charged by this call.
    pub credits_charged: Option<i64>,
    /// Credits left.
    pub credits_remaining: Option<i64>,
    /// Requests left in this minute; `None` for accounts without a limit.
    pub rate_limit_remaining: Option<i64>,
    /// Posts in the document, quoted posts included; Markdown and text only.
    pub posts_returned: Option<i64>,
}

impl Document {
    /// The body as text.
    ///
    /// # Errors
    ///
    /// [`Error::UnexpectedResponse`] when the body is not UTF-8, as with a PDF.
    pub fn text(&self) -> Result<&str> {
        std::str::from_utf8(&self.body)
            .map_err(|_| Error::UnexpectedResponse("the document is not UTF-8 text".to_owned()))
    }

    /// Parses the body of a swap call made with [`Format::Json`](crate::Format::Json).
    ///
    /// # Errors
    ///
    /// [`Error::UnexpectedResponse`] when the body is not a JSON conversion result.
    pub fn to_convert_result(&self) -> Result<ConvertResult> {
        serde_json::from_slice(&self.body)
            .map_err(|error| Error::UnexpectedResponse(error.to_string()))
    }
}
