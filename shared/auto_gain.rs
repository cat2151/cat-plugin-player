//! Brings every patch to about the same loudness, and keeps the output off full scale.
//! Why it measures so: ADR 0019 of audio-plugin-keyboard.

/// What the loudest note of a patch is brought to: this RMS, unless a peak would pass `PEAK`.
const RMS: f32 = 0.096;
/// -6 dBFS: a patch of short clicks is held by its peaks, and two containers fit under `CEILING`.
const PEAK: f32 = 0.5;
/// -24 dB and +18 dB.
const LEAST: f32 = 0.063;
const MOST: f32 = 7.94;
/// The time constant of the RMS.
const WINDOW: f32 = 0.05;
/// The time constant of a rise.
const RISE: f32 = 0.05;
/// A fall is over this soon after the start of its block.
const FALL: f32 = 0.001;
/// -60 dBFS: anything below is a plugin's own noise.
const NOISE: f32 = 0.001;
/// A note is not measured as quiet before this.
const ATTACK: f32 = 0.04;
/// The longest a level has to hold to count as reached.
const HOLD: f32 = 0.3;
/// 0.5 dB: less growth than this is none. With 1 dB, a slow attack counts as reached early.
const GROWTH: f32 = 1.059;

/// The gain of one lane.
pub struct AutoGain {
    rate: f32,
    gain: f32,
    /// Mean square of the latest `WINDOW`.
    power: f32,
    /// The gain the loudest sound so far allows; infinite before the patch has sounded.
    allowed: f32,
    /// `allowed` when it last fell by more than `GROWTH`, and the frames since.
    settled: f32,
    steady: usize,
    /// Frames from the latest Note On to that fall.
    grew: usize,
    /// Frames since the latest Note On; `None` before the patch's first.
    note: Option<usize>,
    held: u128,
    /// The most keys held at once, and the hardest velocity, that `allowed` was measured with.
    keys: u32,
    velocity: u32,
}

impl AutoGain {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate as f32,
            gain: 1.0,
            power: 0.0,
            allowed: f32::INFINITY,
            settled: f32::INFINITY,
            steady: 0,
            grew: 0,
            note: None,
            held: 0,
            keys: 0,
            velocity: 0,
        }
    }

    /// Measures anew, for another patch.
    #[allow(dead_code)] // Used by the keyboard, whose lanes outlive a patch.
    pub fn forget(&mut self) {
        *self = Self {
            gain: self.gain,
            held: self.held,
            ..Self::new(self.rate as u32)
        };
    }

    fn frames(&self, seconds: f32) -> usize {
        (self.rate * seconds) as usize
    }

    /// `drums`: the notes are different instruments, whose balance is the kit's own.
    fn hear(&mut self, words: impl Iterator<Item = u32>, drums: bool) {
        let mut on = 0;
        for word in words {
            let (key, value) = (1u128 << (word >> 8 & 0x7f), word & 0x7f);
            // Channels share their keys: one patch plays them all.
            match word >> 20 & 0xf0f {
                0x209 if value > 0 => {
                    self.held |= key;
                    on = on.max(value);
                }
                0x208 | 0x209 => self.held &= !key,
                _ => {}
            }
        }
        if on == 0 {
            return;
        }
        // The last patch's gain would hold down a slow attack until it is reached. What still
        // sounds keeps its gain, which would jump.
        if self.note.is_none() && self.power.sqrt() < NOISE {
            self.gain = 1.0;
        }
        let keys = self.held.count_ones();
        // One note after a chord is brought up again, but not a softer one, and not over the
        // chord's tail, which would be measured in its place.
        let tail = self.power.sqrt() * self.allowed > RMS * 0.1;
        if !drums && keys < self.keys && on >= self.velocity && !tail {
            (self.allowed, self.settled) = (f32::INFINITY, f32::INFINITY);
            (self.keys, self.velocity) = (0, 0);
        }
        self.keys = self.keys.max(keys);
        self.velocity = self.velocity.max(on);
        (self.note, self.steady, self.grew) = (Some(0), 0, 0);
    }

    /// Applies the gain to `samples`, which `words` played.
    pub fn process(
        &mut self,
        samples: &mut [f32],
        channels: usize,
        words: impl Iterator<Item = u32>,
        drums: bool,
    ) {
        self.hear(words, drums);
        let frames = samples.len() / channels;
        if frames == 0 {
            return;
        }
        let (mut peak, mut sum) = (0.0f32, 0.0f32);
        for sample in samples.iter_mut() {
            if !sample.is_finite() {
                *sample = 0.0;
            }
            peak = peak.max(sample.abs());
            sum += *sample * *sample;
        }
        let seconds = frames as f32 / self.rate;
        let power = (sum / samples.len() as f32).min(f32::MAX);
        self.power += (power - self.power) * (1.0 - (-seconds / WINDOW).exp());
        let rms = self.power.sqrt();
        if peak > NOISE {
            self.allowed = self.allowed.min(PEAK / peak).min(RMS / rms);
        }
        if let Some(note) = &mut self.note {
            *note += frames;
            self.steady += frames;
            if self.allowed * GROWTH < self.settled {
                (self.settled, self.grew, self.steady) = (self.allowed, *note, 0);
            }
        }
        let target = self.allowed.clamp(LEAST, MOST);
        // A level that took long to reach has to hold for as long; without the wait a slow
        // attack is flattened.
        let reached = self.held != 0
            && self.allowed.is_finite()
            && peak > NOISE
            && self.note.is_some_and(|note| note >= self.frames(ATTACK))
            && self.steady >= self.grew.min(self.frames(HOLD));
        let (end, ramp) = if target < self.gain {
            (target, self.frames(FALL).clamp(1, frames))
        } else if reached {
            let rise = 1.0 - (-seconds / RISE).exp();
            (self.gain + (target - self.gain) * rise, frames)
        } else {
            (self.gain, frames)
        };
        let step = (end - self.gain) / ramp as f32;
        for (n, frame) in samples.chunks_mut(channels).enumerate() {
            let gain = self.gain + step * (n + 1).min(ramp) as f32;
            for sample in frame {
                *sample *= gain;
            }
        }
        self.gain = end;
    }
}

/// -1 dBFS.
const CEILING: f32 = 0.891;
/// The time constant with which the limiter lets go.
const RELEASE: f32 = 0.2;

/// Holds the sum of everything under `CEILING`. It does not look ahead, which would delay the
/// keys, so the first sample over the ceiling is bent.
pub struct Limiter {
    kept: f32,
    gain: f32,
}

impl Limiter {
    pub fn new(rate: u32) -> Self {
        Self {
            kept: (-1.0 / (RELEASE * rate as f32)).exp(),
            gain: 1.0,
        }
    }

    pub fn process(&mut self, samples: &mut [f32], channels: usize) {
        for frame in samples.chunks_mut(channels) {
            let peak = frame.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
            let released = 1.0 - (1.0 - self.gain) * self.kept;
            self.gain = released.min(CEILING / peak.max(CEILING));
            for sample in frame {
                *sample *= self.gain;
            }
        }
    }
}

#[cfg(test)]
#[path = "auto_gain_tests.rs"]
mod tests;
