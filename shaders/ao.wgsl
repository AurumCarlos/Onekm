@group(1) @binding(0) var t_depth: texture_depth_2d;
@group(1) @binding(1) var t_n: texture_2d<f32>;
@group(1) @binding(2) var t_seen: texture_2d<f32>; // light gathered by the frames before

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}
fn rel_at(px: vec2i) -> vec3f {
    let s = vec2i(g.screen.xy); let q = clamp(px, vec2i(0), s - 1);
    let z = textureLoad(t_depth, q, 0);
    let ndc = vec2f((f32(q.x) + 0.5) * g.screen.z * 2.0 - 1.0, 1.0 - (f32(q.y) + 0.5) * g.screen.w * 2.0);
    let w = g.inv_vp * vec4f(ndc, max(z, 1e-7), 1.0);
    return w.xyz / w.w;
}
// Light that surfaces send one another, for stills: rays leave each point as a dull surface would
// send them, walk the depth buffer, and bring back what earlier frames saw where they land. Those
// that meet nothing near take the light of whatever lies that way on the picture, as a stand-in
// for the wood around. The open sky is left out: it is added on its own, with its shadows.
// Returns the share of rays that go far, and the light brought back by all of them.
const RAYS: u32 = 10u;
const WALK: u32 = 12u;
fn seen_at(px: vec2f) -> vec3f { return min(textureLoad(t_seen, clamp(vec2i(px), vec2i(0), vec2i(g.screen.xy) - 1), 0).rgb, 0.22 * (g.sun_col.rgb + g.sky_up.rgb)); }
fn gather(px: vec2i, p: vec3f, n: vec3f) -> vec4f {
    let dist = length(p); let reach = clamp(dist * 0.7, 0.35, 5.0); var far_ = 0.0; var light = vec3f(0.0);
    let t1 = normalize(select(cross(n, vec3f(0.0, 1.0, 0.0)), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.99)); let t2 = cross(n, t1);
    let from_ = p + n * (0.0015 + dist * g.pix * 1.5);
    for (var i = 0u; i < RAYS; i++) {
        let r = u01x4(hash2(px * 16 + i32(i), u32(g.frame) * 31u + 11u));
        let e = sqrt((f32(i) + r.x) / f32(RAYS)); let a = r.y * 6.2832; let d = t1 * (e * cos(a)) + t2 * (e * sin(a)) + n * sqrt(1.0 - e * e);
        var hit = false; var before = 0.0;
        for (var k = 0u; k < WALK; k++) {
            let u = (f32(k) + 0.15 + 0.85 * r.z) / f32(WALK); let t = reach * u * u; let step_ = t - before; before = t;
            let c = g.vp * vec4f(from_ + d * t, 1.0); if (c.w <= 0.02) { break; }
            let uv = c.xy / c.w * vec2f(0.5, -0.5) + 0.5; if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { break; }
            let z = textureLoad(t_depth, vec2i(uv * g.screen.xy), 0); if (z <= 0.0) { continue; }
            // Reversed depth: distance along the axis is 0.05 / z.
            let deep = c.w - 0.05 / z;
            if (deep > 0.0008 * c.w && deep < 0.05 + 1.6 * step_) { hit = true; light += seen_at(uv * g.screen.xy); break; }
        }
        if (!hit) {
            far_ += 1.0;
            // Behind the lens the wood is much the same as in front of it.
            var c = g.vp * vec4f(d, 0.0); if (c.w < 0.0) { let f = normalize(vec3f(g.vp[0].w, g.vp[1].w, g.vp[2].w)); c = g.vp * vec4f(d - 2.0 * f * dot(d, f), 0.0); }
            let uv = clamp(c.xy / max(c.w, 0.05) * vec2f(0.5, -0.5) + 0.5 + (vec2f(r.w, r.z) - 0.5) * 0.12, vec2f(0.004), vec2f(0.996));
            if (textureLoad(t_depth, vec2i(uv * g.screen.xy), 0) > 0.0) { light += seen_at(uv * g.screen.xy); }
        }
    }
    return vec4f(far_, light) / f32(RAYS);
}
// Horizon-based occlusion over two radii: creases first, then furniture-sized shapes.
@fragment fn fs(@builtin(position) fc: vec4f) -> @location(0) vec4f {
    let px = vec2i(fc.xy) * 2;
    if (textureLoad(t_depth, px, 0) <= 0.0) { return vec4f(1.0, 0.0, 0.0, 0.0); }
    let p = rel_at(px); let n = normalize(textureLoad(t_n, px, 0).xyz * 2.0 - 1.0);
    if (g.quality > 3u) { return gather(px, p, n); }
    let dist = length(p); let v = -p / dist;
    let radius = clamp(dist * 0.12, 0.06, 1.4);
    let rpx = clamp(radius / (dist * g.pix), 4.0, 220.0);
    let h = hash2(px, u32(g.frame) * 7u); let jit = u01x2(h);
    let dirs = select(2u, 3u, g.quality > 1u); let steps = select(3u, 5u, g.quality > 1u);
    var occ = 0.0;
    for (var i = 0u; i < dirs * 2u; i++) {
        let a = (f32(i) * 0.5 + jit.x) * PI * 2.0 / f32(dirs);
        let dir = vec2f(cos(a), sin(a)); var best = 0.0;
        for (var s = 0u; s < steps; s++) {
            let t = (f32(s) + jit.y) / f32(steps);
            let q = rel_at(px + vec2i(dir * (1.5 + rpx * t * t))) - p;
            let l = length(q);
            let c = dot(q, n) / max(l, 1e-4) - 0.06;
            best = max(best, c * (1.0 - smoothstep(radius * 0.5, radius * 1.5, l)));
        }
        occ += best;
    }
    let ao = 1.0 - sat(occ / f32(dirs * 2u) * 1.25);
    return vec4f(ao, 0.0, 0.0, 1.0);
}
