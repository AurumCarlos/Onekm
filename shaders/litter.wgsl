// Fallen leaves. One lattice of small cubes fills space, each cube holds a few leaves at fixed
// points, and the ground cuts through it. A leaf whose point lies close to the ground is laid flat
// on it. Nothing here is measured on the map, so a leaf keeps its shape and the carpet its density
// whatever the slope. The scatter pass raises the nearest ones as geometry, the ground material
// paints the rest: the same leaves, at the same places.
const LC = 0.15;     // edge of a cube, more than the longest leaf
const LREACH = 0.07; // how far from the ground a leaf still belongs to it
const LPER = 14u;    // leaves of the year in a cube
const LOLD = 10u;    // and older ones, flat and half rotten, only ever painted
struct Fallen { c: vec3f, h: u32, turn: f32, long: f32, high: f32, keep: f32, pick: f32 }
fn fallen_at(cell: vec3i, k: u32) -> Fallen {
    let h = hash2(cell.xz, hash2(vec2i(cell.y, i32(k)), 801u)); let r = u01x4(h); let r2 = u01x4(hash_u(h ^ 0x77u));
    return Fallen((vec3f(cell) + r.xyz) * LC, h, r.w * 2.0 * PI, 0.58 + 0.44 * r2.y, select(r2.w, 0.4 * r2.w - 0.5, k >= LPER), r2.z, r2.x);
}
// Holes down to the humus, a hand or two across, decided cube by cube so that no leaf is cut.
fn litter_hole(cell: vec3i) -> f32 { return smoothstep(0.03, 0.42, noise3d(vec3f(cell) * 0.41, 811u).w); }
fn fallen_len(sp: u32, f: Fallen) -> f32 { return clamp(W_LEAF[sp].x, 0.045, 0.135) * f.long; }
// Two directions in the plane of the ground.
fn floor_x(n: vec3f) -> vec3f { return normalize(vec3f(1.0, 0.0, 0.0) - n * n.x); }

// A dried sheet, folded along the midrib, rolled at the rims, twisted, with a wavy margin, in leaf
// lengths: across, up, along.
fn dried(u: f32, v: f32, hw: f32, r: vec4f, r2: vec4f) -> vec3f {
    let w = v - 0.5;
    let fold = 0.08 + 0.62 * r2.x * r2.x; let roll = (r.x - 0.35) * 1.8; let bow = (r.y - 0.42) * 1.3;
    let au = abs(u); let th = fold + roll * au;
    var p = vec3f(sign(u) * hw * au * cos(min(abs(th), 1.45)), hw * au * sin(clamp(th, -1.45, 1.45)), w * (1.0 - 0.18 * bow * bow));
    p.y += bow * w * w * 0.75 + (r.w - 0.5) * w * 0.40 + (r.z - 0.5) * p.x * 0.5;
    // One rim lifts more than the other, and the tip turns away.
    p.y += (r2.y - 0.5) * u * au * hw * 0.9; p.x += (r2.z - 0.5) * 0.35 * v * v;
    // Side veins stay taut while the blade between them shrinks.
    p.y += (0.030 * sin(v * 19.0 + r2.w * 6.0 + 1.5 * u) + 0.018 * sin(v * 41.0 + u * 5.0 + r2.z * 6.0)) * au * au * smoothstep(0.0, 0.2, v);
    return p;
}
fn dried_n(u: f32, v: f32, hw: f32, r: vec4f, r2: vec4f) -> vec3f {
    let e = 0.04;
    return normalize(cross(dried(u, v + e, hw, r, r2) - dried(u, v - e, hw, r, r2), dried(u + e, v, hw, r, r2) - dried(u - e, v, hw, r, r2)));
}
// Outline with torn margins and holes: some leaves are whole, some half eaten, a few are scraps.
fn fallen_out(sp: u32, u: f32, v: f32, h: u32) -> f32 {
    let d = leaf_sdf(u32(W_LEAF[sp].z), u, v, f32(h & 1023u)); if (d > 0.4) { return d; }
    let r = u01x4(hash_u(h ^ 0x91u)); if (r.z < 0.45 && r.w < 0.4) { return d; }
    let q = vec2f(u * 1.6, v * 4.0) + r.xy * 50.0; let gone = noise2(q, 147u) + 0.4 * noise2(q * 3.3, 148u);
    var o = max(d + 0.60 * smoothstep(0.45, 1.0, r.z) * smoothstep(0.0, 0.45, gone), (gone - 0.78 + 0.34 * r.w) * 0.6);
    if (r.x > 0.88) { o = max(o, (v - 0.35 - 0.4 * r.y + 0.10 * noise2(vec2f(u * 4.0, r.y * 40.0), 149u)) * 2.0); }
    return o;
}
