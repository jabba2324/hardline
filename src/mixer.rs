//! Mixes everything there is to hear into two channels. It knows nothing of the game:
//! `sound.rs` tells it what to play, how loud on either side and how far away it
//! sounds. Bevy's own way to play sounds doesn't keep many at once from being too
//! loud together, and leaves a gap where a loop begins again.

use bevy::audio::{ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;
use lewton::inside_ogg::OggStreamReader;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const RATE: u32 = 44_100;
/// Samples that are made in one go.
const BLOCK: usize = 256;
/// More voices than this can't be told apart.
const MOST: usize = 72;
/// The sum never gets louder than this.
const CEILING: f32 = 0.92;

/// One channel at `RATE`.
pub type Clip = Arc<[i16]>;

/// How something is to sound: how loud left and right, how fast, and up to which
/// pitch it is heard. What is far away loses its treble first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone {
    pub left: f32,
    pub right: f32,
    pub speed: f32,
    pub treble: f32,
}

#[derive(Clone)]
pub enum Say {
    /// Play this once, so many seconds from now.
    Once(Clip, Tone, f32),
    /// Have this loop go on, like that from now on. With no loudness it ends.
    Steady(usize, Clip, Tone),
    /// What somebody says. Whoever spoke in the same place before breaks off.
    Line(usize, Clip, Tone),
    /// Fade everything out.
    Hush,
}

struct Voice {
    clip: Clip,
    /// The number of a loop.
    steady: Option<usize>,
    /// The place of a speaker.
    speaker: Option<usize>,
    at: f64,
    now: Tone,
    goal: Tone,
    /// What the filter remembers.
    held: [f32; 2],
    /// Samples until it begins.
    wait: usize,
    ending: bool,
}

impl Voice {
    /// Add the next block of it. False once it is over.
    fn add_to(&mut self, out: &mut [[f32; 2]; BLOCK]) -> bool {
        if self.wait >= BLOCK {
            self.wait -= BLOCK;
            return true;
        }
        let from = std::mem::take(&mut self.wait);
        // Everything glides to where it should be, as steps would click.
        let was = self.now;
        let ease = if self.steady.is_some() { 0.045 } else { 0.12 };
        for (now, goal) in [
            (&mut self.now.left, self.goal.left),
            (&mut self.now.right, self.goal.right),
            (&mut self.now.speed, self.goal.speed),
            (&mut self.now.treble, self.goal.treble),
        ] {
            *now += (goal - *now) * ease;
        }
        let open = 1.0 - (-std::f32::consts::TAU * self.now.treble / RATE as f32).exp();
        let long = self.clip.len();
        for (i, frame) in out.iter_mut().enumerate().skip(from) {
            let n = self.at as usize;
            let next = if n + 1 < long { self.clip[n + 1] } else if self.steady.is_some() { self.clip[0] } else { 0 };
            let part = self.at.fract() as f32;
            let x = (self.clip[n] as f32 * (1.0 - part) + next as f32 * part) / 32768.0;
            self.held[0] += (x - self.held[0]) * open;
            self.held[1] += (self.held[0] - self.held[1]) * open;
            let k = i as f32 / BLOCK as f32;
            frame[0] += self.held[1] * (was.left + (self.now.left - was.left) * k);
            frame[1] += self.held[1] * (was.right + (self.now.right - was.right) * k);
            self.at += self.now.speed as f64;
            if self.at >= long as f64 {
                if self.steady.is_none() {
                    return false;
                }
                self.at %= long as f64;
            }
        }
        // Whatever is fading out is over once nobody can hear it.
        self.goal.left + self.goal.right > 0.0 || self.now.left + self.now.right > 1e-3
    }
}

type Inbox = Arc<Mutex<Vec<Say>>>;

/// By how much everything is turned down, as the bits of an `f32`.
#[derive(Clone)]
struct Level(Arc<AtomicU32>);

impl Default for Level {
    fn default() -> Self {
        Level(Arc::new(1f32.to_bits().into()))
    }
}

/// What to say to the mixer. This is also what Bevy plays, for ever.
#[derive(Asset, TypePath, Clone, Default)]
pub struct Desk(Inbox, Level);

impl Desk {
    /// How loud all of it is to be, at once.
    pub fn level(&self, loud: f32) {
        self.1.0.store(loud.to_bits(), Ordering::Relaxed);
    }

    pub fn say(&self, what: impl IntoIterator<Item = Say>) {
        let mut inbox = self.0.lock().unwrap();
        // Without a sound card nobody ever takes anything out.
        if inbox.len() > 600 {
            inbox.clear();
        }
        inbox.extend(what);
    }
}

impl Decodable for Desk {
    type Decoder = Mixer;

    fn decoder(&self) -> Mixer {
        Mixer::new(self)
    }
}

pub struct Mixer {
    inbox: Inbox,
    level: Level,
    loud: f32,
    voices: Vec<Voice>,
    /// The block that is being played, and the one after it.
    out: [[f32; 2]; BLOCK],
    next: [[f32; 2]; BLOCK],
    at: usize,
    /// By how much all of it is turned down now.
    gain: f32,
}

impl Mixer {
    pub fn new(desk: &Desk) -> Self {
        Mixer { inbox: desk.0.clone(), level: desk.1.clone(), loud: f32::from_bits(desk.1.0.load(Ordering::Relaxed)), voices: vec![], out: [[0.0; 2]; BLOCK], next: [[0.0; 2]; BLOCK], at: BLOCK * 2, gain: 1.0 }
    }

    fn hear(&mut self, what: Say) {
        match what {
            Say::Once(clip, tone, wait) => {
                if self.voices.len() < MOST && !clip.is_empty() {
                    self.voices.push(Voice { clip, steady: None, speaker: None, at: 0.0, now: tone, goal: tone, held: [0.0; 2], wait: (wait.max(0.0) * RATE as f32) as usize, ending: false });
                }
            }
            Say::Steady(which, clip, tone) => {
                if let Some(v) = self.voices.iter_mut().find(|v| v.steady == Some(which) && !v.ending) {
                    v.goal = tone;
                } else if tone.left + tone.right > 0.0 && !clip.is_empty() {
                    // Not always from the start, or all of them would begin alike.
                    let at = (self.voices.len() * 7919 + which * 104_729) % clip.len();
                    let now = Tone { left: 0.0, right: 0.0, ..tone };
                    self.voices.push(Voice { clip, steady: Some(which), speaker: None, at: at as f64, now, goal: tone, held: [0.0; 2], wait: 0, ending: false });
                }
            }
            Say::Line(place, clip, tone) => {
                for v in self.voices.iter_mut().filter(|v| v.speaker == Some(place)) {
                    (v.goal.left, v.goal.right, v.ending) = (0.0, 0.0, true);
                }
                if !clip.is_empty() {
                    self.voices.push(Voice { clip, steady: None, speaker: Some(place), at: 0.0, now: tone, goal: tone, held: [0.0; 2], wait: 0, ending: false });
                }
            }
            Say::Hush => {
                self.voices.retain(|v| v.wait == 0);
                for v in &mut self.voices {
                    (v.goal.left, v.goal.right, v.ending) = (0.0, 0.0, true);
                }
            }
        }
    }

    /// The next block. It is known one block ahead, so that everything can be turned
    /// down before it gets too loud, and not after.
    fn turn_page(&mut self) {
        let said = std::mem::take(&mut *self.inbox.lock().unwrap());
        said.into_iter().for_each(|s| self.hear(s));
        self.out = self.next;
        self.next = [[0.0; 2]; BLOCK];
        let next = &mut self.next;
        self.voices.retain_mut(|v| v.add_to(next));
        let peak = |b: &[[f32; 2]; BLOCK]| b.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
        let fits = (CEILING / peak(&self.out).max(peak(&self.next)).max(1e-6)).min(1.0);
        // Down at once, up again slowly.
        let gain = fits.min(self.gain * 1.008).min(1.0);
        let level = f32::from_bits(self.level.0.load(Ordering::Relaxed));
        let loud = self.loud + (level - self.loud) * 0.2;
        for (i, frame) in self.out.iter_mut().enumerate() {
            let k = (i + 1) as f32 / BLOCK as f32;
            let g = self.gain + (gain - self.gain) * k;
            let l = self.loud + (loud - self.loud) * k;
            *frame = frame.map(|x| (x * g).clamp(-1.0, 1.0) * l);
        }
        self.loud = if (level - loud).abs() < 1e-3 { level } else { loud };
        self.gain = gain.max(0.02);
        self.at = 0;
    }
}

impl Iterator for Mixer {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.at >= BLOCK * 2 {
            self.turn_page();
        }
        let x = self.out[self.at / 2][self.at % 2];
        self.at += 1;
        Some(x)
    }
}

impl Source for Mixer {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// An OGG file as samples, exactly as many as went into it.
pub fn decode(bytes: &[u8]) -> Result<Clip, String> {
    let mut ogg = OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    if (ogg.ident_hdr.audio_channels, ogg.ident_hdr.audio_sample_rate) != (1, RATE) {
        return Err(format!("has to have one channel and {RATE} samples a second"));
    }
    let mut all = vec![];
    while let Some(packet) = ogg.read_dec_packet_itl().map_err(|e| e.to_string())? {
        all.extend(packet);
    }
    // The last block is padded; how long it really is, the last page says.
    if let Some(at) = bytes.windows(4).rposition(|w| w == b"OggS")
        && let Some(whole) = bytes.get(at + 6..at + 14)
    {
        all.truncate(u64::from_le_bytes(whole.try_into().unwrap()) as usize);
    }
    Ok(all.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVEN: Tone = Tone { left: 0.5, right: 0.5, speed: 1.0, treble: 18_000.0 };

    fn hum(hz: f32, seconds: f32) -> Clip {
        (0..(seconds * RATE as f32) as usize).map(|i| ((i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin() * 30_000.0) as i16).collect()
    }

    fn loudest(m: &mut Mixer, samples: usize) -> f32 {
        m.take(samples).fold(0.0, |a, x| a.max(x.abs()))
    }

    #[test]
    fn plays_once_after_a_while_and_then_no_more() {
        let desk = Desk::default();
        let mut m = Mixer::new(&desk);
        desk.say([Say::Once(hum(440.0, 0.1), EVEN, 0.2)]);
        let second = RATE as usize * 2;
        assert_eq!(loudest(&mut m, second / 10), 0.0);
        assert!(loudest(&mut m, second * 3 / 10) > 0.3);
        assert_eq!(loudest(&mut m, second / 10), 0.0);
        assert!(m.voices.is_empty());
    }

    #[test]
    fn many_at_once_are_not_too_loud() {
        let desk = Desk::default();
        let mut m = Mixer::new(&desk);
        desk.say((0..200).map(|i| Say::Once(hum(90.0 + i as f32, 1.0), EVEN, 0.0)));
        assert!(loudest(&mut m, RATE as usize) <= CEILING + 1e-3);
        assert_eq!(m.voices.len(), MOST);
    }

    #[test]
    fn a_loop_has_no_gap_and_fades_away() {
        let desk = Desk::default();
        let mut m = Mixer::new(&desk);
        // Whole waves, so that the end fits the beginning.
        let clip = hum(440.0, 0.1);
        desk.say([Say::Steady(1, clip.clone(), EVEN)]);
        loudest(&mut m, RATE as usize);
        let heard: Vec<f32> = m.by_ref().step_by(2).take(RATE as usize / 2).collect();
        let step = heard.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f32::max);
        assert!(step < 0.035, "it jumps by {step}");
        // Louder is still the same voice.
        desk.say([Say::Steady(1, clip.clone(), Tone { left: 0.1, right: 0.1, ..EVEN })]);
        loudest(&mut m, RATE as usize);
        assert_eq!(m.voices.len(), 1);
        desk.say([Say::Hush]);
        loudest(&mut m, RATE as usize * 2);
        assert!(m.voices.is_empty());
    }

    #[test]
    fn a_speaker_breaks_off_for_the_next() {
        let desk = Desk::default();
        let mut m = Mixer::new(&desk);
        desk.say([Say::Line(0, hum(440.0, 2.0), EVEN), Say::Line(1, hum(330.0, 2.0), EVEN)]);
        loudest(&mut m, RATE as usize / 2);
        assert_eq!(m.voices.len(), 2);
        desk.say([Say::Line(0, hum(550.0, 0.2), EVEN)]);
        loudest(&mut m, RATE as usize);
        assert_eq!(m.voices.len(), 1, "only the other one still speaks");
    }

    #[test]
    fn far_away_has_less_treble() {
        let desk = Desk::default();
        let mut m = Mixer::new(&desk);
        let mut at = |treble: f32| {
            desk.say([Say::Once(hum(6000.0, 0.2), Tone { treble, ..EVEN }, 0.0)]);
            let x = loudest(&mut m, RATE as usize / 4);
            loudest(&mut m, RATE as usize);
            x
        };
        assert!(at(900.0) < 0.2 * at(18_000.0));
    }
}
