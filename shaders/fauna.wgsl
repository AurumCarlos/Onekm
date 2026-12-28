// Small animals. There is no simulation: every creature is a function of its cell and
// of time, so the same place always has the same inhabitants.
struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) uv: vec4f,
    @location(2) @interpolate(flat) id: u32,
}
const BUTTERFLY = 0u; const BEE = 1u; const CRAWLER = 2u; const BIRD = 3u;
const QUAD = array<vec2f, 6>(vec2f(0.,0.), vec2f(1.,0.), vec2f(0.,1.), vec2f(0.,1.), vec2f(1.,0.), vec2f(1.,1.));

struct Beast { p: vec3f, on: f32, flap: f32, size: f32 }

fn cell_of(i: u32, side: u32, size: f32) -> vec2i {
    return vec2i(i32(i % side), i32(i / side)) - i32(side / 2u) + vec2i(floor(g.cam.xz / size));
}
// Wandering flight around a point, never quite repeating.
fn wander(t: f32, h: vec4f) -> vec3f {
    return vec3f(sin(t * 0.71 + h.x * 9.0) + 0.45 * sin(t * 2.3 + h.y * 9.0), 0.5 * sin(t * 1.13 + h.z * 9.0) + 0.16 * sin(t * 7.1 + h.w * 9.0), cos(t * 0.63 + h.w * 9.0) + 0.45 * sin(t * 1.9 + h.x * 5.0));
}
fn pose(kind: u32, i: u32, h0: u32, base: vec2f, m: Ground, dt: f32) -> Beast {
    let h = u01x4(h0); let t = g.time + dt + h.y * 400.0;
    let day = (1.0 - g.night) * (1.0 - smoothstep(0.1, 0.3, g.wet));
    var r: Beast;
    if (kind == BUTTERFLY || kind == BEE) {
        let meadow = smoothstep(0.3, 1.5, m.path) * (1.0 - smoothstep(0.35, 0.7, m.canopy)) * (1.0 - m.rock) * step(0.5, m.water);
        let w = wander(t * select(2.6, 0.8, kind == BUTTERFLY), h);
        let p = base + w.xz * select(0.5, 1.4, kind == BUTTERFLY);
        r.p = vec3f(p.x, terrain_h_fast(p) + 0.42 + 0.26 * w.y, p.y);
        r.on = step(u01(hash_u(h0)), select(0.55, 0.62, kind == BUTTERFLY) * meadow * day);
        r.size = select(0.0065, 0.026 + 0.012 * h.w, kind == BUTTERFLY) ;
        r.flap = select(sin(t * 190.0) * 0.7, 0.35 + 0.95 * sin(t * (17.0 + 6.0 * h.x)), kind == BUTTERFLY);
    } else if (kind == CRAWLER) {
        // Walks a slow loop with pauses.
        let s = t * 0.05 * (1.0 + h.x); let q = floor(s) + smoothstep(0.0, 0.7, fract(s));
        let p = base + vec2f(sin(q * 2.1 + h.z * 9.0), cos(q * 1.7 + h.w * 9.0)) * 0.19;
        let sp = p; r.p = vec3f(p.x, terrain_hg(p).x + ground_relief(sp, m, 0.03).x, p.y);
        r.on = step(h.x, 0.42) * step(0.3, m.water) * (1.0 - g.wet);
        r.size = select(select(0.0034, 0.0042, h.y > 0.62), 0.0085, h.y > 0.80); r.flap = -0.2;
    } else {
        // Swallows skim in loops; every few cells crows sail higher over the woods.
        let crow = h.y > 0.66; let k = f32(i % 8u); let v = select(0.52, 0.17, crow); let a = t * v + k * 1.7;
        let rad = select(16.0, 38.0, crow) * (1.0 + 0.4 * sin(a * 0.37 + k)) ;
        let p = base + vec2f(cos(a), sin(a * 1.02 + 0.3 * sin(a * 0.5))) * rad;
        let gr = select(macro_h(p), terrain_h_fast(p), max(abs(p.x), abs(p.y)) < 499.0);
        r.p = vec3f(p.x, gr + select(17.0, 44.0, crow) + (4.0 + k * 1.2) * sin(a * 0.83 + k * 2.0) + k * 1.3, p.y);
        r.on = step(h.x, 0.62) * (1.0 - g.night) * step(g.wet, 0.7);
        r.size = select(0.095, 0.24, crow);
        let glide = smoothstep(-0.2, 0.5, sin(t * 0.9 + k * 3.0));
        r.flap = mix(0.75 * sin(t * select(26.0, 11.0, crow) + k), 0.10, glide);
    }
    return r;
}

// A leaf on its way down, in cells of two metres. Most cells are empty most of the time.
fn falling(vi: u32, i: u32) -> VOut {
    var o: VOut; o.pos = vec4f(0.0, 0.0, -1.0, 1.0); if (vi >= 6u) { return o; }
    let cell = cell_of(i, 24u, 2.0); let h1 = u01x4(hash2(cell, g.seed ^ 4001u));
    let turn = g.time / (9.0 + 7.0 * h1.x) + h1.y * 9.0; let run = floor(turn); let f = fract(turn);
    let h0 = hash_u(hash2(cell, g.seed ^ 4002u) ^ (u32(run) * 7919u)); let h = u01x4(h0); let k = u01x4(hash_u(h0 ^ 9u));
    let base = (vec2f(cell) + h.xy) * 2.0; if (max(abs(base.x), abs(base.y)) > 495.0) { return o; }
    let m = ground_at(base); if (h.z > (0.10 + 0.14 * g.wind) * smoothstep(0.15, 0.6, m.canopy)) { return o; }
    // Side-slipping swings, wider for the broad leaves.
    let t = g.time; let sw = 2.0 + 1.4 * k.x; let top = 7.5; let y = top * (1.0 - f);
    let c = vec3f(base.x + 0.22 * sin(t * sw + k.y * 6.0) + 0.9 * g.wind * f, terrain_h_fast(base) + y + 0.05 * sin(t * sw * 2.0) , base.y + 0.18 * cos(t * sw * 0.8 + k.z * 6.0) + 0.4 * g.wind * f);
    var sp = array<u32, 4>(0u, 3u, 1u, 4u)[u32(k.w * 3.99)]; if (m.lime > 0.5) { sp = select(2u, 8u, k.w > 0.5); }
    let form = W_LEAF[sp]; let l = form.x * (0.7 + 0.5 * k.x); let a = k.z * 6.283 + t * (0.8 + k.y); let tilt = 0.9 * sin(t * sw + k.y * 6.0 + 1.2);
    let ax = normalize(vec3f(cos(a), 0.45 * cos(t * sw * 0.7), sin(a))); let sd = normalize(vec3f(-sin(a), tilt, cos(a)) - ax * dot(vec3f(-sin(a), tilt, cos(a)), ax)); let q = QUAD[vi];
    let rel = c + ax * (q.y - 0.5) * l + sd * (q.x * 2.0 - 1.0) * l * form.y * 0.5 - g.cam;
    o.pos = view.vp * vec4f(rel, 1.0); o.n = cross(ax, sd); o.uv = vec4f(q.x * 2.0 - 1.0, q.y, 0.5, l);
    o.id = (K_LEAF << 28u) | (sp << 20u) | ((36u + (h0 & 27u)) << 14u) | (h0 & 0x3fffu);
    return o;
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {
    var o: VOut; o.pos = vec4f(0.0, 0.0, -1.0, 1.0);
    var kind = BUTTERFLY; var i = ii; var cell: vec2i; var cs = 2.2;
    if (ii < 256u) { cell = cell_of(i, 16u, cs); }
    else if (ii < 512u) { kind = BEE; i = ii - 256u; cs = 1.3; cell = cell_of(i, 16u, cs); }
    else if (ii < 1088u) { kind = CRAWLER; i = ii - 512u; cs = 0.42; cell = cell_of(i, 24u, cs); }
    else if (ii >= 1376u) { return falling(vi, ii - 1376u); }
    else { kind = BIRD; i = ii - 1088u; cs = 95.0; cell = cell_of(i / 8u, 6u, cs); }
    let h0 = hash2(cell, g.seed ^ (kind * 977u + 31u)); let h = u01x4(h0);
    let base = (vec2f(cell) + 0.2 + 0.6 * u01x2(hash_u(h0 ^ 5u))) * cs;
    if (kind != BIRD && max(abs(base.x), abs(base.y)) > 495.0) { return o; }
    // Empty cells leave before any terrain is sampled.
    if (kind == CRAWLER && h.x > 0.42) { return o; }
    var m: Ground; if (kind != BIRD) { m = ground_at(base); }
    let a = pose(kind, i, h0, base, m, 0.0); if (a.on < 0.5) { return o; }
    if (size_px(a.size, a.p - g.cam) < 0.35) { return o; }
    let b = pose(kind, i, h0, base, m, 0.06);
    var f = b.p - a.p; if (dot(f, f) < 1e-9) { f = vec3f(cos(h.z * 6.3), 0.0, sin(h.z * 6.3)); }
    f = normalize(f * vec3f(1.0, select(0.5, 1.0, kind == CRAWLER), 1.0)); let sd = normalize(cross(f, vec3f(0.0, 1.0, 0.0))); let up = cross(sd, f);
    var p = vec3f(0.0); var n = up; var uv = vec4f(0.0);
    if (vi < 144u) {
        // Body: a turned spindle, 6 around and 4 along.
        let q = vi / 6u; let c = QUAD[vi % 6u]; let t = (f32(q / 6u) + c.y) / 4.0; let ph = (f32(q % 6u) + c.x) / 6.0 * 2.0 * PI;
        var fat = 0.16; var len = 0.95;
        if (kind == BEE) { fat = 0.52; len = 1.5; } else if (kind == CRAWLER) { fat = select(0.30, 0.72, h.y > 0.62); len = select(1.7, 1.25, h.y > 0.62); } else if (kind == BIRD) { fat = 0.24; len = 1.5; }
        var r = sin(PI * pow(t, 0.85)) * fat;
        // Ants are pinched twice; birds taper to a tail.
        if (kind == CRAWLER && h.y <= 0.62) { r *= 0.35 + 0.65 * abs(cos(t * 3.0 * PI * 0.98 + 0.3)); }
        if (kind == BIRD) { r *= mix(0.45, 1.25, smoothstep(0.1, 0.6, t)); }
        let rd = sd * cos(ph) + up * sin(ph) * select(1.0, 0.75, kind == CRAWLER);
        p = f * (t - 0.5) * len + rd * r + up * select(0.0, 0.34, kind == CRAWLER); n = rd; uv = vec4f(ph, t, 0.0, a.size);
    } else if (vi < 156u) {
        let s = select(-1.0, 1.0, vi >= 150u); let c = QUAD[(vi - 144u) % 6u];
        if (kind == CRAWLER) { return o; }
        let w = a.flap; let out = sd * s * cos(w) + up * sin(w);
        var span = 1.0; var chord = 1.35; var sweep = 0.05;
        if (kind == BEE) { span = 1.3; chord = 0.55; sweep = -0.3; } else if (kind == BIRD) { span = 1.75; chord = 0.62; sweep = -0.45; }
        p = out * c.x * span + f * ((c.y - 0.5) * chord + sweep * c.x + select(0.0, 0.18, kind == BIRD)) + up * 0.05;
        n = cross(out, f) * s; uv = vec4f(c.x, c.y, 1.0, a.size);
    } else {
        let k = (vi - 156u) / 6u; let c = QUAD[(vi - 156u) % 6u]; if (kind == BUTTERFLY || kind == BEE) { return o; }
        if (kind == BIRD) { // forked tail
            if (k > 1u) { return o; } let s = f32(k) * 2.0 - 1.0;
            p = -f * (0.6 + c.y * 0.75) + sd * s * (0.05 + c.y * 0.22 + (c.x - 0.5) * 0.10 * (1.0 - c.y * 0.6)); uv = vec4f(0.5, 0.3, 2.0, a.size);
        } else { // six legs, two moving sets of three
            let s = select(-1.0, 1.0, k % 2u == 1u); let j = f32(k / 2u) - 1.0; let step_ = 0.16 * sin(g.time * 14.0 + (f32(k % 2u) + j) * PI);
            let out = select(0.75, 1.0, h.y > 0.62); let reach = c.y;
            p = sd * s * (0.15 + reach * out) + f * (j * 0.42 + step_ * reach + (c.x - 0.5) * 0.10) + up * (0.34 * (1.0 - reach) + 0.25 * sin(PI * reach)); uv = vec4f(0.0, 0.0, 3.0, a.size);
        }
    }
    let rel = a.p + p * a.size - g.cam;
    o.pos = view.vp * vec4f(rel, 1.0); o.n = n; o.uv = uv;
    o.id = (K_LEAF << 28u) | ((64u + kind) << 20u) | (h0 & 0xfffffu);
    return o;
}
@fragment fn fs(v: VOut, @builtin(front_facing) ff: bool) -> GOut {
    let sp = (v.id >> 20u) & 0xffu; let kind = sp - 64u;
    if (sp < 64u) { if (leaf_sdf(u32(W_LEAF[sp].z), v.uv.x, v.uv.y, 0.0) > 0.0) { discard; } return gout(select(-v.n, v.n, ff), v.uv, v.id); }
    if (v.uv.z > 0.5 && v.uv.z < 1.5) {
        let x = v.uv.x; let y = v.uv.y; var hole = false;
        if (kind == BUTTERFLY) {
            let fore = length((vec2f(x, y) - vec2f(0.46, 0.70)) / vec2f(0.54, 0.29)); let hind = length((vec2f(x, y) - vec2f(0.34, 0.28)) / vec2f(0.42, 0.29));
            hole = min(fore, hind) > 1.0 + 0.04 * sin(atan2(y - 0.5, x) * 30.0);
        } else if (kind == BEE) { hole = length((vec2f(x, y) - vec2f(0.5, 0.5)) / vec2f(0.5, 0.42)) > 1.0; }
        else { let w = 0.5 * (1.0 - x * x * 0.80) * (0.82 + 0.18 * smoothstep(0.0, 0.4, x)); hole = abs(y - 0.5) > w; }
        if (hole) { discard; }
    }
    return gout(select(-v.n, v.n, ff), v.uv, v.id);
}
