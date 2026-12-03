use serde::Serialize;

/// What to read from a post link. Profile links always return recent posts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// The author's connected posts (server default).
    Thread,
    /// Only the linked post.
    Post,
    /// The thread plus the first page of replies.
    Conversation,
}

/// Output format of a conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// Markdown.
    Markdown,
    /// Markdown with YAML front matter for Obsidian.
    Obsidian,
    /// Plain text.
    Text,
    /// Structured JSON.
    Json,
    /// Server-side PDF.
    Pdf,
}

impl Format {
    pub(crate) fn media_type(self) -> &'static str {
        match self {
            Format::Markdown | Format::Obsidian => "text/markdown",
            Format::Text => "text/plain",
            Format::Json => "application/json",
            Format::Pdf => "application/pdf",
        }
    }
}

/// Engagement numbers in the rendered document. JSON posts always carry their counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stats {
    /// On every post (server default).
    All,
    /// On the first post only.
    Root,
    /// Nowhere.
    Off,
}

/// Page size of a PDF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    /// A4 (server default).
    A4,
    /// US Letter.
    Letter,
}

/// Optional settings of the convert and swap operations. Whatever is not set is not sent, so the server default
/// applies.
///
/// ```
/// use twitterviewer::{ConvertOptions, Scope, Stats};
///
/// let options = ConvertOptions::new().scope(Scope::Conversation).stats(Stats::Off);
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ConvertOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    scope: Option<Scope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<Format>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stats: Option<Stats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replies: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reposts: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    paper: Option<Paper>,
}

impl ConvertOptions {
    /// Empty options: every server default.
    pub fn new() -> Self {
        Self::default()
    }

    /// Post links only. Server default: [`Scope::Thread`].
    #[must_use]
    pub fn scope(mut self, scope: Scope) -> Self {
        self.scope = Some(scope);
        self
    }

    /// Output format. Each client method documents which values it accepts.
    #[must_use]
    pub fn format(mut self, format: Format) -> Self {
        self.format = Some(format);
        self
    }

    /// Engagement numbers in the rendered document. Server default: [`Stats::All`].
    #[must_use]
    pub fn stats(mut self, stats: Stats) -> Self {
        self.stats = Some(stats);
        self
    }

    /// Profile links only: number of recent posts, 1 to 200. Server default: 20.
    #[must_use]
    pub fn max(mut self, max: u32) -> Self {
        self.max = Some(max);
        self
    }

    /// Profile links only: include the account's replies. Server default: false.
    #[must_use]
    pub fn replies(mut self, replies: bool) -> Self {
        self.replies = Some(replies);
        self
    }

    /// Profile links only: include reposts. Server default: false.
    #[must_use]
    pub fn reposts(mut self, reposts: bool) -> Self {
        self.reposts = Some(reposts);
        self
    }

    /// PDF page size. Server default: [`Paper::A4`].
    #[must_use]
    pub fn paper(mut self, paper: Paper) -> Self {
        self.paper = Some(paper);
        self
    }
}
