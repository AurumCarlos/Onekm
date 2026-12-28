@group(1) @binding(0) var t_depth: texture_depth_2d;
@group(1) @binding(1) var t_n: texture_2d<f32>;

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
// Horizon-based occlusion over two radii: creases first, then furniture-sized shapes.
@fragment fn fs(@builtin(position) fc: vec4f) -> @location(0) vec4f {
    let px = vec2i(fc.xy) * 2;
    if (textureLoad(t_depth, px, 0) <= 0.0) { return vec4f(1.0); }
    let p = rel_at(px); let n = normalize(textureLoad(t_n, px, 0).xyz * 2.0 - 1.0);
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
