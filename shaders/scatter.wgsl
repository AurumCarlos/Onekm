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

fn emit(b: u32, c: Cover) {
    let slot = atomicAdd(&args[b].instance_count, 1u);
    if (slot < region[b].y) { cover[region[b].x + slot] = c; } else { atomicSub(&args[b].instance_count, 1u); }
}
fn outside(c: vec3f, r: f32) -> bool {
    for (var i = 0u; i < 6u; i++) { if (dot(ring.planes[i], vec4f(c, 1.0)) < -r) { return true; } }
    return false;
}
fn species_at(m: Ground, r: f32) -> u32 {
    // Matches the tree mix: conifers high and north, broadleaves elsewhere, alder by the water.
    if (m.water < 7.0) { return select(3u, 4u, r > 0.6); }
    if (r < m.conifer) { return select(6u, 7u, r < m.conifer * 0.3); }
    if (m.use_ == 4u) { return 5u; }
    return select(select(1u, 0u, r > 0.45), 2u, r > 0.86);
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
    if (k <= 0.02 || any(abs(p) > vec2f(HALF_KM))) { return; }
    let m = ground_at(p);
    let roof = textureSampleLevel(t_indoor, s_lin, world_uv(p), 0.0).x;
    if (roof > 0.3) { return; }

    var o: Cover;
    o.seed = h; o.x = p.x; o.z = p.y;
    var size = 0.0; var bucket = ring.bucket; var kind = 0u;
    let dry = dryness(p, m);
    var tint = vec4f(dry, m.moist, r2.w, m.canopy);
    switch ring.layer {
        case 0u: { // grass
            if (r2.x > grass_density(p, m)) {
                // Crops stand in rows.
                if (m.use_ != 2u || m.path < 0.8) { return; }
                let row = dot(p, vec2f(cos(m.row), sin(m.row))) / 0.21;
                if (abs(fract(row) - 0.5) > 0.27 || m.rock > 0.3) { return; }
                size = 0.78 + 0.12 * noise2(p * 0.4, 9u); tint = vec4f(1.0, m.moist, r2.w, 1.0); kind = 1u;
            } else { size = grass_height(p, m); }
            kind |= u32(ring.width * 10000.0 * (0.6 + 0.8 * r2.y)) << 8u;
        }
        case 1u: { // fallen leaves and needles
            let hollow = 0.5 + 0.5 * noise2(p * 0.9, g.seed ^ 301u);
            let q = smoothstep(0.1, 0.75, m.canopy) * (0.25 + 0.9 * hollow) * (1.0 - 0.8 * m.rock) * smoothstep(0.0, 0.6, m.water);
            if (r2.x > q) { return; }
            let sp = species_at(m, r2.y);
            size = select(0.055 + 0.05 * r2.z, 0.05, sp >= 6u && sp < 8u) * ring.width;
            kind = sp << 8u;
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
        default: { // flowers and small plants
            let grass = grass_density(p, m);
            let field = noise2(p * 0.11, g.seed ^ 321u); let clump = noise2(p * 0.7, g.seed ^ 322u);
            let shade = smoothstep(0.3, 0.7, m.canopy);
            var s = 99u; let x = r2.y;
            if (m.use_ == 2u) {
                if (m.path > 0.8 && x < 0.75) { s = 6u; size = 0.85 + 0.12 * r2.z; }       // wheat ears
                else if (x > 0.985) { s = 3u; size = 0.55; }                               // poppies
            } else if (m.use_ == 5u) {
                let row = dot(p, vec2f(cos(m.row), sin(m.row))) / 0.75;
                if (abs(fract(row - 0.25) - 0.5) < 0.16 && x < 0.5 && m.path > 0.8) { s = 7u + (u32(floor(row)) + m.id) % 2u; size = 0.16 + 0.16 * r2.z; }
            } else if (shade > 0.5) {
                if (x < 0.10 * smoothstep(-0.05, 0.55, clump) * (0.4 + m.moist)) { s = 4u; size = 0.45 + 0.4 * r2.z; }  // fern
                else if (x > 0.975) { s = 9u; size = 0.06 + 0.07 * r2.z; }                 // mushroom
                else if (x > 0.80 && field > -0.15) { s = 5u; size = 0.07 + 0.11 * r2.z * r2.z; }   // broad herb
            } else if (grass > 0.25) {
                let gh = grass_height(p, m);
                if (x < 0.10 + 0.20 * smoothstep(0.0, 0.5, field)) { s = 0u; size = gh * 0.95; }          // daisy
                else if (x < 0.33 + 0.12 * smoothstep(0.0, -0.4, field)) { s = 1u; size = gh * 1.05; }    // buttercup
                else if (x < 0.50 && clump > 0.0) { s = 2u; size = gh * 1.1; }                            // knapweed
                else if (x < 0.75) { s = 5u; size = 0.07 + 0.09 * r2.z; }                                 // plantain
                else if (x < 0.78 && m.moist > 0.5) { s = 4u; size = 0.5; }
                if (r2.x > 0.55 * grass) { return; }
            }
            if (s == 99u) { return; }
            bucket = ring.bucket + s; kind = s << 8u;
        }
    }
    size *= k;
    if (size < 0.0012) { return; }
    let hg = terrain_hg(p);
    let rel = ground_relief(p, m, max(0.02, d * 0.004));
    o.y = hg.x + rel.x - select(0.004, size * 0.18, ring.layer == 2u);
    o.yaw_scale = pack2x16float(vec2f(r3.z * 6.2832, size));
    o.normal = pack2x16float(hg.yz + rel.yz * 0.7);
    o.tint = pack4x8unorm(tint);
    o.kind = kind;
    emit(bucket, o);
}
