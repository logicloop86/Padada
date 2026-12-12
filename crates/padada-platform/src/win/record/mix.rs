//! Mix system loopback and microphone into one stereo PCM stream.
//!
//! Each source keeps its own timeline. Output advances only as far as every
//! active source has covered, so a late packet is not dropped and an early one
//! does not run ahead of the file clock.

use std::time::Duration;

use anyhow::{ensure, Context, Result};

use super::audio::Loopback;
use super::convert::resample;
use super::video::{pcm_duration, VideoWriter};

const LAG: Duration = Duration::from_millis(200);
const SLACK: Duration = Duration::from_millis(20);

pub(super) struct Mix {
    tracks: Vec<Track>,
    rate: u32,
    cursor: Duration,
    system_audio: bool,
    mic: Option<String>,
}

impl Mix {
    pub(super) fn open(system_audio: bool, mic: Option<&str>) -> Result<Self> {
        ensure!(
            system_audio || mic.is_some(),
            "recording audio was requested without a source"
        );
        let mut tracks = Vec::new();
        if system_audio {
            tracks.push(Track::new(Loopback::open()?));
        }
        if let Some(name) = mic {
            tracks.push(Track::new(Loopback::open_microphone(Some(name))?));
        }
        ensure!(!tracks.is_empty(), "no audio source opened");
        let first = tracks[0].endpoint.rate();
        let rate = if tracks.iter().all(|track| track.endpoint.rate() == first) {
            first
        } else {
            48_000
        };
        Ok(Self {
            tracks,
            rate,
            cursor: Duration::ZERO,
            system_audio,
            mic: mic.map(str::to_owned),
        })
    }

    pub(super) fn rate(&self) -> u32 {
        self.rate
    }

    pub(super) fn drain(
        &mut self,
        writer: &VideoWriter,
        audio_zero: Option<Duration>,
    ) -> Result<()> {
        self.pull(audio_zero)?;
        self.catch_up_lags();
        self.emit(writer)
    }

    /// 恢复时重开采集端点，彻底丢掉暂停期间设备里堆积的音频。
    /// 丢弃当前缓冲的音频包，但不改变 cursor（用于恢复后的短暂静音窗口）。
    pub(super) fn drop_pending(&mut self) -> Result<()> {
        for track in &mut self.tracks {
            while track.endpoint.pull()?.is_some() {}
            track.timeline = Timeline::default();
            track.phase = 0.0;
        }
        Ok(())
    }

    pub(super) fn restart(&mut self) -> Result<()> {
        let cursor = self.cursor;
        let mut next = Mix::open(self.system_audio, self.mic.as_deref())?;
        next.cursor = cursor;
        *self = next;
        Ok(())
    }

    pub(super) fn pad_to(&mut self, writer: &VideoWriter, end: Duration) -> Result<()> {
        self.pull(None)?;
        for track in &mut self.tracks {
            track.timeline.pad_to(self.cursor, end, self.rate);
        }
        self.emit(writer)?;
        let step = pcm_duration((self.rate / 50).max(1) as usize, self.rate);
        while self.cursor + step <= end {
            let frames = (self.rate / 50).max(1) as usize;
            let silence = vec![0i16; frames * 2];
            writer.write_audio(&silence, self.cursor)?;
            self.cursor += pcm_duration(frames, self.rate);
        }
        Ok(())
    }

    fn pull(&mut self, audio_zero: Option<Duration>) -> Result<()> {
        for track in &mut self.tracks {
            while let Some(packet) = track.endpoint.pull()? {
                let at = match (audio_zero, packet.time) {
                    (Some(zero), Some(absolute)) if absolute >= zero => absolute - zero,
                    (Some(_), Some(_)) => continue,
                    _ => track
                        .timeline
                        .end(self.rate)
                        .unwrap_or(self.cursor),
                };
                let pcm = to_rate(&packet.pcm, track.endpoint.rate(), self.rate, &mut track.phase);
                track.timeline.push(&pcm, at, self.cursor, self.rate);
            }
        }
        Ok(())
    }

    fn catch_up_lags(&mut self) {
        let Some(leader) = self
            .tracks
            .iter()
            .filter_map(|track| track.timeline.end(self.rate))
            .max()
        else {
            return;
        };
        if leader <= LAG {
            return;
        }
        let until = leader.saturating_sub(SLACK);
        for track in &mut self.tracks {
            let end = track.timeline.end(self.rate).unwrap_or(self.cursor);
            if leader > end + LAG {
                track.timeline.pad_to(self.cursor, until, self.rate);
            }
        }
    }

    fn emit(&mut self, writer: &VideoWriter) -> Result<()> {
        let frames = self
            .tracks
            .iter()
            .map(|track| track.timeline.available(self.cursor, self.rate))
            .min()
            .unwrap_or(0);
        if frames == 0 {
            return Ok(());
        }
        let mut mixed = Vec::with_capacity(frames * 2);
        for index in 0..frames {
            let at = self.cursor + pcm_duration(index, self.rate);
            let mut left = 0i32;
            let mut right = 0i32;
            for track in &self.tracks {
                let (sample_left, sample_right) = track.timeline.frame_at(at, self.rate);
                left += i32::from(sample_left);
                right += i32::from(sample_right);
            }
            mixed.push(left.clamp(-32768, 32767) as i16);
            mixed.push(right.clamp(-32768, 32767) as i16);
        }
        writer
            .write_audio(&mixed, self.cursor)
            .context("write mixed audio")?;
        self.cursor += pcm_duration(frames, self.rate);
        for track in &mut self.tracks {
            track.timeline.consume_until(self.cursor, self.rate);
        }
        Ok(())
    }
}

struct Track {
    endpoint: Loopback,
    timeline: Timeline,
    phase: f64,
}

impl Track {
    fn new(endpoint: Loopback) -> Self {
        Self {
            endpoint,
            timeline: Timeline::default(),
            phase: 0.0,
        }
    }
}

#[derive(Default)]
struct Timeline {
    samples: Vec<i16>,
    start: Option<Duration>,
}

impl Timeline {
    fn end(&self, rate: u32) -> Option<Duration> {
        self.start
            .map(|start| start + pcm_duration(self.samples.len() / 2, rate))
    }

    fn push(&mut self, pcm: &[i16], at: Duration, cursor: Duration, rate: u32) {
        let pcm = &pcm[..pcm.len() - pcm.len() % 2];
        if pcm.is_empty() {
            return;
        }
        if self.start.is_none() {
            let origin = at.min(cursor);
            self.start = Some(origin);
            self.extend_silence(origin, at, rate);
            self.samples.extend_from_slice(pcm);
            return;
        }
        let end = self.end(rate).unwrap_or(at);
        if at > end {
            self.extend_silence(end, at, rate);
            self.samples.extend_from_slice(pcm);
            return;
        }
        let skip = frames_between(at, end, rate).min(pcm.len() / 2);
        self.samples.extend_from_slice(&pcm[skip * 2..]);
    }

    fn pad_to(&mut self, cursor: Duration, until: Duration, rate: u32) {
        if until <= cursor && self.start.is_none() {
            return;
        }
        if self.start.is_none() {
            self.start = Some(cursor);
        }
        let end = self.end(rate).unwrap_or(cursor);
        if until > end {
            self.extend_silence(end, until, rate);
        }
    }

    fn available(&self, cursor: Duration, rate: u32) -> usize {
        let Some(start) = self.start else {
            return 0;
        };
        if cursor < start {
            return 0;
        }
        let skipped = frames_between(start, cursor, rate);
        self.samples.len() / 2 - skipped.min(self.samples.len() / 2)
    }

    fn frame_at(&self, at: Duration, rate: u32) -> (i16, i16) {
        let Some(start) = self.start else {
            return (0, 0);
        };
        if at < start {
            return (0, 0);
        }
        let index = frames_between(start, at, rate) * 2;
        if index + 1 >= self.samples.len() {
            return (0, 0);
        }
        (self.samples[index], self.samples[index + 1])
    }

    fn consume_until(&mut self, at: Duration, rate: u32) {
        let Some(start) = self.start else {
            self.start = Some(at);
            return;
        };
        if at <= start {
            return;
        }
        let drop = frames_between(start, at, rate).min(self.samples.len() / 2);
        self.samples.drain(..drop * 2);
        self.start = Some(at);
    }

    fn extend_silence(&mut self, from: Duration, to: Duration, rate: u32) {
        let frames = frames_between(from, to, rate);
        self.samples
            .extend(std::iter::repeat(0).take(frames.saturating_mul(2)));
    }
}

fn to_rate(pcm: &[i16], from: u32, to: u32, phase: &mut f64) -> Vec<i16> {
    if from == to || pcm.is_empty() {
        *phase = 0.0;
        return pcm.to_vec();
    }
    let frames = pcm
        .chunks(2)
        .filter(|chunk| chunk.len() == 2)
        .map(|chunk| (chunk[0] as f32 / 32768.0, chunk[1] as f32 / 32768.0))
        .collect::<Vec<_>>();
    resample(&frames, from, to, phase)
}

fn frames_between(start: Duration, end: Duration, rate: u32) -> usize {
    if end <= start || rate == 0 {
        return 0;
    }
    let nanos = (end - start).as_nanos();
    (nanos * u128::from(rate) / 1_000_000_000) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "opens the default playback device and microphone together"]
    fn system_and_microphone_open_together() -> Result<()> {
        let mix = Mix::open(true, Some(""))?;
        ensure!(mix.rate() == 44_100 || mix.rate() == 48_000);
        ensure!(mix.tracks.len() == 2);
        Ok(())
    }

    #[test]
    fn two_tracks_add_and_clamp() {
        let mut left = Timeline::default();
        let mut right = Timeline::default();
        let rate = 48_000;
        left.push(&[30_000, 0], Duration::ZERO, Duration::ZERO, rate);
        right.push(&[30_000, -30_000], Duration::ZERO, Duration::ZERO, rate);
        assert_eq!(left.frame_at(Duration::ZERO, rate), (30_000, 0));
        let (a, b) = right.frame_at(Duration::ZERO, rate);
        let mixed_left = (i32::from(left.frame_at(Duration::ZERO, rate).0) + i32::from(a))
            .clamp(-32768, 32767) as i16;
        let mixed_right = (i32::from(left.frame_at(Duration::ZERO, rate).1) + i32::from(b))
            .clamp(-32768, 32767) as i16;
        assert_eq!(mixed_left, 32767);
        assert_eq!(mixed_right, -30_000);
    }

    #[test]
    fn late_packet_keeps_the_gap_as_silence() {
        let mut timeline = Timeline::default();
        let rate = 48_000;
        timeline.push(
            &[5, 6],
            Duration::from_millis(20),
            Duration::ZERO,
            rate,
        );
        assert_eq!(timeline.available(Duration::ZERO, rate), 961);
        assert_eq!(timeline.frame_at(Duration::ZERO, rate), (0, 0));
        assert_eq!(
            timeline.frame_at(Duration::from_millis(20), rate),
            (5, 6)
        );
    }
}
