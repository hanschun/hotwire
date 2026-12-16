//! Every sound Hotwire makes, synthesized here from waves and noise: nothing recorded,
//! nothing borrowed. The simulation only names a sound; the hosts' mixers play it.
#![allow(clippy::manual_clamp)] // `f32::clamp` trips the engine's float guard; max/min is the same rule.

use exact_game_audio::{
    Audio, Envelope, Filter, Noise, Oscillator, Samples, SoundId, Source, Wave,
};
use exact_game_core::math::sin_cos;

/// The engine's drone, a voice whose pitch follows the car's speed.
pub const HUM: SoundId = SoundId::named("hotwire.hum");
/// The cruisers' two-tone wail, a voice while the player is wanted.
pub const SIREN: SoundId = SoundId::named("hotwire.siren");
pub const HORN: SoundId = SoundId::named("hotwire.horn");
pub const CRASH: SoundId = SoundId::named("hotwire.crash");
pub const THUD: SoundId = SoundId::named("hotwire.thud");
pub const RING: SoundId = SoundId::named("hotwire.ring");
pub const PICKUP: SoundId = SoundId::named("hotwire.pickup");
pub const PASS: SoundId = SoundId::named("hotwire.pass");
pub const FAIL: SoundId = SoundId::named("hotwire.fail");
pub const BONUS: SoundId = SoundId::named("hotwire.bonus");

const RATE: u32 = 22_050;
const TAU: f32 = core::f32::consts::TAU;

fn envelope(attack: f32, decay: f32, sustain: f32, release: f32) -> Envelope {
    Envelope {
        attack,
        decay,
        sustain,
        release,
    }
}

fn tone(wave: Wave, hz: f32, seconds: f32, envelope: Envelope) -> Source {
    Source::Oscillator(Oscillator {
        wave,
        hz,
        seconds,
        envelope,
    })
}

fn noise(seconds: f32, envelope: Envelope) -> Source {
    Source::Noise(Noise { seconds, envelope })
}

/// A sine at phase `turns` (whole cycles).
fn sine(turns: f32) -> f32 {
    sin_cos(TAU * (turns - turns.floor())).0
}

/// A soft square-ish wave, the first three odd harmonics, at phase `turns`.
fn reed(turns: f32) -> f32 {
    sine(turns) + sine(turns * 3.0) * 0.2 + sine(turns * 5.0) * 0.06
}

fn samples(data: Vec<i16>) -> Source {
    Source::Samples(Samples::mono(RATE, data))
}

/// `seconds` of a sound made one sample at a time from `wave(t, fraction)`, with a click-free
/// start and end.
fn render(seconds: f32, wave: impl Fn(f32, f32) -> f32) -> Vec<i16> {
    let n = (seconds * RATE as f32) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let edge = (t * 400.0).min((seconds - t) * 400.0).min(1.0);
            let v = (wave(t, i as f32 / n as f32) * edge).max(-1.0).min(1.0);
            (v * 30_000.0) as i16
        })
        .collect()
}

/// Notes one after another, each `(hz, seconds)`, plucked and fading.
fn tune(notes: &[(f32, f32)]) -> Source {
    let mut data = Vec::new();
    for &(hz, seconds) in notes {
        data.extend(render(seconds, |t, f| {
            reed(hz * t) * 0.38 * (1.0 - f * 0.8)
        }));
    }
    samples(data)
}

/// The bank both hosts play from.
pub fn bank() -> Audio {
    // Two reedy notes a little under a third apart: a city car's horn.
    let horn = render(0.32, |t, _| (reed(311.0 * t) + reed(392.0 * t)) * 0.3);
    // A bright trill between two pitches, in bursts: the payphone.
    let ring = render(0.7, |t, _| {
        let burst = (t * 10.0).floor() as i32 % 4 != 3;
        let hz = if (t * 40.0).floor() as i32 % 2 == 0 {
            1180.0
        } else {
            1420.0
        };
        if burst {
            sine(hz * t) * 0.32
        } else {
            0.0
        }
    });
    // A quick climb, an octave and a half: the multiplier going up.
    let bonus = render(0.3, |t, f| reed(480.0 * t + 1500.0 * t * f) * 0.3);
    Audio::new()
        .sound(
            "hotwire.hum",
            tone(Wave::Saw, 46.0, 1.0, envelope(0.08, 0.0, 1.0, 0.2)),
        )
        .filter("hotwire.hum", Filter::low_pass(380.0))
        .sound(
            "hotwire.siren",
            tone(Wave::Square, 610.0, 1.0, envelope(0.03, 0.0, 1.0, 0.15)),
        )
        .filter("hotwire.siren", Filter::low_pass(2200.0))
        .sound("hotwire.horn", samples(horn))
        .sound(
            "hotwire.crash",
            noise(0.45, envelope(0.002, 0.34, 0.0, 0.08)),
        )
        .filter("hotwire.crash", Filter::low_pass(1300.0))
        .sound(
            "hotwire.thud",
            noise(0.16, envelope(0.001, 0.12, 0.0, 0.03)),
        )
        .filter("hotwire.thud", Filter::low_pass(320.0))
        .sound("hotwire.ring", samples(ring))
        .sound(
            "hotwire.pickup",
            tone(Wave::Square, 860.0, 0.07, envelope(0.002, 0.05, 0.0, 0.01)),
        )
        .sound(
            "hotwire.pass",
            tune(&[(523.3, 0.09), (659.3, 0.09), (784.0, 0.09), (1046.5, 0.34)]),
        )
        .sound("hotwire.fail", tune(&[(392.0, 0.18), (277.2, 0.42)]))
        .sound("hotwire.bonus", samples(bonus))
}
