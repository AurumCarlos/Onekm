// Fills the ground-cover buckets around the camera. The grid is locked to the world and
// every cell is hashed from its integer coordinate, so a plant is always the same plant.
struct Args { vertex_count: u32, instance_count: atomic<u32>, a: u32, b: u32, c: u32 }
struct Ring {
    cell: f32, r_in: f32, r_out: f32, layer: u32,
    n: u32, width: f32, bucket: u32, salt: u32,
    planes: array<vec4f, 6>,
}
@group(1) @binding(0) var<uniform> ring: Ring;
@group(1) @binding(1) var<storage, read_write> args: array<Args>;
@group(1) @binding(2) var<storage, read_write> cover: array<Cover>;
@group(1) @binding(3) var<storage, read> region: array<vec2u>; // base, capacity
struct Herb {
    light: vec2f, moist: vec2f, size: vec2f, lime: f32, colony: f32,
    fill: f32, rate: f32, edge: f32, rock: f32, water: f32, host: u32, ground: u32, bucket: u32,
}
@group(1) @binding(4) var<storage, read> herbs: array<Herb>;
@group(1) @binding(5) var<storage, read> picks: array<u32>;

fn band(x: f32, r: vec2f) -> f32 {
    return select(smoothstep(r.x - 0.08, r.x + 0.08, x), 1.0, r.x <= 0.0) * select(1.0 - smoothstep(r.y - 0.08, r.y + 0.08, x), 1.0, r.y >= 1.0);
}
// How welcome an entry of the table is at a place, 0 to 1.
fn welcome(k: u32, h: Herb, p: vec2f, m: Ground) -> f32 {
    let here = select(select(2u, 4u, m.use_ == 5u), 1u, m.use_ == 0u);
    if ((h.ground & here) == 0u || m.use_ == 2u || m.use_ == 3u || (m.use_ == 7u && h.host != 0u)) { return 0.0; }
    var f = band(1.0 - m.canopy, h.light) * band(m.moist, h.moist);
    if (f < 0.01) { return 0.0; }
    f *= select(1.0 + h.lime * m.lime, 1.0 - h.lime * (1.0 - m.lime), h.lime > 0.0);
    if (h.host != 0u) {
        f *= max(f32((h.host >> m.leaf.x) & 1u) * f32(m.leaf.z), f32((h.host >> m.leaf.y) & 1u) * f32(m.leaf.w)) / 255.0;
    }
    if (h.water > 0.0) { f *= 1.0 - smoothstep(0.5 * h.water, h.water, m.water); }
    let hard = max(max(m.rock, m.scree), m.stony);
    f *= mix(1.0 - 0.9 * smoothstep(0.35, 0.65, m.rock), 0.06 + 1.6 * smoothstep(0.10, 0.45, hard), h.rock);
    // Feet and wheels keep the middle bare; light and seeds favour the sides.
    let n = 0.35 * noise2(p * 2.1, 61u);
    f *= mix(smoothstep(0.05, 0.75, m.path + n), smoothstep(-0.9, -0.2, m.path + n), sat(h.edge * 1.2 - 0.3)) * mix(1.0, 0.35 + 1.5 * smoothstep(3.5, 0.6, m.path), h.edge);
    if (f < 0.01) { return 0.0; }
    let q = p / h.colony + vec2f(f32(k) * 7.31, f32(k) * 3.77);
    let c = noise2(q, g.seed ^ 331u) + 0.45 * noise2(q * 2.9, g.seed ^ 332u);
    return f * smoothstep(h.fill - 0.13, h.fill + 0.13, c) * smoothstep(0.05, 0.3, m.water);
}

fn emit(b: u32, c: Cover) {
    let slot = atomicAdd(&args[b].instance_count, 1u);
    if (slot < region[b].y) { cover[region[b].x + slot] = c; } else { atomicSub(&args[b].instance_count, 1u); }
}
fn outside(c: vec3f, r: f32) -> bool {
    for (var i = 0u; i < 6u; i++) { if (dot(ring.planes[i], vec4f(c, 1.0)) < -r) { return true; } }
    return false;
}
// Leaves lie under the trees that shed them.
fn species_at(m: Ground, r: f32) -> u32 {
    let a = f32(m.leaf.z); let b = f32(m.leaf.w);
    return select(m.leaf.x, m.leaf.y, r * (a + b) > a);
}

// Raises the painted leaves of one column of cubes, see litter.wgsl.
fn litter(c: vec2i, at: vec2f, m: Ground) {
    if (textureSampleLevel(t_indoor, s_lin, world_uv(at), 0.0).x > 0.3) { return; }
    let cov = leaf_cover(at, m); if (cov < 0.02) { return; }
    let mid = (vec2f(c) + 0.5) * LC; let hg = terrain_hg(mid); let n = normalize(vec3f(-hg.y, 1.0, -hg.z));
    let half_ = LREACH / n.y + 0.08 + 0.5 * LC * (abs(hg.y) + abs(hg.z));
    let share = f32(m.leaf.w) / (f32(m.leaf.z + m.leaf.w) + 0.001); let per = select(LPER, 6u, g.quality == 0u);
    for (var y = i32(floor((hg.x - half_) / LC)); y <= i32(floor((hg.x + half_) / LC)); y++) {
        let cell = vec3i(c.x, y, c.y); let hole = litter_hole(cell);
        for (var k = 0u; k < per; k++) {
            let f = fallen_at(cell, k); if (f.keep > cov * 1.2 - 0.85 * hole) { continue; }
            let q = f.c.xz; let d = length(q - g.cam.xz) / ring.r_out; let flat_ = 1.0 - smoothstep(0.62, 0.97, d);
            if (flat_ <= 0.02 || any(abs(q) > vec2f(HALF_KM))) { continue; }
            let rel = ground_relief(q, m, max(0.02, d * ring.r_out * 0.004));
            let away = (f.c.y - hg.x - rel.x - dot(q - mid, hg.yz)) * n.y; if (abs(away) > LREACH) { continue; }
            let foot = q - n.xz * away; if (outside(vec3f(foot.x, f.c.y - n.y * away, foot.y) - g.cam, 0.10)) { continue; }
            let sp = select(m.leaf.x, m.leaf.y, f.pick < share); var o: Cover; o.seed = f.h; o.x = foot.x; o.z = foot.y;
            let h2 = terrain_hg(foot); let r2 = ground_relief(foot, m, max(0.02, d * ring.r_out * 0.004));
            o.y = h2.x + r2.x; o.normal = pack2x16float(h2.yz + r2.yz * 0.7);
            var len = fallen_len(sp, f) * smoothstep(LREACH, 0.8 * LREACH, abs(away)); if (W_LEAF[sp].z == 6.0) { len = 0.11 * f.long; }
            if (len < 0.01) { continue; }
            o.yaw_scale = pack2x16float(vec2f(f.turn, len)); o.tint = pack4x8unorm(vec4f(f.high, m.moist, flat_, m.canopy)); o.kind = sp << 8u;
            emit(ring.bucket, o);
        }
    }
}

@compute @workgroup_size(8, 8) fn cs(@builtin(workgroup_id) w: vec3u, @builtin(local_invocation_id) l: vec3u) {
    let origin = vec2i(floor(g.cam.xz / ring.cell / 8.0)) * 8 - vec2i(i32(ring.n) / 2);
    let tile = origin + vec2i(w.xy) * 8;
    let tc = (vec2f(tile) + 4.0) * ring.cell;
    let td = length(tc - g.cam.xz); let tr = ring.cell * 6.0;
    if (td - tr > ring.r_out || td + tr < ring.r_in * 0.6) { return; }
    if (any(abs(tc) > vec2f(HALF_KM + 4.0))) { return; }
    let th = terrain_h_fast(tc);
    if (outside(vec3f(tc.x, th + 0.3, tc.y) - g.cam, tr * 1.6 + 1.0)) { return; }

    let c = tile + vec2i(l.xy);
    let h = hash2(c, g.seed ^ ring.salt);
    let r = u01x4(h); let r2 = u01x4(hash_u(h)); let r3 = u01x4(hash_u(h ^ 0x5bd1e995u));
    let p = (vec2f(c) + vec2f(r.x + r3.x / 256.0, r.y + r3.y / 256.0)) * ring.cell;
    let d = length(vec3f(p.x, th, p.y) - g.cam);
    // Rings cross-fade by growing and shrinking individuals, never by switching.
    let j = 0.75 + 0.25 * r.z;
    var k = 1.0 - smoothstep(0.80, 1.0, d / (ring.r_out * j));
    if (ring.r_in > 0.0) { k *= smoothstep(0.80, 1.0, d / (ring.r_in * j)); }
    if (ring.layer == 1u) { k = 1.0; }
    if (k <= 0.02 || any(abs(p) > vec2f(HALF_KM))) { return; }
    let m = ground_at(p);
    if (ring.layer == 1u) { litter(c, p, m); return; }
    let roof = textureSampleLevel(t_indoor, s_lin, world_uv(p), 0.0).x;
    if (roof > 0.3) { return; }

    var o: Cover; var o_at = p;
    o.seed = h;
    var size = 0.0; var bucket = ring.bucket; var kind = 0u;
    let dry = dryness(p, m);
    var tint = vec4f(dry, m.moist, r2.w, m.canopy);
    switch ring.layer {
        case 0u: { // grass
            if (g.mill_axis.w > 0.0) { return; } // the studio's board stays bare
            // In the shade grass holds on in tufts, not blade by blade.
            var gd = grass_density(p, m); gd *= mix(1.0, 2.6 * smoothstep(0.12, 0.45, noise2(p * 3.7, g.seed ^ 351u) + 0.4 * noise2(p * 0.8, g.seed ^ 352u)), smoothstep(0.30, 0.08, gd));
            if (r2.x > gd) {
                // Crops stand in rows.
                if (m.use_ != 2u || m.path < 0.8) { return; }
                let row = dot(p, vec2f(cos(m.row), sin(m.row))) / 0.21;
                if (abs(fract(row) - 0.5) > 0.27 || m.rock > 0.3) { return; }
                size = 0.78 + 0.12 * noise2(p * 0.4, 9u); tint = vec4f(1.0, m.moist, r2.w, 1.0); kind = 1u;
            } else { size = grass_height(p, m); }
            kind |= u32(ring.width * 10000.0 * (0.6 + 0.8 * r2.y)) << 8u;
        }
        case 2u: { // pebbles
            let bank = smoothstep(2.5, 0.0, m.water) * smoothstep(0.1, 0.6, m.alluv + 0.3);
            var q = max(max(0.75 * m.scree, 0.85 * smoothstep(0.25, 0.8, m.alluv)), bank * 0.8);
            q = max(q, 0.10 + 0.25 * smoothstep(0.8, -0.2, m.path)) * (1.0 - 0.8 * smoothstep(0.2, 0.6, m.rock));
            if (m.use_ == 3u) { q = max(q, 0.16); }
            q *= 0.35 + 0.9 * smoothstep(-0.3, 0.5, noise2(p * 0.8, g.seed ^ 311u));
            if (r2.x > q) { return; }
            size = ring.width * (0.35 + 1.1 * r2.y * r2.y);
            // Angular on scree, rolled by the river.
            kind = u32(255.0 * smoothstep(0.2, 0.6, m.alluv)) << 8u;
        }
        default: { // undergrowth, see undergrowth.rs
            var q = h ^ 0x3c6ef372u; var found = 999u;
            let board = u32(g.mill_axis.w);
            if (board > 0u) { // studio: one of each on a grid, twelve to a row, every `board` cells
                let o = c - vec2i(i32(round(60.0 / ring.cell)) * select(1, -1, c.x < 0), 0) + vec2i(6, 4) * i32(board);
                if (ring.layer != 3u || ring.r_in > 0.0 || any(o < vec2i(0)) || any(o % i32(board) != vec2i(0)) || any(o / i32(board) >= vec2i(12, 9))) { return; }
                let at = o / i32(board); found = picks[at.x + at.y * 12]; o_at = (vec2f(c) + 0.5) * ring.cell;
            } else { for (var i = 0u; i < 8u; i++) {
                q = hash_u(q + i); let id = picks[(ring.layer - 3u) * 512u + (q & 511u)];
                let e = herbs[id];
                if (u01(hash_u(q ^ 0x11u)) < welcome(id, e, p, m) * e.rate * 0.125) { found = id; break; }
            } }
            if (found == 999u) { return; }
            let e = herbs[found]; let stages = e.bucket >> 16u;
            // Stages come in groups, young ones together.
            let st = u32(sat(r2.w * 0.6 + 0.2 + 0.7 * noise2(p * 0.6, g.seed ^ 341u)) * 0.999 * f32(stages));
            bucket = (e.bucket & 0xffffu) + st; kind = found << 8u;
            size = mix(e.size.x, e.size.y, r2.z) * ring.width;
            tint = vec4f(dry, m.moist, sat(0.5 + 0.55 * noise2(p * 0.35, g.seed ^ 342u) + 0.5 * (r3.w - 0.5)), m.canopy);
        }
    }
    size *= k; o.x = o_at.x; o.z = o_at.y;
    if (size < 0.0012) { return; }
    if (outside(vec3f(p.x, th + 0.3 * size, p.y) - g.cam, select(0.6, 1.6 * size + 0.3, ring.layer >= 3u))) { return; }
    let hg = terrain_hg(o_at);
    let rel = ground_relief(o_at, m, max(0.02, d * 0.004));
    o.y = hg.x + rel.x - select(0.004, size * 0.18, ring.layer == 2u);
    o.yaw_scale = pack2x16float(vec2f(r3.z * 6.2832, size));
    o.normal = pack2x16float(hg.yz + rel.yz * 0.7);
    o.tint = pack4x8unorm(tint);
    o.kind = kind;
    emit(bucket, o);
}
