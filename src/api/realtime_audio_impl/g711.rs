//! G.711, the 8 kHz telephone codec that every WebRTC peer supports

use super::config::RealtimeWebRtcCodec;

/// Sample rate of G.711 in hertz
pub(super) const G711_SAMPLE_RATE: u32 = 8000;

/// Offset that μ-law adds before it looks for the segment
const MU_BIAS: i32 = 0x84;

/// Encode one sample as μ-law
fn encode_mu(sample: i16) -> u8 {
    let sample = i32::from(sample);
    let sign = if sample < 0 { 0x80 } else { 0 };
    let magnitude = sample.abs().min(32_635) + MU_BIAS;
    let exponent = 24 - magnitude.leading_zeros().min(24);
    let mantissa = (magnitude >> (exponent + 3)) & 0x0F;
    !u8::try_from(sign | (i32::try_from(exponent).unwrap_or(7) << 4) | mantissa).unwrap_or(0x7F)
}

/// Decode one μ-law byte
fn decode_mu(byte: u8) -> i16 {
    let byte = i32::from(!byte);
    let magnitude = ((((byte & 0x0F) << 3) + MU_BIAS) << ((byte >> 4) & 7)) - MU_BIAS;
    let sample = if byte & 0x80 == 0 {
        magnitude
    } else {
        -magnitude
    };
    i16::try_from(sample).unwrap_or(0)
}

/// Encode one sample as A-law
fn encode_a(sample: i16) -> u8 {
    let sample = i32::from(sample);
    let sign = if sample < 0 { 0 } else { 0x80 };
    let magnitude = if sample < 0 { !sample } else { sample } >> 4;
    let exponent = 28 - magnitude.max(1).leading_zeros().min(28);
    let coded = if exponent == 0 {
        magnitude
    } else {
        (i32::try_from(exponent).unwrap_or(7) << 4) | ((magnitude >> (exponent - 1)) & 0x0F)
    };
    u8::try_from(sign | coded).unwrap_or(0xFF) ^ 0x55
}

/// Decode one A-law byte
fn decode_a(byte: u8) -> i16 {
    let byte = i32::from(byte ^ 0x55);
    let mantissa = (byte & 0x0F) << 4;
    let magnitude = match (byte >> 4) & 7 {
        0 => mantissa + 8,
        exponent => (mantissa + 0x108) << (exponent - 1),
    };
    let sample = if byte & 0x80 == 0 {
        -magnitude
    } else {
        magnitude
    };
    i16::try_from(sample).unwrap_or(0)
}

/// Encode 8 kHz samples. `None` for a codec that isn't G.711.
pub(super) fn encode(codec: RealtimeWebRtcCodec, samples: &[i16]) -> Option<Vec<u8>> {
    let encode = match codec {
        RealtimeWebRtcCodec::Pcmu => encode_mu,
        RealtimeWebRtcCodec::Pcma => encode_a,
        RealtimeWebRtcCodec::Opus => return None,
    };
    Some(samples.iter().copied().map(encode).collect())
}

/// Decode to 8 kHz samples. `None` for a codec that isn't G.711.
pub(super) fn decode(codec: RealtimeWebRtcCodec, payload: &[u8]) -> Option<Vec<i16>> {
    let decode = match codec {
        RealtimeWebRtcCodec::Pcmu => decode_mu,
        RealtimeWebRtcCodec::Pcma => decode_a,
        RealtimeWebRtcCodec::Opus => return None,
    };
    Some(payload.iter().copied().map(decode).collect())
}

/// Convert to 8 kHz. Each output sample is the mean of the input it covers, which keeps
/// most of what 8 kHz can't represent from folding back into the audible range.
pub(super) fn to_8khz(samples: &[i16], sample_rate: u32) -> Vec<i16> {
    if sample_rate == G711_SAMPLE_RATE || sample_rate == 0 {
        return samples.to_vec();
    }
    let from = sample_rate as usize;
    let to = G711_SAMPLE_RATE as usize;
    (0..samples.len() * to / from)
        .map(|index| {
            let start = index * from / to;
            let end = ((index + 1) * from / to).clamp(start + 1, samples.len());
            let window = &samples[start..end];
            let sum: i64 = window.iter().map(|&sample| i64::from(sample)).sum();
            (sum / window.len() as i64) as i16
        })
        .collect()
}

/// Converts a stream to 8 kHz. Input that doesn't fill an output sample waits for the next
/// chunk, so that a stream loses nothing where it is cut.
#[derive(Default)]
pub(super) struct Downsampler {
    /// Input that isn't converted yet
    rest: Vec<i16>,
    /// Its sample rate
    sample_rate: u32,
}

impl Downsampler {
    /// Convert the next chunk
    pub(super) fn push(&mut self, samples: &[i16], sample_rate: u32) -> Vec<i16> {
        let mut converted = Vec::new();
        if sample_rate != self.sample_rate {
            converted = to_8khz(&std::mem::take(&mut self.rest), self.sample_rate);
            self.sample_rate = sample_rate;
        }
        self.rest.extend_from_slice(samples);
        // The shortest input that makes a whole number of output samples. For an unusual
        // rate that would hold back too much, a fraction of a sample per chunk is dropped.
        let (mut block, mut remainder) = (sample_rate, G711_SAMPLE_RATE);
        while remainder != 0 {
            (block, remainder) = (remainder, block % remainder);
        }
        let block = (sample_rate / block).max(1) as usize;
        let ready = if block > sample_rate as usize / 20 {
            self.rest.len()
        } else {
            self.rest.len() / block * block
        };
        converted.extend(to_8khz(&self.rest[..ready], sample_rate));
        self.rest.drain(..ready);
        converted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_code_words() {
        // G.711 test points: silence, the extremes, and a small value of either sign
        assert_eq!(encode_mu(0), 0xFF);
        assert_eq!(encode_mu(i16::MAX), 0x80);
        assert_eq!(encode_mu(i16::MIN), 0x00);
        assert_eq!(decode_mu(0xFF), 0);
        assert_eq!(decode_mu(0x80), 32_124);
        assert_eq!(decode_mu(0x00), -32_124);
        assert_eq!(encode_a(0), 0xD5);
        assert_eq!(encode_a(i16::MAX), 0xAA);
        assert_eq!(encode_a(i16::MIN), 0x2A);
        assert_eq!(decode_a(0xD5), 8);
        assert_eq!(decode_a(0xAA), 32_256);
        assert_eq!(decode_a(0x2A), -32_256);
    }

    #[test]
    fn every_code_word_survives_a_round_trip() {
        for byte in 0..=u8::MAX {
            // μ-law has a second zero, which is encoded as the first one.
            if byte != 0x7F {
                assert_eq!(encode_mu(decode_mu(byte)), byte);
            }
            assert_eq!(encode_a(decode_a(byte)), byte);
        }
    }

    #[test]
    fn the_error_stays_proportional() {
        for sample in (i16::MIN..=i16::MAX).step_by(7) {
            for decoded in [decode_mu(encode_mu(sample)), decode_a(encode_a(sample))] {
                let error = (i32::from(decoded) - i32::from(sample)).abs();
                assert!(
                    error <= i32::from(sample).abs() / 16 + 16,
                    "{sample} -> {decoded}"
                );
            }
        }
    }

    #[test]
    fn a_stream_loses_nothing_between_chunks() {
        let whole: Vec<i16> = (0..8820).map(|sample| (sample % 1000) as i16).collect();
        for rate in [8000, 11_025, 16_000, 22_050, 24_000, 44_100, 48_000] {
            for size in [1, 7, 512, 1024] {
                let mut downsampler = Downsampler::default();
                let pieces: Vec<i16> = whole
                    .chunks(size)
                    .flat_map(|chunk| downsampler.push(chunk, rate))
                    .collect();
                assert_eq!(
                    pieces,
                    to_8khz(&whole, rate)[..pieces.len()],
                    "{rate}/{size}"
                );
                let waiting = to_8khz(&whole, rate).len() - pieces.len();
                assert!(waiting <= 320, "{rate}/{size}: {waiting} samples wait");
            }
        }
        // A change of the rate converts what is left with the old one, and zero is no rate.
        let mut downsampler = Downsampler::default();
        assert_eq!(downsampler.push(&[4; 5], 24_000), [4]);
        assert_eq!(downsampler.push(&[6; 6], 48_000), [6]);
        assert_eq!(downsampler.push(&[1, 2], 0), [1, 2]);
        assert_eq!(downsampler.push(&[7; 99], 44_101).len(), 17);
    }

    #[test]
    fn downsampling_averages() {
        assert_eq!(to_8khz(&[1, 2, 3, 10, 20, 30], 24_000), [2, 20]);
        assert_eq!(to_8khz(&[5; 480], 24_000), [5; 160]);
        assert_eq!(to_8khz(&[5; 882], 44_100), [5; 160]);
        assert_eq!(to_8khz(&[1, 2], 8000), [1, 2]);
        assert_eq!(to_8khz(&[], 48_000), Vec::<i16>::new());
    }
}
