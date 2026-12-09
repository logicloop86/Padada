//! Mix-format PCM to the stereo rate the AAC encoder accepts.

#[derive(Clone, Copy)]
pub(super) enum SampleKind {
    Pcm16,
    Float32,
}

#[derive(Clone, Copy)]
pub(super) struct SourceFormat {
    pub(super) kind: SampleKind,
    pub(super) channels: u16,
    pub(super) rate: u32,
    pub(super) block: u16,
}

pub(super) fn decode_frame(raw: &[u8], index: usize, source: &SourceFormat) -> (f32, f32) {
    let start = index * source.block as usize;
    let end = start + source.block as usize;
    if end > raw.len() {
        return (0.0, 0.0);
    }
    let frame = &raw[start..end];
    let channels = source.channels as usize;
    match source.kind {
        SampleKind::Pcm16 => stereo(channels, |channel| {
            let offset = channel * 2;
            if offset + 2 > frame.len() {
                return 0.0;
            }
            i16::from_le_bytes([frame[offset], frame[offset + 1]]) as f32 / 32768.0
        }),
        SampleKind::Float32 => stereo(channels, |channel| {
            let offset = channel * 4;
            if offset + 4 > frame.len() {
                return 0.0;
            }
            let mut buf = [0u8; 4];
            buf.copy_from_slice(&frame[offset..offset + 4]);
            f32::from_le_bytes(buf)
        }),
    }
}

fn stereo(channels: usize, mut sample: impl FnMut(usize) -> f32) -> (f32, f32) {
    if channels == 0 {
        (0.0, 0.0)
    } else if channels == 1 {
        let mono = sample(0);
        (mono, mono)
    } else {
        (sample(0), sample(1))
    }
}

pub(super) fn resample(
    frames: &[(f32, f32)],
    rate_in: u32,
    rate_out: u32,
    phase: &mut f64,
) -> Vec<i16> {
    if frames.is_empty() {
        return Vec::new();
    }
    if rate_in == rate_out {
        *phase = 0.0;
        return frames
            .iter()
            .flat_map(|(left, right)| [to_i16(*left), to_i16(*right)])
            .collect();
    }
    let step = f64::from(rate_in) / f64::from(rate_out);
    let mut pos = *phase;
    let last = frames.len() - 1;
    let mut out = Vec::new();
    while pos < frames.len() as f64 {
        let index = (pos.floor() as usize).min(last);
        let next = (index + 1).min(last);
        let frac = (pos - index as f64) as f32;
        let (left, right) = frames[index];
        let (next_left, next_right) = frames[next];
        out.push(to_i16(left + (next_left - left) * frac));
        out.push(to_i16(right + (next_right - right) * frac));
        pos += step;
    }
    *phase = (pos - frames.len() as f64).max(0.0);
    out
}

fn to_i16(sample: f32) -> i16 {
    let scaled = (sample.clamp(-1.0, 1.0) * 32768.0).round();
    scaled.clamp(-32768.0, 32767.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_stereo_converts_without_resampling() {
        let source = SourceFormat {
            kind: SampleKind::Float32,
            channels: 2,
            rate: 48_000,
            block: 8,
        };
        let mut raw = Vec::new();
        raw.extend(1.0f32.to_le_bytes());
        raw.extend((-1.0f32).to_le_bytes());
        let mut phase = 0.0;
        let decoded = [decode_frame(&raw, 0, &source)];
        let pcm = resample(&decoded, 48_000, 48_000, &mut phase);
        assert_eq!(pcm, vec![32767, -32768]);
    }

    #[test]
    fn mono_pcm_is_duplicated_to_stereo() {
        let source = SourceFormat {
            kind: SampleKind::Pcm16,
            channels: 1,
            rate: 48_000,
            block: 2,
        };
        let raw = 16_384i16.to_le_bytes();
        let frame = decode_frame(&raw, 0, &source);
        assert!((frame.0 - 0.5).abs() < 0.01);
        assert_eq!(frame.0, frame.1);
    }

    #[test]
    fn double_rate_keeps_half_the_frames() {
        let frames = [(1.0, 1.0), (0.0, 0.0), (1.0, 1.0), (0.0, 0.0)];
        let mut phase = 0.0;
        let pcm = resample(&frames, 96_000, 48_000, &mut phase);
        assert_eq!(pcm, vec![32767, 32767, 32767, 32767]);
        let mut carried = 1.0;
        let next = resample(&[(0.0, 0.0), (1.0, -1.0)], 96_000, 48_000, &mut carried);
        assert_eq!(next, vec![32767, -32768]);
    }
}
