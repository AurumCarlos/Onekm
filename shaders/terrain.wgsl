struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) n: vec3f,
    @location(1) rel: vec3f,
}

@vertex fn vs(@builtin(vertex_index) vi: u32, @location(0) patch_: vec4f) -> VOut {
    // 33 x 33 grid; the index buffer walks it.
    let c = vec2f(f32(vi % 33u), f32(vi / 33u));
    let spacing = patch_.z / 32.0;
    var p = clamp(patch_.xy + c * spacing, vec2f(-HALF_KM), vec2f(HALF_KM));
    let h0 = terrain_h_fast(p);
    let d = length(vec3f(p.x, h0, p.y) - g.cam);
    let k = smoothstep(0.62, 0.92, d / patch_.w);
    // Odd vertices slide onto the next coarser grid before the level changes.
    p = clamp(p - fract(c * 0.5) * 2.0 * spacing * k, vec2f(-HALF_KM), vec2f(HALF_KM));
    var h: vec3f;
    if (spacing < 1.5) { h = terrain_hg(p); } else {
        let e = spacing;
        h = vec3f(terrain_h_fast(p),
            (terrain_h_fast(p + vec2f(e, 0.0)) - terrain_h_fast(p - vec2f(e, 0.0))) / (2.0*e),
            (terrain_h_fast(p + vec2f(0.0, e)) - terrain_h_fast(p - vec2f(0.0, e))) / (2.0*e));
    }
    var y = h.x;
    if (spacing < 0.3) {
        let m = ground_at(p);
        y += ground_relief(p, m, spacing * (1.0 + k) * 1.1).x * smoothstep(0.3, 0.12, spacing * (1.0 + k * 0.99));
    }
    let rel = vec3f(p.x, y, p.y) - g.cam;
    return VOut(view.vp * vec4f(rel, 1.0), vec3f(-h.y, 1.0, -h.z), rel);
}
@fragment fn fs(v: VOut) -> GOut {
    return gout(v.n, vec4f(0.0), K_TERRAIN << 28u);
}

// Surroundings of the kilometre, straight from the macro relief.
@vertex fn vs_far(@builtin(vertex_index) vi: u32) -> VOut {
    let c = vec2f(f32(vi % 321u), f32(vi / 321u));
    let p = vec2f(far_axis(c.x), far_axis(c.y));
    var y = far_load(vec2i(c));
    let e = max(8.0, 0.02 * max(abs(p.x), abs(p.y)));
    let gr = vec2f(macro_h(p + vec2f(e,0.0)) - macro_h(p - vec2f(e,0.0)), macro_h(p + vec2f(0.0,e)) - macro_h(p - vec2f(0.0,e))) / (2.0*e);
    if (max(abs(p.x), abs(p.y)) < HALF_KM - 0.01) { y -= 1.5; }
    let rel = vec3f(p.x, y, p.y) - g.cam;
    return VOut(view.vp * vec4f(rel, 1.0), vec3f(-gr.x, 1.0, -gr.y), rel);
}
@fragment fn fs_far(v: VOut) -> GOut {
    return gout(v.n, vec4f(0.0), K_FAR << 28u);
}
