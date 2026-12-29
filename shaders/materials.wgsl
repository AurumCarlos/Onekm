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
    if (g.quality == 0u) { // one noise instead of forty
        let n = noise3d(p * 5.0, 71u).w; let k = smoothstep(0.10, 0.36, (moist * 1.15 + 0.45 * sat(0.45 - 0.55 * ng.z) + 0.38 * sat(ng.y) - 0.62) * 0.55 + 0.7 * n) * expo;
        (*s).alb = mix((*s).alb, vec3f(0.060, 0.072, 0.018) * (1.0 + n), k); (*s).rough = mix((*s).rough, 1.0, k); return;
    }
    let north = sat(0.45 - 0.55 * ng.z);
    let n1_ = fbm3(p, 2.3, 0.6, 5u, fp, 71u); let n1 = n1_.w;
    let want = moist * 1.15 + 0.45 * north + 0.38 * sat(ng.y) - 0.62;
    // It creeps in by crumbs and cushions, never along a line.
    let cr_ = fbm3(p, 13.0, 0.5, 5u, fp, 75u); let crumb = cr_.w;
    let rg_ = fbm3(p, 48.0, 0.5, 4u, fp, 76u); let rag_ = rg_.w;
    let fr_ = fbm3(p, 170.0, 0.5, 3u, fp, 79u).w; let k = smoothstep(0.26, 0.33, want * 0.55 + 0.38 * n1 + 0.42 * crumb + 0.34 * rag_ + 0.26 * fr_) * expo;
    // Lichen rosettes, three species, a centimetre or two across.
    let pl = select(select(p.xy, p.zy, abs(ng.x) > abs(ng.z)), p.xz, abs(ng.y) > 0.6);
    let lv = vis(28.0, fp);
    if (lv > 0.0 && k < 0.95) {
        let c = cells(pl * 31.0 + 0.6 * vec2f(noise2(pl * 70.0, 3u), noise2(pl * 70.0, 4u)) + 0.30 * vec2f(noise2(pl * 260.0, 6u), noise2(pl * 260.0, 7u)), 401u, 1.0);
        let h = u01x4(c.h);
        let patch_ = smoothstep(0.05, 0.45, noise2(pl * 1.6, 77u) + 0.25 * noise2(pl * 6.0, 78u));
        let r = 0.18 + 0.42 * h.x;
        let grain = noise2(pl * 330.0, 8u) * vis(330.0, fp);
        let on = (1.0 - smoothstep(r * 0.55, r * 1.05, c.d1 + 0.16 * grain)) * step(h.y, 0.34) * patch_ * lv * expo * (0.55 + 0.45 * h.w);
        (*s).n = normalize((*s).n + vec3f(c.dir.x, 0.0, c.dir.y) * 0.25 * on * smoothstep(r * 0.4, r * 0.9, c.d1));
        var col = vec3f(0.30, 0.33, 0.25);
        if (h.z > 0.86) { col = vec3f(0.42, 0.29, 0.07); } else if (h.z > 0.45) { col = vec3f(0.36, 0.36, 0.31); } else if (h.z < 0.12) { col = vec3f(0.05, 0.05, 0.045); }
        let rim = smoothstep(r * 0.55, r * 0.95, c.d1);
        col *= 0.75 + 0.45 * rim + 0.25 * noise2(pl * 420.0, 5u) * vis(420.0, fp);
        (*s).alb = mix((*s).alb, col, on * 0.85); (*s).rough = mix((*s).rough, 0.95, on);
    }
    if (k > 0.0) {
        // Single shoots only within reach of the hand; farther off they would be a salt of dots.
        let f = crease3(TURN * p, 210.0, 0.0022, 4u, fp, 73u) * (1.0 - smoothstep(0.0004, 0.0014, fp));
        let tuft = fbm3(p + 0.03 * n1_.xyz + 0.012 * cr_.xyz, 37.0, 0.0065, 5u, fp * 1.2, 74u);
        // Two or three kinds share a log: a dark one, a golden one, and what has dried on top.
        let kind_ = smoothstep(-0.12, 0.12, noise3d(p * 3.3, 80u).w + 0.35 * crumb);
        var c = mix(mix(vec3f(0.030, 0.042, 0.014), vec3f(0.046, 0.054, 0.015), kind_), mix(vec3f(0.066, 0.086, 0.034), vec3f(0.112, 0.112, 0.036), kind_), sat(0.46 + 42.0 * tuft.w + 120.0 * f.w)); c = mix(c, vec3f(0.128, 0.104, 0.050), 0.45 * sat(crumb * 1.8 - 0.2 + rag_)) * (0.78 + 0.44 * smoothstep(-0.3, 0.4, crumb));
        // Tufts the size of a thumb, each its own green, with dark seams between them.
        let clump = noise3d(p * vec3f(31.0) + 0.05 * cr_.xyz, 82u).w + 0.55 * noise3d(p * 83.0, 83u).w * vis(83.0, fp); let seam = 1.0 - smoothstep(0.0, 0.16, abs(noise3d(p * 19.0 + 0.2 * n1_.xyz, 84u).w));
        c *= (1.0 + 0.75 * clamp(clump, -0.75, 0.9)) * (1.0 - 0.42 * seam * vis(19.0, fp));
        (*s).alb = mix((*s).alb, c, k); (*s).rough = mix((*s).rough, 1.0, k); (*s).spec = mix((*s).spec, 0.02, k);
        // Cushions stand proud of the bark: their rims turn away and shade the crack around them.
        let rim = 4.0 * k * (1.0 - k); let gk = 0.38 * n1_.xyz + 0.42 * cr_.xyz + 0.30 * rg_.xyz;
        (*s).n = normalize(mix((*s).n, bump(ng, tuft.xyz * 1.7 + f.xyz * TURN * 1.2 + 0.012 * gk * (0.35 + rim)), max(k, rim))); (*s).occ *= 1.0 - 0.45 * smoothstep(0.0, 0.25, k) * smoothstep(0.55, 0.25, k);
        (*s).occ *= mix(1.0, 0.62 + 0.38 * sat(0.55 + 50.0 * tuft.w + 60.0 * f.w), k);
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
    var c = mix(vec3f(0.176, 0.166, 0.146), vec3f(0.262, 0.238, 0.196), sat(0.5 + 0.9 * bed));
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
    let streak = smoothstep(0.1, 0.6, noise3d(vec3f(p.x, p.y * 0.08, p.z) * 1.9, 68u).w) * (1.0 - sat(n.y));
    c = mix(c, c * vec3f(0.42, 0.40, 0.38), streak * (0.35 + 0.5 * moist));
    // Crystals catch the light up close.
    let gv = vis(700.0, fp); if (gv > 0.0) { let k = noise3d(p * 760.0, 70u).w; c *= 1.0 + gv * 0.35 * k; }
    return Surf(c, 0.86, bump(n, mid.xyz * vec3f(1.0, 1.9, 1.0) * 1.05 + cg * 1.3 + grain.xyz * 1.8 + gt.gr * 1.8 + (pt.xyz * TURN) * 0.7 * pit + tilt + vec3f(0.0, lam * 0.22, 0.0)), 0.0, vec3f(0.0), 0.0, sat(1.0 - 0.6 * crack + min((mid.w - 0.02) * 6.0, 0.0)), 0.035);
}

// Limestone of a cliff: warm grey, banded by its beds, ochre where it is sheltered, with grey and
// black trails where water runs down.
fn mat_cliff(p: vec3f, n: vec3f, fp: f32, moist: f32) -> Surf {
    let z = p.y + 0.022 * p.x - 0.013 * p.z + 0.05 * noise3d(p * 0.9, 211u).w; let steep = 1.0 - smoothstep(0.35, 0.95, n.y);
    let band = noise2(vec2f(z * 1.6, 5.0), 212u); let lam = noise2(vec2f(z * 13.0, 2.0) + 0.3 * noise2(p.xz * 2.0, 213u), 214u) * vis(13.0, fp);
    var c = mix(vec3f(0.208, 0.180, 0.136), vec3f(0.292, 0.246, 0.176), sat(0.5 + 0.8 * band));
    let a = fbm3(p, 1.7, 0.5, 5u, fp, 215u); c = mix(c, vec3f(0.310, 0.200, 0.100), 0.75 * smoothstep(0.10, 0.50, a.w + 0.40 * sat(-n.y) + 0.10 * band) * steep);
    let q = vec3f(p.x, z * 1.6, p.z); let rel = crease3(q, 3.1, 0.050, 7u, fp, 216u); let kar = crease3(TURN * p, 31.0, 0.0075, 5u, fp, 217u);
    let pt = noise3d(TURN * p * 40.0, 218u); let pit = smoothstep(0.26, 0.55, pt.w) * vis(40.0, fp) * smoothstep(-0.2, 0.3, a.w); let gt = grit(p, fp, 219u);
    c *= (1.0 + 4.0 * rel.w) * (1.0 + 14.0 * kar.w) * (1.0 + 0.30 * gt.tone) * (1.0 - 0.45 * pit) * (1.0 - 0.22 * smoothstep(0.1, 0.6, lam));
    // Grey skin of lichens on what the rain reaches.
    c = mix(c, vec3f(0.128, 0.117, 0.096) * (1.0 + 0.4 * gt.tone), 0.80 * smoothstep(-0.30, 0.35, a.w * 0.8 + noise3d(p * 0.8, 220u).w + 0.18 * n.y));
    // Trails live in space, long and thin along y: they cross joints and facets whichever way these face.
    let run = noise3d(vec3f(p.x * 2.1 + 0.25 * a.w, p.y * 0.16, p.z * 2.1), 221u).w + 0.55 * noise3d(vec3f(p.x * 7.3, p.y * 0.42, p.z * 7.3), 222u).w * vis(7.3, fp);
    c = mix(c, vec3f(0.034, 0.031, 0.027), 0.86 * smoothstep(0.02, 0.42, run + 0.20 * (moist - 0.4)) * steep); c = mix(c, vec3f(0.33, 0.295, 0.23), 0.35 * smoothstep(0.30, 0.65, -run) * steep);
    // Joints, near vertical.
    var crack = 0.0;
    for (var i = 0u; i < 3u; i++) { let sz = array<f32, 3>(1.9, 0.62, 0.21)[i]; let d = array<vec3f, 3>(vec3f(0.80, 0.05, 0.59), vec3f(-0.55, 0.08, 0.83), vec3f(0.95, 0.16, -0.24))[i]; let v = vis(0.7 / sz, fp); if (v <= 0.0) { continue; }
        let x = dot(p, d) / sz + 0.45 * noise3d(p / sz * 0.4 + f32(i) * 7.0, 223u + i).w; let e = min(fract(x), 1.0 - fract(x)) * sz; let w = sz * 0.010 + 0.0008;
        crack = max(crack, smoothstep(0.0, 0.25, noise3d(p / sz * 0.35, 226u + i).w) * (1.0 - smoothstep(w * 0.4, w + fp, e)) * min(1.0, w / (fp + w * 0.5)) * v); }
    c *= (1.0 - 0.72 * crack) * vec3f(1.13, 1.0, 0.78);
    return Surf(c, 0.92, bump(n, rel.xyz * vec3f(1.0, 1.6, 1.0) + kar.xyz * TURN * 1.1 + pt.xyz * TURN * 0.5 * pit + gt.gr + vec3f(0.0, lam * 0.18, 0.0)), 0.0, vec3f(0.0), 0.0, sat(1.0 - 0.7 * crack + min(rel.w * 5.0, 0.0)), 0.035);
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

// Bark. `turn` runs once around the limb, `y` along it. Ridges are counted around the limb, so
// they stay vertical, split and merge as the girth changes, and never close into loops.
struct Ridges { h: f32, dt: f32, dy: f32, tone: f32 }
fn ridges(turn: f32, p: vec3f, y: f32, rad: f32, wide: f32, long_: f32, s: u32) -> Ridges {
    let c = 2.0 * PI * rad; let lv = max(log2(c / wide), 2.0); let l0 = floor(lv); let k = smoothstep(0.35, 0.65, lv - l0);
    let w1 = noise3d(vec3f(p.x / wide * 0.36, y / long_, p.z / wide * 0.36), s); let w2 = noise3d(vec3f(p.x / wide * 0.8, y / long_ * 2.7, p.z / wide * 0.8), s + 1u);
    // Ragged edges: bark breaks, it does not flow.
    let w3 = noise3d(vec3f(p.x / wide * 1.9, y / wide * 0.75, p.z / wide * 1.9), s + 2u).w + 0.6 * noise3d(vec3f(p.x / wide * 4.1, y / wide * 1.7, p.z / wide * 4.1), s + 3u).w;
    let warp = 0.62 * w1.w + 0.42 * w2.w + 0.34 * w3; let wy = (0.62 * w1.y + 0.42 * 2.7 * w2.y) / long_;
    var o = Ridges(0.0, 0.0, 0.0, 0.0);
    for (var i = 0; i < 2; i++) {
        let amt = select(1.0 - k, k, i == 1); if (amt < 0.01) { continue; }
        let n = exp2(l0 + f32(i)); let q = turn * n + warp; let f = fract(q) - 0.5;
        let tri = 1.0 - 2.0 * abs(f); let h = smoothstep(0.06, 0.62, tri); let dh = 6.0 * sat((tri - 0.06) / 0.56) * (1.0 - sat((tri - 0.06) / 0.56)) / 0.56 * -2.0 * sign(f);
        // Every ridge is broken into lengths that weathered each in its own way.
        let col = floor(q); let seg = y / (long_ * 1.7) + 7.0 * u01(hash2(vec2i(i32(col), i), s)) + 0.25 * w3; o.tone += amt * (u01(hash2(vec2i(i32(col), i32(floor(seg))), s + 4u)) - 0.5);
        let snap_ = smoothstep(0.0, 0.10, min(fract(seg), 1.0 - fract(seg)));
        o.h += amt * h * mix(0.45, 1.0, snap_); o.dt += amt * dh * n / c; o.dy += amt * dh * wy;
    }
    return o;
}
// Bark drops off dead trunks in sheets. Under it the wood is grey and split along the grain,
// engraved by bark beetles and drilled by whatever grew up inside.
fn peeled(s: ptr<function, Surf>, seed: vec4f, aux: vec4f, ng: vec3f, fp: f32) {
    let rad = max(aux.z, 0.003); let ph = fract(aux.y) * 2.0 * PI; let y = aux.x; let p = vec3f(cos(ph) * rad, y, sin(ph) * rad) + seed.xyz * 13.0;
    let edge = noise3d(vec3f(p.x * 2.4, y * 0.7, p.z * 2.4), 181u).w + 0.32 * noise3d(p * vec3f(9.0, 4.0, 9.0), 182u).w + 0.12 * noise3d(p * 38.0, 183u).w + 0.95 * (seed.w - 0.62);
    let k = smoothstep(0.0, 0.025 + fp * 3.0, edge); if (k <= 0.0) { return; }
    let gr = fbm3(vec3f(p.x, y * 0.11, p.z) + 0.004 * noise3d(p * vec3f(14.0, 5.0, 14.0), 197u).xyz, 85.0, 0.0022, 5u, fp, 184u); let tone = noise3d(vec3f(p.x * 5.0, y * 0.9, p.z * 5.0), 185u).w;
    var c = mix(vec3f(0.215, 0.175, 0.128), vec3f(0.165, 0.150, 0.126), sat(0.5 + tone + 0.5 * (seed.x - 0.5))) * clamp(1.0 + 75.0 * gr.w, 0.45, 1.5); var occ = 1.0; var n = gr.xyz * vec3f(1.0, 0.15, 1.0) * 1.2;
    // Weathered fibres, lifted in places, and the grey-green dust of algae that settles in them.
    let fb = crease3(vec3f(p.x, y * 0.035, p.z), 210.0, 0.0016, 3u, fp, 193u); c *= clamp(1.0 + 210.0 * fb.w, 0.45, 1.35); n += fb.xyz * vec3f(1.0, 0.1, 1.0) * 1.4;
    let dust = noise3d(p * vec3f(6.0, 2.0, 6.0), 194u).w + 0.5 * noise3d(p * vec3f(160.0, 60.0, 160.0), 195u).w * vis(160.0, fp); c = mix(c, vec3f(0.105, 0.112, 0.070), 0.55 * smoothstep(0.10, 0.28, dust));
    let blue = noise3d(p * vec3f(3.1, 1.1, 3.1), 196u).w; c *= 1.0 - 0.42 * smoothstep(0.05, 0.40, blue + 0.3 * dust);
    // Drying cracks.
    let ck = noise3d(vec3f(p.x * 21.0, y * 1.3, p.z * 21.0), 186u).w; let crack = (1.0 - smoothstep(0.0, 0.055, abs(ck))) * smoothstep(0.0, 0.3, noise3d(p * 1.7, 187u).w) * smoothstep(0.03, 0.09, rad); c *= 1.0 - 0.65 * crack; occ -= 0.5 * crack;
    // Seen from a few steps: long splits, streaks of rain and strips where the bark still holds.
    let far_ = noise3d(vec3f(p.x * 8.0, y * 0.55, p.z * 8.0), 211u).w + 0.35 * noise3d(vec3f(p.x * 27.0, y * 2.2, p.z * 27.0), 212u).w; let split_ = (1.0 - smoothstep(0.0, 0.045 + fp * 6.0, abs(far_))) * smoothstep(0.05, 0.12, rad); c *= 1.0 - 0.60 * split_; occ -= 0.35 * split_;
    let streak = noise3d(vec3f(p.x * 15.0, y * 0.35, p.z * 15.0), 213u).w + 0.4 * noise3d(vec3f(p.x * 44.0, y * 1.1, p.z * 44.0), 214u).w; c *= 0.86 + 0.55 * clamp(streak, -0.6, 0.6);
    let held = smoothstep(0.30, 0.36, noise3d(p * vec3f(6.0, 1.6, 6.0), 215u).w + 0.4 * noise3d(p * vec3f(24.0, 9.0, 24.0), 216u).w); c = mix(c, vec3f(0.075, 0.058, 0.043) * (1.0 + 0.8 * fb.w * 60.0), 0.85 * held);
    let v1 = vis(300.0, fp);
    if (v1 > 0.0 && rad > 0.03) {
        let uv = vec2f(ph * rad, y) + 0.006 * vec2f(noise2(vec2f(ph * rad, y) * 45.0, 188u), noise2(vec2f(ph * rad, y) * 45.0, 189u));
        // One brood: a mother gallery along the grain, larvae leaving it left and right.
        let qh = hash2(vec2i(floor(uv * vec2f(8.5, 5.5))), 190u); let h = u01x4(qh);
        if (h.x < 0.45) {
            let w = fract(uv * vec2f(8.5, 5.5)) - 0.5; let d = w / vec2f(8.5, 5.5); let long = 0.030 + 0.045 * h.y;
            let mother = (1.0 - smoothstep(0.0012, 0.0019, abs(d.x))) * step(abs(d.y), long);
            let fan = (d.y - sign(d.y) * d.x * d.x * 5.0) / 0.0042; let id = floor(fan); let run = (0.012 + 0.030 * u01(hash2(vec2i(i32(id), i32(qh & 0xffffu)), 191u))) * sqrt(sat(1.0 - abs(d.y) / long));
            let larva = (1.0 - smoothstep(0.16, 0.30, abs(fract(fan) - 0.5) / (0.45 + 18.0 * abs(d.x)))) * step(abs(d.x), run);
            let on = max(mother, larva * 0.8) * v1; c = mix(c, vec3f(0.088, 0.060, 0.038), 0.8 * on); occ -= 0.35 * on;
        }
        let ho = cells(uv * 33.0, 192u, 1.0); let hole = (1.0 - smoothstep(0.035, 0.055, ho.d1)) * step(u01(ho.h), 0.16) * v1; c = mix(c, vec3f(0.018, 0.013, 0.010), hole); occ -= 0.5 * hole;
    }
    // A dark rim where the bark still lifts.
    let rim = 1.0 - smoothstep(0.0, 0.06, edge); c *= 1.0 - 0.45 * rim;
    (*s).alb = mix((*s).alb, c, k); (*s).rough = mix((*s).rough, 0.86, k); (*s).occ = mix((*s).occ, occ, k); (*s).n = normalize(mix((*s).n, bump(ng, n), k));
}
// Lichens that live as a skin on bark: rounded patches with a crisp outline, a darker line where
// two of them meet, powder and black fruiting dots inside. Three sizes, from a pea to a palm.
fn crusts(c: ptr<function, vec3f>, gr: ptr<function, vec3f>, l: vec2f, tang: vec3f, up: vec3f, amount: f32, damp: f32, fp: f32) {
    for (var i = 0u; i < 3u; i++) {
        let f = array<f32, 3>(11.0, 34.0, 105.0)[i]; let v = vis(f * 0.8, fp) * amount; if (v < 0.02) { continue; }
        let warp = vec2f(noise2(l * f * 1.7, 410u + i), noise2(l * f * 1.7, 420u + i)) * 0.30 + vec2f(noise2(l * f * 6.0, 430u + i), noise2(l * f * 6.0, 440u + i)) * 0.10 * vis(f * 6.0, fp);
        let q = cells(l * f * vec2f(1.0, 0.86) + warp, 450u + i, 0.9); let h = u01x4(q.h);
        let here = smoothstep(-0.15, 0.35, noise2(l * f * 0.16, 460u + i)); if (h.y > 0.52 * here) { continue; }
        let r = 0.16 + 0.40 * h.x; let e = max(0.03, fp * f * 0.8); let on = (1.0 - smoothstep(r - e, r + e, q.d1)) * smoothstep(0.0, e * 1.5, q.d2 - q.d1) * v; if (on <= 0.0) { continue; }
        var col = mix(vec3f(0.200, 0.205, 0.180), vec3f(0.265, 0.265, 0.240), h.w); if (h.z < 0.30 + 0.25 * damp) { col = vec3f(0.115, 0.135, 0.075); } else if (h.z > 0.93) { col = vec3f(0.30, 0.20, 0.06); } else if (h.z > 0.80) { col = vec3f(0.085, 0.080, 0.068); }
        let powder = noise2(l * 700.0, 470u) * vis(700.0, fp) + noise2(l * 260.0, 471u) * vis(260.0, fp);
        let dot_ = cells(l * 330.0, 472u + i, 1.0); let fruit = (1.0 - smoothstep(0.16, 0.30, dot_.d1)) * step(u01(dot_.h), 0.45) * step(0.5, fract(h.w * 9.0)) * vis(330.0, fp);
        let rim = smoothstep(r * 0.72, r, q.d1); col = col * (0.86 + 0.22 * rim + 0.42 * powder) * (1.0 - 0.75 * fruit);
        *c = mix(*c, col, on * 0.62); *gr += (tang * q.dir.x + up * q.dir.y) * on * rim * 0.22;
    }
}
fn bark_surface(sp: u32, seed: vec4f, aux: vec4f, ng: vec3f, fp: f32) -> Surf {
    let look = W_BARK[sp]; let rad = max(aux.z, 0.003); let y = aux.x + seed.x * 9.0; let turn = fract(aux.y); let ph = turn * 2.0 * PI;
    let p = vec3f(cos(ph) * rad, y, sin(ph) * rad) + vec3f(seed.y, 0.0, seed.z) * 11.0;
    // Patterns scaled by the girth start from the tree itself: an offset in metres divided by a
    // width that changes with every swelling would swirl.
    let l = vec3f(cos(ph) * rad, aux.x, sin(ph) * rad); let o3 = seed.xyz * 37.0; let salt = u32(seed.x * 255.0) * 512u; let wr = 0.6 * rad + 0.4 * min(rad, 0.10);
    // Limbs that are not upright still have a tangent; it only orients the relief.
    let tang = normalize(cross(vec3f(0.02, 1.0, 0.01), ng) + vec3f(1e-4, 0.0, 0.0)); let up = cross(ng, tang);
    if (g.quality == 0u) { // broad furrows and stains only
        let l_ = vec3f(cos(ph) * rad, y * 0.18, sin(ph) * rad); let w = clamp(0.012 + 0.16 * rad, 0.010, 0.055); let a = noise3d(l_ / w * 0.8, 136u); let v1 = vis(1.0 / w, fp);
        let b = noise3d(p * 3.1, 152u).w; let k = select(1.0, 0.25, look.w < 1.5); var q = look.rgb * 0.68 * (1.0 + 0.8 * k * a.w * v1) * (1.0 + 0.5 * b);
        if (look.w > 0.5 && look.w < 1.5) { q = mix(q, vec3f(0.06), smoothstep(0.30, 0.42, noise3d(vec3f(p.x * 7.0, y * 15.0, p.z * 7.0), 138u).w)); }
        return Surf(mix(q, vec3f(0.092, 0.108, 0.048), 0.35 * smoothstep(0.0, 0.4, b - 0.5 * ng.z)), 0.9, ng, 0.0, vec3f(0.0), 0.0, 1.0, 0.03);
    }
    let old = smoothstep(0.02, 0.16, rad); var c = look.rgb; var gr = vec3f(0.0); var occ = 1.0; var ro = 0.90;
    let big = noise3d(vec3f(p.x * 2.6, y * 0.9, p.z * 2.6), 151u).w;
    if (look.w < 0.5) { // smooth: fine wrinkles, lenticels, scars of old branches
        let b = fbm3(vec3f(p.x, y * 1.6, p.z), 9.0, 0.0030, 7u, fp, 131u); let f = grit(p, fp, 133u);
        c *= (1.0 + 70.0 * b.w) * (1.0 + 0.22 * f.tone) * (1.0 + 0.22 * big); gr = b.xyz * vec3f(1.0, 0.4, 1.0) * 0.9 + f.gr * 0.5;
        let ln = noise3d(vec3f(p.x * 26.0, y * 120.0, p.z * 26.0), 132u); let on = smoothstep(0.52, 0.72, ln.w) * vis(120.0, fp); c *= 1.0 - 0.30 * on; gr += vec3f(0.0, ln.y * 0.10 * on, 0.0);
        let sc = cells(vec2f(turn * max(floor(6.28 * rad / 0.22), 1.0), y * 1.7), u32(seed.w * 255.0), 0.9); let eye = smoothstep(0.17, 0.05, abs(sc.d1 - 0.20) + 0.06 * big) * step(u01(hash_u(sc.h)), 0.35) * old; c *= 1.0 - 0.38 * eye;
        c = mix(c, vec3f(0.33, 0.335, 0.30), 0.38 * smoothstep(0.05, 0.45, noise3d(vec3f(p.x, y, p.z) * 3.7, 134u).w + 0.3 * big) * old); // grey crusts
        let wr1 = crease3(vec3f(p.x, y * 1.9, p.z), 24.0, 0.0034, 6u, fp, 131u); c *= 1.0 + 34.0 * wr1.w * old; gr += wr1.xyz * vec3f(1.0, 1.4, 1.0) * old; let gn = fbm3(p, 130.0, 0.0020, 4u, fp, 163u); c *= 1.0 + 55.0 * gn.w; gr += gn.xyz * 1.2;
        let cloud = noise3d(vec3f(p.x, y * 0.8, p.z) * 9.0, 157u).w + 0.85 * noise3d(vec3f(p.x, y * 0.7, p.z) * 31.0, 158u).w * vis(31.0, fp) + 0.65 * noise3d(vec3f(p.x, y * 0.6, p.z) * 95.0, 159u).w * vis(95.0, fp);
        c = mix(c, c * vec3f(0.62, 0.62, 0.56), smoothstep(0.05, 0.35, cloud) * old * 0.8); c = mix(c, c * 1.22 + vec3f(0.012, 0.014, 0.010), smoothstep(0.05, 0.50, -cloud) * old * 0.6);
        ro = 0.78;
    } else if (look.w < 1.5) { // birch
        let b = fbm3(vec3f(p.x, y * 6.0, p.z), 8.0, 0.0016, 6u, fp, 135u); let dash = noise3d(vec3f(p.x * 24.0, y * 85.0, p.z * 24.0), 133u);
        let foot = smoothstep(1.6, 0.0, aux.w) * old; let di = ridges(turn, l, aux.x, rad, 0.06, 0.16, 136u + salt); let crag = foot * smoothstep(0.25, 0.65, 0.5 + 0.6 * big + 0.5 * foot - 0.2);
        let peel = smoothstep(0.30, 0.55, noise3d(vec3f(p.x * 5.0, y * 16.0, p.z * 5.0), 137u).w) * vis(16.0, fp);
        c = mix(c, vec3f(0.44, 0.27, 0.17), peel * 0.45); c = mix(c, vec3f(0.06, 0.05, 0.045), smoothstep(0.44, 0.62, dash.w) * vis(85.0, fp) * 0.85);
        let ragged = noise3d(vec3f(p.x * 30.0, y * 70.0, p.z * 30.0), 162u).w; let scar = smoothstep(0.50, 0.62, noise3d(vec3f(p.x * 15.0, y * 19.0, p.z * 15.0), 138u).w + 0.24 * ragged + 0.12 * big); c = mix(c, vec3f(0.07, 0.062, 0.055), scar * old * 0.9);
        c = mix(c, vec3f(0.075, 0.065, 0.055) * (0.6 + di.h), crag); gr = b.xyz * vec3f(1.0, 0.3, 1.0) + (tang * di.dt + up * di.dy) * 0.012 * crag;
        c *= 1.0 + 40.0 * b.w + 0.15 * big; c = mix(vec3f(0.20, 0.115, 0.075), c, smoothstep(0.012, 0.045, rad)); ro = 0.62; occ = 1.0 - 0.5 * crag * (1.0 - di.h);
    } else if (look.w < 3.5 && look.w > 2.5) { // plates: long scales with dark seams, flaking in layers
        let wide = clamp(0.008 + 0.12 * wr, 0.008, 0.030); let v1 = vis(1.2 / wide, fp); let fold = noise3d(vec3f(l.x, l.y * 0.5, l.z) / wide * 0.45 + o3, 139u);
        let n_ = max(floor(2.0 * PI * rad / wide), 3.0); let fold2 = noise3d(vec3f(l.x, l.y * 0.6, l.z) / wide * 1.6 + o3, 142u); let fold3 = noise3d(vec3f(l.x, l.y * 0.8, l.z) / wide * 5.0 + o3, 161u).w; let q = cells(vec2f(turn * n_ + 0.55 * fold.w + 0.42 * fold2.w + 0.26 * fold3, l.y / (wide * 2.9) + 0.9 * fold.w + 0.34 * fold2.w + 0.20 * fold3), 136u + salt, 1.0); let r = u01x4(q.h);
        let gap = (q.d2 - q.d1) * (0.8 + 0.5 * r.x); let h = smoothstep(0.0, 0.10 + 0.34 * r.w * r.w, gap + 0.14 * fold2.w + 0.10 * fold3); let deep = wide * 0.16 * old;
        // Each scale is a stack of thin leaves with ragged edges.
        let lay = noise3d(vec3f(l.x, l.y * 0.45, l.z) / wide * 1.7 + o3, 140u); let step_ = crease3(vec3f(p.x, y * 0.5, p.z), 55.0, 0.0040, 5u, fp, 141u); let fi = fbm3(vec3f(p.x, y * 0.5, p.z), 120.0, 0.0018, 4u, fp, 138u); let gt = grit(p, fp, 143u);
        let tone = 0.78 + 0.44 * r.y + 0.22 * lay.w;
        c *= mix(1.0, mix(0.70, mix(0.62, 1.04, h) * tone, v1), 0.35 + 0.65 * old) * (1.0 + 45.0 * step_.w) * (1.0 + 50.0 * fi.w) * (1.0 + 0.4 * gt.tone) * (1.0 + 0.25 * big);
        c = mix(c, vec3f(0.23, 0.217, 0.190), 0.30 * h * smoothstep(0.35, 0.9, r.z + 0.5 * lay.w) * old);
        if (sp == 16u) { c = mix(c, vec3f(0.40, 0.180, 0.078) * (0.55 + 0.55 * h) * tone, smoothstep(3.0, 9.0, aux.w) * 0.85); }
        let slope = (1.0 - h) * smoothstep(0.0, 0.08, gap); let dir = normalize(q.dir + vec2f(1e-4, 0.0));
        gr = -(tang * dir.x + up * dir.y * 0.5) * slope * deep / wide * 5.0 * v1 + (fi.xyz + step_.xyz * 1.2 + gt.gr) * mix(0.5, 1.0, old);
        occ = mix(1.0, 0.40 + 0.60 * h, v1 * old);
    } else { // furrowed: 2 lattice of ridges, 4 strips
        let plates = step(2.5, look.w) * step(look.w, 3.5); let strips = step(3.5, look.w);
        let wide = mix(clamp(0.012 + 0.16 * wr, 0.010, 0.055), 0.011, strips); let long_ = wide * mix(mix(5.2, 3.0, plates), 14.0, strips);
        let a = ridges(turn + select(0.0, y * 0.05, sp == 0u), l, aux.x, rad, wide, long_, 136u + salt); let v1 = vis(1.4 / wide, fp);
        // Cross cracks cut ridges into plates.
        let q = noise3d(vec3f(l.x / wide * 0.7, l.y / wide * mix(0.42, 0.55, plates), l.z / wide * 0.7) + o3, 139u); let cut = (1.0 - smoothstep(0.03, 0.16, abs(q.w))) * mix(0.16, 0.95, plates) * (1.0 - strips);
        // Furrows are deep in places, nearly healed in others.
        let heal = smoothstep(-0.25, 0.45, noise3d(vec3f(l.x / wide * 0.23, l.y / wide * 0.10, l.z / wide * 0.23) + o3, 156u).w); let sub = ridges(turn, l, aux.x, rad, wide * 0.45, long_ * 0.38, 148u + salt); let h = mix(mix(0.30, 1.0, a.h) * mix(0.70, 1.0, sub.h), 0.55 + 0.25 * a.h + 0.20 * sub.h, 0.50 * heal) * (1.0 - cut * smoothstep(0.3, 0.8, a.h)); let deep = wide * mix(0.30, 0.18, plates) * old;
        // Fibres, flakes and grit on the plates.
        let fi = fbm3(vec3f(p.x, y * 0.22, p.z), 95.0, 0.0024, 5u, fp, 138u); let fl = crease3(vec3f(p.x, y * 0.4, p.z), 48.0, 0.0050, 6u, fp, 140u); let gt = grit(p, fp, 141u);
        // Too far to see the furrows, the bark keeps their mean darkness and their broad bands.
        let band_ = ridges(turn, l, aux.x, rad, wide * 3.2, long_ * 3.0, 146u + salt); let v2 = vis(0.45 / wide, fp);
        let top = mix(0.62, 0.34 + 0.76 * smoothstep(0.0, 1.0, h), v1) * mix(1.0, 0.72 + 0.42 * band_.h, v2);
        let top_ = mix(1.0, top * (1.0 + 0.55 * a.tone * v1), 0.35 + 0.65 * old);
        c *= top_ * (1.0 + 58.0 * fi.w) * (1.0 + 40.0 * fl.w) * (1.0 + 0.45 * gt.tone) * (1.0 + 0.28 * big);
        c = mix(c, vec3f(0.235, 0.225, 0.195), 0.26 * smoothstep(0.35, 0.95, h) * smoothstep(-0.1, 0.45, big) * old);
        if (sp == 16u) { c = mix(c, vec3f(0.42, 0.185, 0.075) * (0.8 + 0.5 * h), smoothstep(3.5, 9.0, aux.w) * 0.8); }
        gr = (tang * (a.dt + 0.40 * sub.dt) + up * (a.dy + 0.40 * sub.dy)) * deep * (1.0 - 0.35 * heal) * v1 + up * (q.y / wide * 0.42 * -sign(q.w)) * deep * 0.5 * cut * v1 + (fi.xyz + fl.xyz * 1.1 + gt.gr * 1.1) * mix(0.5, 1.0, old);
        occ = mix(1.0, 0.36 + 0.64 * smoothstep(0.0, 0.7, h), v1 * old);
    }
    // Even poles as thick as a wrist wear algae and crusts.
    let worn = smoothstep(0.010, 0.045, rad);
    // Years of rain: dark runs below the forks, a green film on the damp side, pale crusts on the dry one.
    let run = smoothstep(0.02, 0.50, noise3d(vec3f(p.x * 7.0, y * 0.45, p.z * 7.0), 152u).w + 0.35 * big);
    let damp_side = sat(0.45 - 0.6 * ng.z + 0.25 * exp(-aux.w * 0.35)); let film = smoothstep(0.10, 0.60, 0.75 * damp_side + 0.7 * noise3d(vec3f(p.x * 1.9, y * 0.7, p.z * 1.9), 153u).w - 0.12);
    let crust = smoothstep(0.18, 0.42, noise3d(vec3f(p.x, y, p.z) * 5.3, 154u).w + 0.25 * noise3d(vec3f(p.x, y, p.z) * 17.0, 155u).w - 0.30 * damp_side);
    c = mix(c, vec3f(0.245, 0.252, 0.225), crust * worn * select(select(0.40, 0.20, look.w > 1.5), 0.10, sp == 4u) * (0.6 + 0.8 * noise3d(p * 60.0, 166u).w * vis(60.0, fp) + 0.4));
    c *= 1.0 - select(0.36, 0.30, sp == 4u) * run * worn; c = mix(c, vec3f(0.092, 0.108, 0.048) * (0.7 + 0.6 * (big + 0.5)), worn * select(0.72, 0.45, sp == 4u) * smoothstep(-0.10, 0.12, film * 0.62 - 0.46 + 0.30 * noise3d(p * 24.0, 160u).w * vis(24.0, fp) + 0.34 * noise3d(p * 150.0, 164u).w * vis(150.0, fp) + 0.34 * noise3d(p * 420.0, 165u).w * vis(420.0, fp)));
    crusts(&c, &gr, vec2f(ph * rad, y), tang, up, worn * select(1.0, 0.35, sp == 4u), damp_side, fp);
    // Bark stays darker than the litter it stands in, more so when damp.
    c *= mix(0.80, 0.64, sat(g.damp)) * select(1.0, 1.15, sp == 4u);
    // Young wood is thin-skinned and warm brown.
    let young = 1.0 - smoothstep(0.006, 0.03, rad);
    if (look.w > 1.5 || look.w < 0.5) { c = mix(c, vec3f(0.088, 0.062, 0.042) * (0.7 + 0.7 * seed.w), young * 0.8); }
    return Surf(c, ro, bump(ng, gr), 0.0, vec3f(0.0), 0.0, occ, 0.03);
}

// Leaf colour: low bits hold how far this leaf has turned (see `leaf_seed`).
fn foliage_colour(sp: u32, low: u32, r: vec4f) -> vec3f {
    let turn = f32((low >> 14u) & 63u) / 63.0;
    var c = W_GREEN[sp] * (0.74 + 0.52 * r.y) * mix(vec3f(1.10, 1.0, 0.82), vec3f(0.92, 1.0, 1.08), r.z);
    c = mix(c, W_GOLD[sp] * (0.75 + 0.45 * r.y), smoothstep(0.30, 0.68, turn));
    c = mix(c, W_RUST[sp] * (0.70 + 0.55 * r.z), smoothstep(0.72, 1.0, turn + 0.10 * (r.w - 0.5)));
    return c;
}
// Midrib and side veins as a height field; returns (height, d/du, d/dv).
fn veins(u: f32, v: f32, fp_uv: f32) -> vec3f { return veins_n(u, v, fp_uv, 9.0); }
// Pairs of side veins, by species.
fn vein_pairs(sp: u32) -> f32 { return array<f32, 6>(17.0, 7.0, 6.0, 8.0, 7.0, 8.0)[min(sp, 5u)]; }
fn veins_n(u: f32, v: f32, fp_uv: f32, pairs: f32) -> vec3f {
    let x = abs(u);
    let mid = 1.0 - smoothstep(0.0, 0.05, x);
    let ph = (v - x * mix(0.30, 0.42, sat((17.0 - pairs) / 8.0)) - 0.06 * x * x) * pairs; let t = abs(fract(ph) - 0.5);
    let sd = (1.0 - smoothstep(0.0, 0.09, t)) * (1.0 - smoothstep(0.0, 0.3, fp_uv * pairs));
    let c = cells(vec2f(x * 14.0, v * 26.0), 7u, 1.0);
    let net = (1.0 - smoothstep(0.0, 0.12, c.d2 - c.d1)) * (1.0 - smoothstep(0.0, 0.35, fp_uv * 26.0));
    return vec3f(max(mid, max(sd * 0.7, net * 0.35)), sign(u) * mid * -1.0, (fract(ph) - 0.5) * sd);
}
