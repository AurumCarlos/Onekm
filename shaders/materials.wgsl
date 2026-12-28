// Materials as functions of position. `fp` is the pixel footprint in metres: anything
// smaller than that is left out, which plays the part of mip-mapping.
struct Surf {
    alb: vec3f, rough: f32,
    n: vec3f, metal: f32,
    emit: vec3f, trans: f32,
    occ: f32, spec: f32,
}
struct Cell { d1: f32, d2: f32, h: u32, dir: vec2f }

fn cells(p: vec2f, s: u32, jitter: f32) -> Cell {
    let i = vec2i(floor(p)); let f = fract(p);
    var r = Cell(9.0, 9.0, 0u, vec2f(0.0));
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let o = vec2i(x, y); let h = hash2(i + o, s);
        let q = vec2f(o) + 0.5 + (u01x2(h) - 0.5) * jitter - f;
        let d = dot(q, q);
        if (d < r.d1) { r.d2 = r.d1; r.d1 = d; r.h = h; r.dir = -q; } else if (d < r.d2) { r.d2 = d; }
    } }
    r.d1 = sqrt(r.d1); r.d2 = sqrt(r.d2);
    return r;
}
fn vis(f: f32, fp: f32) -> f32 { return 1.0 - smoothstep(0.22, 0.6, f * fp); }

// Sum of 3D octaves with gradient, faded by footprint.
fn fbm3(p: vec3f, f0: f32, amp0: f32, oct: u32, fp: f32, s: u32) -> vec4f {
    var r = vec4f(0.0); var f = f0; var a = amp0;
    // Each octave is turned, or the noise lattice shows as a weave on flat walls.
    var q = TURN * p; var back = transpose(TURN);
    for (var i = 0u; i < oct; i++) {
        let w = vis(f, fp); if (w <= 0.0) { break; }
        let n = noise3d(q * f + f32(i) * 7.3, s + i * 31u);
        r += w * a * vec4f(back * n.xyz * f, n.w);
        q = TURN * q; back = back * transpose(TURN); f *= 2.17; a *= 0.5;
    }
    return r;
}
fn bump(n: vec3f, gr: vec3f) -> vec3f { return normalize(n - (gr - n * dot(gr, n))); }

// Rounded stones packed in a plane: returns colour variation, height and gradient.
struct Pack { tone: f32, h: f32, gr: vec2f, gap: f32, id: u32 }
fn pack_stones(p: vec2f, scale: f32, fp: f32, s: u32) -> Pack {
    let w = vis(1.0 / scale, fp);
    if (w <= 0.0) { return Pack(0.5, 0.0, vec2f(0.0), 0.35, 0u); }
    let q = p / scale; let c = cells(q + 0.18 * vec2f(noise2(q * 1.7, s), noise2(q * 1.7, s + 1u)), s, 0.85);
    let e = c.d2 - c.d1;
    let gap = 1.0 - smoothstep(0.02, 0.16, e);
    let dome = smoothstep(0.0, 0.5, e);
    return Pack(mix(0.5, u01(hash_u(c.h)), w), dome * scale * 0.4 * w, c.dir * (1.0 - dome) * 1.1 * w, mix(0.35, gap, w), c.h);
}

// Sand and mineral grains, one to four millimetres: x tone, y dark or bright inclusions, zw unused.
struct Grit { tone: f32, inc: f32, gr: vec3f }
const TURN = mat3x3f(0.36, 0.48, -0.80, -0.80, 0.60, 0.0, 0.48, 0.64, 0.60);
fn grit(p: vec3f, fp: f32, s: u32) -> Grit {
    var g_ = Grit(0.0, 0.0, vec3f(0.0));
    // Each octave is turned so that the noise lattice never lines up with a wall.
    var q = TURN * p; var f = 130.0; var a = 0.36; var back = transpose(TURN);
    for (var i = 0u; i < 4u; i++) {
        let v = vis(f, fp); if (v <= 0.0) { break; }
        let n = noise3d(q * f + f32(i) * 3.7, s + i);
        g_.tone += a * n.w * v; g_.gr += back * n.xyz * 0.10 * v;
        if (i == 2u) { g_.inc = (smoothstep(0.34, 0.60, n.w) - smoothstep(-0.40, -0.62, n.w)) * v; }
        q = TURN * q; back = back * transpose(TURN); f *= 2.13; a *= 0.92;
    }
    return g_;
}

// Moss likes damp, shade and upward faces. Lichen likes old exposed stone.
fn overgrow(s: ptr<function, Surf>, p: vec3f, ng: vec3f, moist: f32, expo: f32, fp: f32) {
    let north = sat(0.45 - 0.55 * ng.z);
    let n1 = fbm3(p, 2.3, 0.6, 5u, fp, 71u).w;
    let want = moist * 1.15 + 0.45 * north + 0.38 * sat(ng.y) - 0.62;
    let k = smoothstep(0.16, 0.34, want * 0.55 + 0.38 * n1) * expo;
    // Lichen rosettes, three species, a centimetre or two across.
    let pl = select(select(p.xy, p.zy, abs(ng.x) > abs(ng.z)), p.xz, abs(ng.y) > 0.6);
    let lv = vis(28.0, fp);
    if (lv > 0.0 && k < 0.95) {
        let c = cells(pl * 23.0 + 0.5 * vec2f(noise2(pl * 90.0, 3u), noise2(pl * 90.0, 4u)), 401u, 1.0);
        let h = u01x4(c.h);
        let patch_ = smoothstep(0.05, 0.45, noise2(pl * 1.6, 77u) + 0.25 * noise2(pl * 6.0, 78u));
        let r = 0.18 + 0.42 * h.x;
        let on = (1.0 - smoothstep(r * 0.86, r, c.d1)) * step(h.y, 0.40) * patch_ * lv * expo;
        var col = vec3f(0.42, 0.45, 0.36);
        if (h.z > 0.86) { col = vec3f(0.42, 0.29, 0.07); } else if (h.z > 0.45) { col = vec3f(0.47, 0.47, 0.42); } else if (h.z < 0.12) { col = vec3f(0.05, 0.05, 0.045); }
        let rim = smoothstep(r * 0.55, r * 0.95, c.d1);
        col *= 0.75 + 0.45 * rim + 0.25 * noise2(pl * 420.0, 5u) * vis(420.0, fp);
        (*s).alb = mix((*s).alb, col, on * 0.85); (*s).rough = mix((*s).rough, 0.95, on);
    }
    if (k > 0.0) {
        let f = crease3(TURN * p, 210.0, 0.0022, 4u, fp, 73u);
        let tuft = fbm3(p, 34.0, 0.006, 4u, fp, 74u);
        let c = mix(vec3f(0.030, 0.045, 0.010), vec3f(0.095, 0.120, 0.024), sat(0.45 + 90.0 * tuft.w + 330.0 * f.w));
        (*s).alb = mix((*s).alb, c, k); (*s).rough = mix((*s).rough, 1.0, k); (*s).spec = mix((*s).spec, 0.02, k);
        (*s).n = normalize(mix((*s).n, bump(ng, tuft.xyz * 1.2 + f.xyz * TURN * 1.3), k));
        (*s).occ *= mix(1.0, 0.75 + 0.25 * sat(0.5 + 120.0 * tuft.w), k);
    }
}

fn mat_stone(p: vec3f, n: vec3f, seed: u32, base: vec3f, fp: f32) -> Surf {
    let r = u01x4(hash_u(seed));
    let o = p + r.xyz * 37.0;
    let big = fbm3(o, 3.0, 0.5, 3u, fp, 51u);
    let mid = fbm3(o, 19.0, 0.0042, 4u, fp, 52u);
    let fine = fbm3(o, 330.0, 0.00055, 3u, fp, 53u);
    var c = base * (0.72 + 0.5 * r.x) * mix(vec3f(1.05, 0.98, 0.88), vec3f(0.93, 0.98, 1.05), r.y);
    c *= 1.0 + 0.35 * big.w + 28.0 * mid.w;
    // Grains, pits left by the chisel, and rusty veins.
    let gt = grit(o, fp, 54u);
    c *= 1.0 + 0.50 * gt.tone + 0.16 * gt.inc;
    let pv = vis(70.0, fp); let pt = noise3d(TURN * o * 135.0, 58u); let pit = smoothstep(0.40, 0.66, pt.w) * pv;
    c *= 1.0 - 0.22 * pit;
    let vein = smoothstep(0.18, 0.5, noise3d(o * vec3f(4.0, 11.0, 4.0), 59u).w + 0.4 * big.w) * step(0.45, r.w);
    c = mix(c, c * vec3f(1.35, 0.98, 0.62), vein * 0.75);
    // Hairline cracks where two noises cross zero.
    let cr = noise3d(o * 5.5 + 0.35 * noise3d(o * 21.0, 57u).xyz * 0.1, 56u);
    let crack = (1.0 - smoothstep(0.0, 0.0011 + fp, abs(cr.w) / (length(cr.xyz) * 5.5 + 0.4))) * smoothstep(0.1, 0.5, big.w + 0.3) * vis(60.0, fp);
    c *= 1.0 - 0.6 * crack;
    return Surf(c, 0.86 - 0.1 * r.z, bump(n, mid.xyz * 1.5 + fine.xyz + gt.gr + pt.xyz * 0.55 * pit), 0.0, vec3f(0.0), 0.0, (1.0 - 0.5 * crack) * (1.0 - 0.4 * pit), 0.035);
}

// Octaves folded at zero: creases and facets instead of rolling bumps.
fn crease3(p: vec3f, f0: f32, amp0: f32, oct: u32, fp: f32, s: u32) -> vec4f {
    var r = vec4f(0.0); var f = f0; var a = amp0;
    for (var i = 0u; i < oct; i++) {
        let w = vis(f, fp); if (w <= 0.0) { break; }
        let n = noise3d(p * f + f32(i) * 5.1, s + i * 31u); let k = select(-1.0, 1.0, n.w > 0.0);
        r += w * a * vec4f(-k * n.xyz * f, 0.35 - abs(n.w));
        f *= 2.03; a *= 0.48;
    }
    return r;
}
// Living rock: beds, joints and weathering stains.
fn mat_rock(p: vec3f, n: vec3f, fp: f32, moist: f32) -> Surf {
    let fold = 6.0 * noise2(p.xz / 90.0, 61u) + 0.10 * p.x + 0.06 * p.z;
    let warp = noise3d(p * 0.7, 62u);
    let z = p.y + fold + 0.10 * warp.w;
    let bed = noise2(vec2f(z * 1.15, 3.0), 63u);
    let lam = noise2(vec2f(z * 9.0, 9.0), 64u) * vis(9.0, fp);
    var c = mix(vec3f(0.250, 0.232, 0.200), vec3f(0.345, 0.312, 0.255), sat(0.5 + 0.9 * bed));
    c = mix(c, vec3f(0.195, 0.190, 0.180), smoothstep(0.1, 0.6, lam) * 0.55);
    // Facets are flattened along the bedding.
    let q = vec3f(p.x, z * 1.9, p.z);
    let mid = crease3(q, 1.3, 0.13, 7u, fp, 65u);
    let chip = crease3(TURN * q, 47.0, 0.0070, 5u, fp, 69u); let cg = chip.xyz * TURN;
    let grain = fbm3(p, 90.0, 0.0022, 4u, fp, 66u);
    c *= 1.0 + 1.5 * mid.w + 40.0 * grain.w + 20.0 * chip.w;
    // Families of near-parallel joints. Each slab between two joints leans its own way.
    var crack = 0.0; var tilt = vec3f(0.0);
    for (var i = 0u; i < 6u; i++) {
        let d = array<vec3f, 6>(vec3f(0.86, 0.12, 0.49), vec3f(-0.42, 0.18, 0.89), vec3f(0.10, 0.99, 0.08), vec3f(0.70, 0.30, -0.65), vec3f(0.15, 0.90, 0.41), vec3f(-0.75, 0.55, 0.37))[i];
        let sz = array<f32, 6>(1.30, 0.74, 0.30, 0.19, 0.075, 0.042)[i]; let v = vis(0.7 / sz, fp); if (v <= 0.0) { continue; }
        let bend = noise3d(p / sz * 0.31 + f32(i) * 9.0, 67u + i).w; let gone = noise3d(p / sz * 0.42 - f32(i) * 5.0, 73u + i).w;
        let t = dot(vec3f(p.x, z, p.z), d) / sz + 0.55 * bend + (0.012 * noise3d(p * 21.0, 90u).w + 1.6 * chip.w) / sz * 0.35; let k = floor(t); let h = u01x4(hash2(vec2i(i32(k), i32(i)), 79u));
        let e = min(fract(t), 1.0 - fract(t)) * sz; let on = smoothstep(-0.02, 0.22, gone);
        let w = (sz * 0.0055 + 0.0005) * (0.25 + 1.3 * sat(0.5 + noise3d(p * 14.0, 85u + i).w));
        crack = max(crack, on * (1.0 - smoothstep(w * 0.35, w + fp, e)) * min(1.0, w / (fp + w * 0.5)) * v);
        let own = on * v * array<f32, 6>(0.42, 0.40, 0.30, 0.26, 0.20, 0.16)[i];
        tilt += (h.xyz * 2.0 - 1.0) * own; c *= 1.0 + 0.30 * (h.w - 0.5) * own * 2.0;
    }
    let gt = grit(p, fp, 171u); c *= 1.0 + 1.0 * gt.tone; c = mix(c, vec3f(0.075, 0.070, 0.064), sat(-gt.inc) * 0.7); c = mix(c, vec3f(0.56, 0.53, 0.47), sat(gt.inc) * 0.6);
    // Weathering pits, a few millimetres to a centimetre, dark at the bottom.
    let pt = noise3d(TURN * p * 88.0, 172u); let pit = smoothstep(0.34, 0.60, pt.w) * vis(88.0, fp) * smoothstep(-0.2, 0.3, noise3d(p * 3.3, 173u).w); c *= 1.0 - 0.5 * pit;
    c *= 1.0 - 0.46 * crack;
    let streak = smoothstep(0.1, 0.7, noise2(vec2f(p.x + p.z, p.y * 0.06) * 1.7, 68u)) * (1.0 - sat(n.y));
    c = mix(c, c * vec3f(0.42, 0.40, 0.38), streak * (0.35 + 0.5 * moist));
    // Crystals catch the light up close.
    let gv = vis(700.0, fp); if (gv > 0.0) { let k = noise3d(p * 760.0, 70u).w; c *= 1.0 + gv * 0.35 * k; }
    return Surf(c, 0.86, bump(n, mid.xyz * vec3f(1.0, 1.9, 1.0) * 1.05 + cg * 1.3 + grain.xyz * 1.8 + gt.gr * 1.8 + (pt.xyz * TURN) * 0.7 * pit + tilt + vec3f(0.0, lam * 0.22, 0.0)), 0.0, vec3f(0.0), 0.0, sat(1.0 - 0.6 * crack + min((mid.w - 0.02) * 6.0, 0.0)), 0.035);
}

// Wood grain in local coordinates, fibres along y.
fn mat_wood(lp: vec3f, n: vec3f, q: vec4f, axis: u32, seed: u32, base: vec3f, old: f32, fp: f32) -> Surf {
    let r = u01x4(hash_u(seed));
    var p = lp;
    if (axis == 0u) { p = lp.yxz; } else if (axis == 2u) { p = lp.xzy; }
    let pith = (r.xy - 0.5) * 0.5;
    let bend = noise3d(vec3f(p.x * 3.0, p.y * 0.7, p.z * 3.0) + r.xyz * 50.0, 81u);
    let rad = length(p.xz - pith) + 0.012 * bend.w + 0.004 * noise2(vec2f(p.y * 6.0, r.x * 90.0), 82u);
    let ring = rad * 210.0;
    let rv = vis(34.0, fp);
    let late = smoothstep(0.35, 0.95, fract(ring / (2.0 * PI) * 1.0)) * rv + (1.0 - rv) * 0.3;
    // Fibres: noise stretched fifty times along the grain.
    let fp2 = fp; let fv = vis(420.0, fp2);
    let fib = noise3d(vec3f(p.x * 420.0, p.y * 8.0, p.z * 420.0) + r.zxy * 9.0, 83u);
    let fib2 = noise3d(vec3f(p.x * 90.0, p.y * 2.5, p.z * 90.0) + r.xyz * 19.0, 84u); let fv2 = vis(90.0, fp2);
    var c = base * (0.78 + 0.44 * r.z) * mix(1.0, 0.62, late * 0.8);
    c = mix(c, vec3f(dot(c, vec3f(0.33))) * vec3f(1.02, 1.0, 0.95), old * 0.75);
    c *= 1.0 + 0.22 * fib.w * fv + 0.20 * fib2.w * fv2 + 0.18 * bend.w;
    // Drying cracks open along the grain.
    let ck = noise3d(vec3f(p.x * 26.0, p.y * 0.9, p.z * 26.0) + r.yzx * 31.0, 85u);
    let crack = (1.0 - smoothstep(0.0, 0.0010 + fp, abs(ck.w) / (length(ck.xz) * 26.0 + 2.0))) * smoothstep(0.0, 0.5, bend.w + 0.25) * old * vis(60.0, fp);
    c *= 1.0 - 0.75 * crack;
    // Knots.
    let kc = cells(vec2f(p.y * 1.7, atan2(p.z - pith.y, p.x - pith.x) * 0.8) + r.xy * 40.0, seed & 0xffffu, 0.9);
    let knot = (1.0 - smoothstep(0.03, 0.075, kc.d1)) * step(u01(hash_u(kc.h)), 0.30);
    c = mix(c, base * 0.28 * (0.8 + 0.4 * sin(kc.d1 * 260.0) * vis(60.0, fp)), knot);
    var gl = vec3f(fib.x * 420.0, fib.y * 8.0, fib.z * 420.0) * 0.00010 * fv + vec3f(fib2.x * 90.0, 0.0, fib2.z * 90.0) * 0.0006 * fv2 * (0.4 + old);
    gl += vec3f(ck.x, 0.0, ck.z) * 26.0 * 0.004 * crack * sign(ck.w);
    if (axis == 0u) { gl = gl.yxz; } else if (axis == 2u) { gl = gl.xzy; }
    return Surf(c, mix(0.55, 0.85, old), bump(n, quat_rot(q, gl)), 0.0, vec3f(0.0), 0.0, 1.0 - 0.6 * crack, 0.04);
}

fn mat_metal(p: vec3f, n: vec3f, base: vec3f, rust: f32, fp: f32) -> Surf {
    let a = fbm3(p, 30.0, 0.0009, 5u, fp, 91u); let b = fbm3(p, 9.0, 0.6, 5u, fp, 92u);
    let k = smoothstep(0.0, 0.35, b.w + rust - 0.45);
    let rc = mix(vec3f(0.16, 0.055, 0.020), vec3f(0.28, 0.11, 0.035), sat(0.5 + 400.0 * a.w));
    return Surf(mix(base, rc, k), mix(0.42, 0.92, k), bump(n, a.xyz * (1.0 + 2.0 * k)), 1.0 - k, vec3f(0.0), 0.0, 1.0, 0.04);
}
fn mat_cloth(lp: vec3f, n: vec3f, q: vec4f, base: vec3f, fp: f32) -> Surf {
    let f = 620.0; let w = vis(f / 6.28 * 2.0, fp);
    let u = lp * f; let wv = sin(u.x) * sin(u.z) + 0.5 * sin(u.y);
    let fold = fbm3(lp, 6.0, 0.008, 4u, fp, 95u);
    var c = base * (1.0 + 0.25 * wv * w) * (1.0 + 12.0 * fold.w);
    let stripe = step(0.86, fract(lp.x * 7.0)); c = mix(c, c * vec3f(0.55, 0.5, 0.6), stripe * 0.6);
    return Surf(c, 0.95, bump(n, quat_rot(q, fold.xyz + vec3f(cos(u.x), 0.0, cos(u.z)) * 0.22 * w)), 0.0, vec3f(0.0), 0.0, 1.0, 0.03);
}

fn foliage_colour(sp: u32, r: vec4f) -> vec3f {
    var c: vec3f;
    switch sp {
        case 0u: { c = vec3f(0.055, 0.115, 0.018); } case 1u: { c = vec3f(0.060, 0.100, 0.020); }
        case 2u: { c = vec3f(0.095, 0.145, 0.022); } case 3u: { c = vec3f(0.042, 0.088, 0.020); }
        case 4u: { c = vec3f(0.115, 0.150, 0.065); } case 5u: { c = vec3f(0.070, 0.115, 0.030); }
        case 6u: { c = vec3f(0.020, 0.048, 0.017); } case 7u: { c = vec3f(0.036, 0.066, 0.027); }
        default: { c = vec3f(0.070, 0.125, 0.022); }
    }
    // A few leaves have turned already.
    let turn = smoothstep(0.93, 1.0, r.x) * select(1.0, 0.15, sp == 6u || sp == 7u);
    c = mix(c, vec3f(0.30, 0.19, 0.025), turn);
    return c * (0.72 + 0.56 * r.y) * mix(vec3f(1.12, 1.0, 0.8), vec3f(0.9, 1.0, 1.1), r.z);
}
// Midrib and side veins as a height field; returns (height, d/du, d/dv).
fn veins(u: f32, v: f32, fp_uv: f32) -> vec3f {
    let x = abs(u);
    let mid = 1.0 - smoothstep(0.0, 0.05, x);
    let ph = (v - x * 0.42) * 9.0; let t = abs(fract(ph) - 0.5);
    let sd = (1.0 - smoothstep(0.0, 0.09, t)) * (1.0 - smoothstep(0.0, 0.3, fp_uv * 9.0));
    let c = cells(vec2f(x * 14.0, v * 26.0), 7u, 1.0);
    let net = (1.0 - smoothstep(0.0, 0.12, c.d2 - c.d1)) * (1.0 - smoothstep(0.0, 0.35, fp_uv * 26.0));
    return vec3f(max(mid, max(sd * 0.7, net * 0.35)), sign(u) * mid * -1.0, (fract(ph) - 0.5) * sd);
}
