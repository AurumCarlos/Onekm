//! Deterministic random numbers, noise and small maths helpers.
//!
//! Everything that feeds placement data goes through these functions. Transcendental
//! functions come from `libm`, not from the platform, so results do not depend on it.

use glam::Vec2;

pub fn sin(x: f32) -> f32 {
    libm::sinf(x)
}
pub fn cos(x: f32) -> f32 {
    libm::cosf(x)
}
pub fn exp(x: f32) -> f32 {
    libm::expf(x)
}
pub fn ln(x: f32) -> f32 {
    libm::logf(x)
}
pub fn pow(x: f32, y: f32) -> f32 {
    libm::powf(x, y)
}
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn sat(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = sat((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// 64-bit finaliser from SplitMix64.
pub fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Small sequential generator. Each subsystem forks its own from the world seed.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64, stream: u64) -> Self {
        Rng(mix64(seed ^ mix64(stream.wrapping_mul(0xa076_1d64_78bd_642f))))
    }
    pub fn u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (mix64(self.0) >> 32) as u32
    }
    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn signed(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.u32() as u64 * n as u64) >> 32) as usize
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
}

pub fn hash2(seed: u32, x: i32, y: i32) -> u32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}
pub fn hash2f(seed: u32, x: i32, y: i32) -> f32 {
    (hash2(seed, x, y) >> 8) as f32 / 16_777_216.0
}

/// Gradient noise in about [-1, 1].
pub fn noise(seed: u32, x: f32, y: f32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (xi, yi) = (xf as i32, yf as i32);
    let (fx, fy) = (x - xf, y - yf);
    let grad = |ix: i32, iy: i32, dx: f32, dy: f32| {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        const G: [(f32, f32); 8] =
            [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (D, D), (-D, D), (D, -D), (-D, -D)];
        let g = G[(hash2(seed, ix, iy) & 7) as usize];
        g.0 * dx + g.1 * dy
    };
    let q = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (q(fx), q(fy));
    let a = lerp(grad(xi, yi, fx, fy), grad(xi + 1, yi, fx - 1.0, fy), u);
    let b = lerp(grad(xi, yi + 1, fx, fy - 1.0), grad(xi + 1, yi + 1, fx - 1.0, fy - 1.0), u);
    lerp(a, b, v) * 1.5
}

pub fn fbm(seed: u32, mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for i in 0..octaves {
        sum += amp * noise(seed.wrapping_add(i * 131), x, y);
        // Rotate between octaves so lattice directions do not line up.
        (x, y) = (1.6 * x + 1.2 * y, 1.6 * y - 1.2 * x);
        amp *= 0.5;
    }
    sum
}

pub fn ridged(seed: u32, mut x: f32, mut y: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut w) = (0.0, 0.5, 1.0);
    for i in 0..octaves {
        let n = 1.0 - noise(seed.wrapping_add(i * 131), x, y).abs();
        let n = n * n * w;
        w = sat(n * 1.6);
        sum += amp * n;
        (x, y) = (1.6 * x + 1.2 * y, 1.6 * y - 1.2 * x);
        amp *= 0.5;
    }
    sum
}

/// Square scalar field covering `[origin, origin + (n-1)*step]` on both axes.
#[derive(Clone)]
pub struct Grid {
    pub n: usize,
    pub origin: f32,
    pub step: f32,
    pub d: Vec<f32>,
}

impl Grid {
    pub fn new(n: usize, origin: f32, step: f32, v: f32) -> Self {
        Grid { n, origin, step, d: vec![v; n * n] }
    }
    pub fn like(&self, v: f32) -> Self {
        Grid::new(self.n, self.origin, self.step, v)
    }
    pub fn pos(&self, i: usize) -> Vec2 {
        Vec2::new((i % self.n) as f32, (i / self.n) as f32) * self.step + self.origin
    }
    pub fn index(&self, p: Vec2) -> usize {
        let q = ((p - self.origin) / self.step + 0.5).clamp(Vec2::ZERO, Vec2::splat((self.n - 1) as f32));
        q.y as usize * self.n + q.x as usize
    }
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let m = self.n as i32 - 1;
        self.d[(y.clamp(0, m) * self.n as i32 + x.clamp(0, m)) as usize]
    }
    pub fn sample(&self, p: Vec2) -> f32 {
        let q = (p - self.origin) / self.step;
        let f = q.floor();
        let t = q - f;
        let (x, y) = (f.x as i32, f.y as i32);
        lerp(
            lerp(self.at(x, y), self.at(x + 1, y), t.x),
            lerp(self.at(x, y + 1), self.at(x + 1, y + 1), t.x),
            t.y,
        )
    }
    /// Uniform cubic B-spline. The terrain shader uses the same filter.
    pub fn cubic(&self, p: Vec2) -> f32 {
        let q = (p - self.origin) / self.step;
        let f = q.floor();
        let t = q - f;
        let w = |t: f32| {
            let s = 1.0 - t;
            [
                s * s * s / 6.0,
                (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0,
                (3.0 * s * s * s - 6.0 * s * s + 4.0) / 6.0,
                t * t * t / 6.0,
            ]
        };
        let (wx, wy) = (w(t.x), w(t.y));
        let (x, y) = (f.x as i32, f.y as i32);
        let mut sum = 0.0;
        for (j, wyj) in wy.iter().enumerate() {
            for (i, wxi) in wx.iter().enumerate() {
                sum += wxi * wyj * self.at(x + i as i32 - 1, y + j as i32 - 1);
            }
        }
        sum
    }
    pub fn gradient(&self, p: Vec2) -> Vec2 {
        let e = self.step;
        Vec2::new(
            self.cubic(p + Vec2::new(e, 0.0)) - self.cubic(p - Vec2::new(e, 0.0)),
            self.cubic(p + Vec2::new(0.0, e)) - self.cubic(p - Vec2::new(0.0, e)),
        ) / (2.0 * e)
    }
    pub fn slope(&self, p: Vec2) -> f32 {
        self.gradient(p).length()
    }
    /// Separable box blur, clamped at the borders.
    pub fn blur(&mut self, radius: usize, passes: usize) {
        let n = self.n;
        let mut tmp = vec![0.0f32; n * n];
        for _ in 0..passes {
            for axis in 0..2 {
                use rayon::prelude::*;
                let src = &self.d;
                tmp.par_chunks_mut(n).enumerate().for_each(|(y, row)| {
                    // Writes transposed, so two passes restore the layout.
                    let get = |i: i32| {
                        let i = i.clamp(0, n as i32 - 1) as usize;
                        src[i * n + y]
                    };
                    let r = radius as i32;
                    let mut acc: f32 = (-r..=r).map(get).sum();
                    for (x, out) in row.iter_mut().enumerate() {
                        *out = acc / (2 * r + 1) as f32;
                        acc += get(x as i32 + r + 1) - get(x as i32 - r);
                    }
                });
                let _ = axis;
                std::mem::swap(&mut self.d, &mut tmp);
            }
        }
    }
}

/// Distance from `p` to segment `ab`, and the parameter of the closest point.
pub fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = sat((p - a).dot(ab) / ab.length_squared().max(1e-9));
    ((p - (a + ab * t)).length(), t)
}

/// Resample a polyline at a fixed step and round its corners.
pub fn resample(pts: &[Vec2], step: f32, chaikin: usize) -> Vec<Vec2> {
    let mut p = pts.to_vec();
    for _ in 0..chaikin {
        if p.len() < 3 {
            break;
        }
        let mut q = vec![p[0]];
        for w in p.windows(2) {
            q.push(w[0].lerp(w[1], 0.25));
            q.push(w[0].lerp(w[1], 0.75));
        }
        q.push(*p.last().unwrap());
        p = q;
    }
    let mut out = vec![p[0]];
    let mut carry = 0.0;
    for w in p.windows(2) {
        let len = (w[1] - w[0]).length();
        let mut d = step - carry;
        while d <= len {
            out.push(w[0].lerp(w[1], d / len));
            d += step;
        }
        carry = len - (d - step);
    }
    if (*out.last().unwrap() - *p.last().unwrap()).length() > step * 0.3 {
        out.push(*p.last().unwrap());
    }
    out
}
