//! # Voice Activity Detection
//!
//! Voice activity detection for real-time audio processing.

use crate::Timestamp;
use crate::models::realtime_audio::{
    AudioBuffer, VoiceActivityDetectionConfig, VoiceActivityResult,
};
use std::collections::VecDeque;

/// Buffers without speech whose energy counts as the background
const BACKGROUND_BUFFERS: usize = 100;

/// Voice Activity Detector.
///
/// A buffer holds speech if its energy is over the threshold and over twice the average energy
/// of the recent buffers without speech.
pub struct VoiceActivityDetector {
    /// Voice activity detection configuration
    config: VoiceActivityDetectionConfig,
    /// Energy of the recent buffers without speech
    background: VecDeque<f32>,
    /// How long the audio since the last speech is, in milliseconds
    silence_ms: f64,
    /// Whether speech is currently being detected
    is_speaking: bool,
}

impl VoiceActivityDetector {
    /// Create a new voice activity detector. Each buffer has its own sample rate, so the one here
    /// has no effect.
    #[must_use]
    pub fn new(config: VoiceActivityDetectionConfig, _sample_rate: u32) -> Self {
        Self {
            config,
            background: VecDeque::new(),
            silence_ms: 0.0,
            is_speaking: false,
        }
    }

    /// Process audio buffer and detect voice activity.
    ///
    /// `is_speech` stays true in a pause until it is longer than `silence_duration_ms`. The length
    /// of the audio counts, not the time between the calls.
    pub fn process(&mut self, audio_buffer: &AudioBuffer) -> VoiceActivityResult {
        let energy = audio_buffer.rms_energy();
        let background = if self.background.is_empty() {
            0.0
        } else {
            self.background.iter().sum::<f32>() / self.background.len() as f32
        };
        let limit = self.config.threshold.max(background * 2.0);

        let has_speech = energy > limit;
        // One half at the limit, and 1 from twice the limit on
        let confidence = if has_speech {
            (energy / (limit * 2.0)).min(1.0)
        } else {
            0.0
        };

        if has_speech {
            self.silence_ms = 0.0;
            self.is_speaking = true;
        } else {
            self.background.push_back(energy);
            if self.background.len() > BACKGROUND_BUFFERS {
                self.background.pop_front();
            }
            self.silence_ms = audio_buffer
                .duration_seconds()
                .mul_add(1000.0, self.silence_ms);
            if self.silence_ms > f64::from(self.config.silence_duration_ms) {
                self.is_speaking = false;
            }
        }

        VoiceActivityResult {
            is_speech: self.is_speaking,
            confidence,
            energy,
            timestamp: Timestamp::now(),
        }
    }

    /// Check if currently speaking
    #[must_use]
    pub fn is_speaking(&self) -> bool {
        self.is_speaking
    }
}
