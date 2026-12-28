//! Every sound is computed: filtered noise for wind, water, rain and fire, swept
//! sines for birds and crickets, short bursts for steps.

use crate::util::{Rng, sat, smooth};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

/// What the listener hears, written by the main loop a few times per second.
#[derive(Clone, Copy, Default, Debug)]
pub struct Scene {
    pub wind: f32,
    /// 0 far from the river, 1 on its bank.
    pub water: f32,
    pub rain: f32,
    /// 0 by day, 1 at night.
    pub night: f32,
    pub canopy: f32,
    pub meadow: f32,
    pub indoor: f32,
    pub fire: f32,
    /// Closeness of the flock, of the herd and of the hamlet, 0 to 1.
    pub sheep: f32,
    pub cows: f32,
    pub hamlet: f32,
    /// Counts steps, so that each one is heard once.
    pub steps: u32,
    /// 0 grass, 1 gravel, 2 stone, 3 wood, 4 dead leaves, 5 mud.
    pub floor: u32,
}

/// Two-pole state variable filter; returns (low, band).
#[derive(Default)]
struct Svf {
    low: f32,
    band: f32,
}
impl Svf {
    fn run(&mut self, x: f32, hz: f32, q: f32, sr: f32) -> (f32, f32) {
        let f = 2.0 * (std::f32::consts::PI * (hz / sr).min(0.16)).sin();
        self.low += f * self.band;
        let high = x - self.low - self.band / q;
        self.band += f * high;
        (self.low, self.band)
    }
}

struct Song {
    at: f32,
    left: u32,
    note: f32,
    phase: f32,
    base: f32,
    kind: usize,
    pan: f32,
    vol: f32,
    sweep: f32,
}

/// Sounds that carry a place with them: each kind has its own clock.
/// 0 jay, 1 woodpecker, 2 acorn or chestnut dropping, 3 sheep bell, 4 cow bell, 5 bleat, 6 low, 7 church bell.
const CALLS: usize = 8;
#[derive(Default, Clone, Copy)]
struct Call {
    at: f32,
    /// Seconds since it began; above `len` it is silent.
    x: f32,
    len: f32,
    hz: f32,
    pan: f32,
    vol: f32,
    phase: f32,
    low: f32,
}

pub struct Synth {
    sr: f32,
    rng: Rng,
    t: f32,
    s: Scene,
    wind: [Svf; 2],
    leaves: Svf,
    river: [Svf; 3],
    drops: Svf,
    fire: Svf,
    muffle: [Svf; 2],
    step: Svf,
    crackle: f32,
    songs: Vec<Song>,
    calls: Vec<Call>,
    ring: [f32; 3],
    crunch: f32,
    steps: u32,
    foot: f32,
    seen: bool,
}

impl Synth {
    pub fn new(sr: f32) -> Self {
        let mut rng = Rng::new(9, 1);
        let songs = (0..5)
            .map(|k| Song {
                at: rng.range(0.5, 6.0),
                left: 0,
                note: 1.0,
                phase: 0.0,
                base: 3000.0,
                kind: k % 4,
                pan: rng.f(),
                vol: rng.range(0.3, 1.0),
                sweep: 0.0,
            })
            .collect();
        Synth {
            sr,
            rng,
            t: 0.0,
            s: Scene::default(),
            wind: Default::default(),
            leaves: Svf::default(),
            river: Default::default(),
            drops: Svf::default(),
            fire: Svf::default(),
            muffle: Default::default(),
            step: Svf::default(),
            crackle: 0.0,
            songs,
            calls: (0..CALLS).map(|k| Call { at: 2.0 + 3.1 * k as f32, ..Default::default() }).collect(),
            ring: [0.0; 3],
            crunch: 0.0,
            steps: 0,
            foot: 1.0,
            seen: false,
        }
    }

    pub fn sample(&mut self, to: &Scene) -> [f32; 2] {
        let sr = self.sr;
        self.t += 1.0 / sr;
        let t = self.t;
        // Glide toward the target scene.
        let k = 2.0 / sr;
        macro_rules! glide { ($($f:ident)*) => { $( self.s.$f += (to.$f - self.s.$f) * k; )* } }
        glide!(wind water rain night canopy meadow indoor fire sheep cows hamlet);
        if !self.seen {
            (self.s, self.steps, self.seen) = (*to, to.steps, true);
        }
        let s = self.s;
        let n = self.rng.signed();
        let m = self.rng.signed();

        let gust = 0.55 + 0.30 * (t * 0.31).sin() + 0.15 * (t * 0.83 + 1.0).sin();
        let w = s.wind * gust;
        let a = self.wind[0].run(n, 160.0 + 420.0 * w, 1.1, sr).0;
        let b = self.wind[1].run(m, 210.0 + 380.0 * w, 1.1, sr).0;
        let rustle = self.leaves.run(n, 3400.0, 0.8, sr).1 * s.canopy * w * w * 0.10;
        let mut l = a * w * 0.16 + rustle;
        let mut r = b * w * 0.16 + rustle * 0.8;

        // Running water: a low body and two bubbling bands that wander.
        let body = self.river[0].run(n, 420.0, 0.7, sr).0 * 0.20;
        let b1 = self.river[1].run(m, 900.0 + 260.0 * (t * 3.7).sin() * (t * 2.3).cos(), 3.5, sr).1 * 0.07;
        let b2 = self.river[2].run(n, 1700.0 + 500.0 * (t * 5.9).sin() * (t * 4.1).cos(), 4.0, sr).1 * 0.05;
        l += (body + b1) * s.water;
        r += (body + b2) * s.water;

        let rain = self.drops.run(m, 5200.0, 0.6, sr).1 * s.rain * 0.10;
        let tick = if self.rng.chance(40.0 * s.rain / sr) { self.rng.signed() * 0.10 } else { 0.0 };
        l += rain + tick;
        r += rain - tick * 0.5;

        for q in &mut self.songs {
            q.at -= 1.0 / sr;
            if q.at < 0.0 && q.left == 0 {
                q.left = [6, 14, 3, 9][q.kind];
                q.base = self.rng.range(2300.0, 4300.0) * [1.0, 1.25, 0.75, 1.1][q.kind];
                q.pan = self.rng.f();
                q.vol = self.rng.range(0.25, 1.0);
                q.note = 0.0;
            }
            if q.left > 0 {
                let len = [0.16, 0.055, 0.30, 0.09][q.kind];
                let gap = [0.10, 0.035, 0.16, 0.05][q.kind];
                q.note += 1.0 / sr;
                let x = q.note / len;
                if x < 1.0 {
                    let bend =
                        [1.0 + 0.25 * (x * 3.1).sin(), 1.18 - 0.36 * x, 1.0 + 0.05 * (x * 40.0).sin(), 0.9 + 0.3 * x]
                            [q.kind];
                    q.phase = (q.phase + q.base * bend * q.sweep.mul_add(0.2, 1.0) / sr).fract();
                    let env = (x * std::f32::consts::PI).sin().powi(2);
                    let day = (1.0 - s.night) * (1.0 - s.rain) * (0.30 + 0.70 * s.canopy);
                    let v = (q.phase * TAU).sin() * env * q.vol * day * 0.045;
                    l += v * (1.0 - 0.7 * q.pan);
                    r += v * (0.3 + 0.7 * q.pan);
                } else if q.note > len + gap {
                    q.note = 0.0;
                    q.left -= 1;
                    q.sweep = self.rng.signed();
                    if q.left == 0 {
                        q.at = self.rng.range(1.5, 9.0);
                    }
                }
            }
        }
        let calm = (1.0 - s.night) * (1.0 - 0.8 * s.rain);
        for (k, c) in self.calls.iter_mut().enumerate() {
            let there = [s.canopy * calm, s.canopy * calm, s.canopy, s.sheep, s.cows, s.sheep * calm, s.cows * calm, s.hamlet][k];
            c.at -= 1.0 / sr;
            if c.at < 0.0 {
                let q = &mut self.rng;
                let (wait, len, hz) = [
                    (q.range(14.0, 45.0), 0.55, q.range(1500.0, 2100.0)),
                    (q.range(18.0, 60.0), 0.75, q.range(520.0, 900.0)),
                    (q.range(3.0, 14.0), 0.10, q.range(260.0, 900.0)),
                    (q.range(0.25, 1.6), 0.45, q.range(1450.0, 2300.0)),
                    (q.range(0.5, 2.8), 0.9, q.range(410.0, 640.0)),
                    (q.range(5.0, 18.0), 0.85, q.range(290.0, 520.0)),
                    (q.range(18.0, 50.0), 1.9, q.range(95.0, 135.0)),
                    (1.9, 1.8, 392.0),
                ][k];
                *c = Call { at: wait, x: 0.0, len, hz, pan: q.f(), vol: q.range(0.3, 1.0), phase: 0.0, low: 0.0 };
                if k == 7 {
                    // The bell strikes nine, then keeps quiet for a long while.
                    self.ring[0] += 1.0;
                    if self.ring[0] >= 9.0 {
                        self.ring[0] = 0.0;
                        c.at = 240.0;
                    }
                }
            }
            if c.len <= 0.0 || c.x > c.len || there < 0.002 {
                continue;
            }
            c.x += 1.0 / sr;
            let x = c.x / c.len;
            let env = (x * std::f32::consts::PI).sin().max(0.0);
            c.phase = (c.phase + c.hz / sr).fract();
            let p = c.phase * TAU;
            let y = match k {
                // A tearing screech, twice.
                0 => {
                    let two = ((x * 2.0).fract() * std::f32::consts::PI).sin().powf(0.6);
                    c.low += (n - c.low) * 0.45;
                    (c.low * 0.9 + 0.35 * (p + 3.0 * n).sin()) * (0.6 + 0.4 * (c.x * 95.0 * TAU).sin()) * two * 0.055
                }
                // About eighteen strokes on hollow wood, fading.
                1 => {
                    let beat = (c.x * 23.0).fract() / 23.0;
                    ((beat * c.hz * TAU).sin() + 0.5 * (beat * c.hz * 2.7 * TAU).sin()) * (-beat * 210.0).exp() * (1.0 - 0.7 * x) * 0.11
                }
                2 => {
                    c.low += (n - c.low) * (c.hz / 3000.0);
                    c.low * (-c.x * 60.0).exp() * 0.30
                }
                // Small bells are nearly in tune, big ones clank.
                3 => ((c.x * c.hz * TAU).sin() + 0.6 * (c.x * c.hz * 2.41 * TAU).sin()) * (-c.x * 11.0).exp() * 0.030,
                4 => {
                    let h = c.hz * TAU * c.x;
                    ((h).sin() + 0.8 * (h * 1.52).sin() + 0.5 * (h * 2.63).sin() + 0.3 * (h * 3.9).sin()) * (-c.x * 7.0).exp() * 0.045
                }
                5 => {
                    let f = c.hz * (1.0 + 0.045 * (c.x * 9.5 * TAU).sin()) * (1.05 - 0.15 * x);
                    c.low = (c.low + f / sr).fract();
                    let w = c.low * TAU;
                    (w.sin() + 0.7 * (2.0 * w).sin() + 0.6 * (3.0 * w).sin() + 0.3 * (5.0 * w).sin()) * env.powf(0.5) * (0.7 + 0.3 * (c.x * 9.5 * TAU).sin()) * 0.022
                }
                6 => {
                    let f = c.hz * (0.85 + 0.35 * env);
                    c.low = (c.low + f / sr).fract();
                    let w = c.low * TAU;
                    (w.sin() + 0.8 * (2.0 * w).sin() + 0.45 * (3.0 * w).sin() * env + 0.25 * (4.0 * w).sin() * env) * env * 0.045
                }
                _ => {
                    let h = c.hz * TAU * c.x;
                    ((h).sin() + 0.6 * (h * 0.5).sin() + 0.4 * (h * 1.19).sin() + 0.35 * (h * 2.0).sin() + 0.2 * (h * 2.74).sin()) * (-c.x * 2.2).exp() * 0.022 * (1.0 - x)
                }
            };
            let y = y * there * c.vol;
            l += y * (1.0 - 0.7 * c.pan);
            r += y * (0.3 + 0.7 * c.pan);
        }
        // Leaves let go one by one, and rub against others on their way.
        if self.rng.chance(2.2 * s.canopy * (0.3 + w) / sr) {
            self.ring[1] = self.rng.range(0.2, 1.0);
        }
        self.ring[1] *= 1.0 - 55.0 / sr;
        self.ring[2] += (n - self.ring[2]) * 0.6;
        let tickle = (n - self.ring[2]) * self.ring[1] * 0.022;
        l += tickle;
        r += tickle * 0.6;

        // Crickets on warm nights.
        let chirp = ((t * 2.7).fract() * 3.0).min(1.0);
        let c = (t * 4350.0 * TAU % TAU).sin()
            * ((t * 38.0 * TAU).sin().max(0.0))
            * (1.0 - chirp)
            * s.night
            * s.meadow
            * (1.0 - s.rain)
            * 0.020;
        l += c;
        r += c * 0.6;

        // The hearth: soft roar and dry cracks.
        if s.fire > 0.001 {
            if self.rng.chance(7.0 * s.fire / sr) {
                self.crackle = self.rng.range(0.2, 1.0);
            }
            self.crackle *= 1.0 - 420.0 / sr;
            let f = self.fire.run(n, 240.0, 0.8, sr).0 * 0.10 + n * self.crackle * 0.16;
            l += f * s.fire;
            r += f * s.fire;
        }
        // Walls keep the high notes out.
        if s.indoor > 0.01 {
            let f = 0.75 * s.indoor;
            let keep = (self.fire.low * 0.10 + n * self.crackle * 0.16) * s.fire;
            l = l * (1.0 - f) + (self.muffle[0].run(l - keep, 480.0, 0.7, sr).0 * 0.6 + keep) * f;
            r = r * (1.0 - f) + (self.muffle[1].run(r - keep, 480.0, 0.7, sr).0 * 0.6 + keep) * f;
        }

        if to.steps != self.steps {
            self.steps = to.steps;
            self.foot = 0.0;
        }
        if self.foot < 0.35 {
            self.foot += 1.0 / sr;
            let x = self.foot;
            let (hz, q, dur, v) = [
                (900.0, 0.7, 0.12, 0.10),
                (2300.0, 0.9, 0.15, 0.17),
                (620.0, 1.6, 0.06, 0.22),
                (240.0, 3.0, 0.09, 0.34),
                (3100.0, 0.6, 0.30, 0.20),
                (430.0, 1.1, 0.20, 0.20),
            ][to.floor.min(5) as usize];
            // Heel, then toe.
            let e = |t0: f32| if x > t0 { (-(x - t0) / (dur * 0.35)).exp() * sat((x - t0) * 300.0) } else { 0.0 };
            if self.rng.chance(260.0 / sr) {
                self.crunch = self.rng.range(0.15, 1.0);
            }
            self.crunch *= 1.0 - 160.0 / sr;
            let grain = if to.floor == 4 { 0.12 + 1.3 * self.crunch } else if to.floor == 1 { 0.3 + 0.7 * smooth(0.3, 0.9, self.rng.f()) } else { 1.0 };
            let y = self.step.run(n * grain, hz, q, sr).1 * (e(0.0) + 0.55 * e(0.09)) * v;
            l += y;
            r += y;
        }
        [soft(l), soft(r)]
    }
}

fn soft(x: f32) -> f32 {
    (x * 1.6).tanh() * 0.7
}

pub struct Audio {
    #[cfg(feature = "audio")]
    _stream: cpal::Stream,
    scene: Arc<Mutex<Scene>>,
}

impl Audio {
    /// Opens the default output. Any failure just means silence.
    #[cfg(feature = "audio")]
    pub fn open() -> Option<Audio> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let dev = cpal::default_host().default_output_device()?;
        let cfg = dev.default_output_config().ok()?;
        let scene = Arc::new(Mutex::new(Scene::default()));
        let shared = scene.clone();
        let (ch, sr) = (cfg.channels() as usize, cfg.sample_rate() as f32);
        let mut synth = Synth::new(sr);
        let mut now = Scene::default();
        let stream = dev
            .build_output_stream(
                cfg.config(),
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    // Never wait for the main loop here.
                    if let Ok(s) = shared.try_lock() {
                        now = *s;
                    }
                    for f in out.chunks_mut(ch) {
                        let v = synth.sample(&now);
                        for (k, o) in f.iter_mut().enumerate() {
                            *o = v[k & 1];
                        }
                    }
                },
                |e| crate::world::log(&format!("audio: {e}")),
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(Audio { _stream: stream, scene })
    }
    #[cfg(not(feature = "audio"))]
    pub fn open() -> Option<Audio> {
        None
    }

    pub fn set(&self, s: Scene) {
        if let Ok(mut g) = self.scene.lock() {
            *g = s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Peak and RMS of two seconds of a scene.
    fn level(s: Scene) -> (f32, f32) {
        let mut y = Synth::new(48_000.0);
        let v: Vec<f32> = (0..96_000).map(|_| y.sample(&s)[0]).collect();
        assert!(v.iter().all(|x| x.is_finite()));
        (v.iter().fold(0.0, |a, x| a.max(x.abs())), (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt())
    }

    #[test]
    fn scenes_are_audible_and_never_clip() {
        let calm = Scene { wind: 0.4, canopy: 0.6, meadow: 0.4, ..Default::default() };
        let (peak, rms) = level(calm);
        assert!(peak < 0.7 && rms > 1e-4, "{peak} {rms}");
        let farm = Scene { sheep: 1.0, cows: 1.0, hamlet: 1.0, steps: 3, floor: 4, ..calm };
        let (peak, _) = level(farm);
        assert!(peak < 0.7, "{peak}");
        let storm = Scene { wind: 1.0, water: 1.0, rain: 1.0, fire: 1.0, indoor: 0.5, ..calm };
        let (peak, loud) = level(storm);
        assert!(peak < 0.7 && loud > rms * 2.0, "{peak} {loud} {rms}");
    }
}
