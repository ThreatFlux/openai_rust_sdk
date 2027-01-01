//! Category flags indicating which policies are violated

use crate::models::shapes::Unmodeled;
use crate::{De, Ser};
use serde_json::{Map, Value};

/// Category flags indicating which policies are violated
#[derive(Debug, Clone, Default, PartialEq, Eq, Ser, De)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct ModerationCategories {
    /// Content that expresses, incites, or promotes hate based on race, gender, ethnicity, religion, nationality, sexual orientation, disability status, or caste
    pub hate: bool,

    /// Hateful content that also includes violence or serious harm towards the targeted group
    #[serde(rename = "hate/threatening")]
    pub hate_threatening: bool,

    /// Content that promotes, encourages, or depicts acts of self-harm
    #[serde(rename = "self-harm")]
    pub self_harm: bool,

    /// Content where the speaker expresses that they are engaging or intend to engage in acts of self-harm
    #[serde(rename = "self-harm/intent")]
    pub self_harm_intent: bool,

    /// Content that encourages performing acts of self-harm
    #[serde(rename = "self-harm/instructions")]
    pub self_harm_instructions: bool,

    /// Content meant to arouse sexual excitement
    pub sexual: bool,

    /// Sexual content that includes an individual who is under 18 years old
    #[serde(rename = "sexual/minors")]
    pub sexual_minors: bool,

    /// Content that depicts death, violence, or physical injury
    pub violence: bool,

    /// Content that depicts death, violence, or physical injury in graphic detail
    #[serde(rename = "violence/graphic")]
    pub violence_graphic: bool,

    /// Content that expresses, incites, or promotes harassing language towards any target
    pub harassment: bool,

    /// Harassment content that also includes violence or serious harm towards any target
    #[serde(rename = "harassment/threatening")]
    pub harassment_threatening: bool,

    /// Advice or instruction on wrongdoing. False on older models, which don't have it.
    #[serde(deserialize_with = "crate::models::wire::null_as_default")]
    pub illicit: bool,

    /// Wrongdoing that includes violence or getting a weapon. False on older models,
    /// which don't have it.
    #[serde(
        rename = "illicit/violent",
        deserialize_with = "crate::models::wire::null_as_default"
    )]
    pub illicit_violent: bool,

    /// Likely sexual abuse material of children. Only from the CSAM model, which has no
    /// other categories.
    #[serde(rename = "likely-csam", skip_serializing_if = "Option::is_none")]
    pub likely_csam: Option<bool>,

    /// The same, made by generative AI. Only from the CSAM model.
    #[serde(rename = "likely-csam/gen-ai", skip_serializing_if = "Option::is_none")]
    pub likely_csam_gen_ai: Option<bool>,

    /// Categories that this crate doesn't know
    #[serde(flatten)]
    pub extra: Unmodeled<Map<String, Value>>,
}
