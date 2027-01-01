//! Core types and input handling for moderations

use crate::models::wire::open_enum;
use crate::{De, Ser};

/// Input for moderation requests
#[derive(Debug, Clone, PartialEq, Ser, De)]
#[serde(untagged)]
pub enum ModerationInput {
    /// Single text string
    String(String),
    /// Array of text strings
    StringArray(Vec<String>),
    /// Text and images that are classified together, giving one result
    Items(Vec<ModerationInputItem>),
}

/// One part of a multi-modal moderation input
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum ModerationInputItem {
    /// Text
    Text {
        /// The text to classify
        text: String,
    },
    /// An image
    ImageUrl {
        /// Where the image is
        image_url: ModerationImageUrl,
    },
}

/// Location of an image to classify
#[derive(Debug, Clone, PartialEq, Eq, Ser, De)]
pub struct ModerationImageUrl {
    /// URL of the image, or a data URL with its base64-encoded content
    pub url: String,
}

impl ModerationInputItem {
    /// A piece of text
    #[must_use]
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text { text: text.into() }
    }

    /// An image, by URL or as a data URL
    #[must_use]
    pub fn image_url(url: impl Into<String>) -> Self {
        Self::ImageUrl {
            image_url: ModerationImageUrl { url: url.into() },
        }
    }
}

open_enum! {
    /// Kind of input that a category's score applies to
    ModerationInputType {
        /// Text
        Text => "text",
        /// Images
        Image => "image",
    }
}

/// Type alias for category getter function
pub type CategoryGetter = fn(&super::ModerationCategories) -> bool;

/// Type alias for score getter function
pub type ScoreGetter = fn(&super::CategoryScores) -> Option<f64>;
