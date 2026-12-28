// How much grows where. Used by the scatter pass and by the ground material, so that the
// colour of distant ground matches what is really standing on it.
fn grass_density(p: vec2f, m: Ground) -> f32 {
    let patchy = 0.5 + 0.5 * noise2(p * 0.45, g.seed ^ 201u) + 0.35 * noise2(p * 2.1, g.seed ^ 202u);
    var d = (1.0 - smoothstep(0.15, 0.6, m.rock)) * (1.0 - 0.92 * m.scree) * (1.0 - 0.93 * smoothstep(0.2, 0.7, m.alluv - 0.55 * smoothstep(0.35, 0.8, patchy)));
    // Little grows where wheels and feet pass; grass holds on between the ruts.
    let strip = m.crown * (1.0 - smoothstep(0.20, 0.48, abs(m.lat + 0.12 * noise2(p * 1.3, g.seed ^ 204u)))) * (1.0 - smoothstep(0.5, 0.85, m.canopy + 0.2 * patchy)) * smoothstep(0.25, 0.7, patchy);
    d *= max(smoothstep(-0.25, 0.9, m.path + 0.5 * noise2(p * 1.7, g.seed ^ 203u)), 0.75 * strip);
    d *= 1.0 - 0.97 * smoothstep(0.25, 0.72, m.canopy) * (1.0 - 0.35 * smoothstep(0.75, 1.1, patchy));
    d *= smoothstep(0.0, 0.5, m.water);
    d *= 1.0 - 0.75 * smoothstep(0.55, 1.0, m.wear);
    switch m.use_ {
        case 2u: { d *= 0.12; }
        case 3u: { d *= 0.05; }
        case 5u: { d *= 0.10; }
        case 7u: { d *= 0.45; }
        default: {}
    }
    return d * smoothstep(0.05, 0.35, patchy + 0.25);
}
// Share of the ground hidden under fallen leaves.
fn leaf_cover(p: vec2f, m: Ground) -> f32 {
    let fallen = f32(m.leaf.z + m.leaf.w) / 255.0;
    let heap = 0.55 * noise2(p * 0.55, g.seed ^ 231u) + 0.35 * noise2(p * 2.3, g.seed ^ 232u);
    var d = sat(fallen * 1.5 + 0.5 * heap * fallen) * smoothstep(-0.1, 0.5, m.water);
    // Feet and water push them aside; they gather along the edges.
    let wheel = m.rut * exp(-pow((abs(m.lat) - 0.74) / 0.20, 2.0));
    let bare = max(wheel, max(0.8 * m.mud, 0.5 * m.stony));
    d *= mix(1.0, mix(0.72, 0.16, bare) + 0.45 * heap, smoothstep(0.45, -0.35, m.path)) * (1.0 + 0.5 * exp(-pow((m.path - 0.25) / 0.4, 2.0)))
       * (1.0 - 0.55 * smoothstep(0.3, 0.8, m.rock));
    if (m.use_ == 2u || m.use_ == 3u) { d *= 0.15; } else if (m.use_ != 0u) { d *= 0.5; }
    return sat(d);
}
fn grass_height(p: vec2f, m: Ground) -> f32 {
    var h = 0.24 + 0.16 * noise2(p * 0.23, g.seed ^ 211u) + 0.10 * noise2(p * 1.3, g.seed ^ 212u);
    if (m.use_ == 1u) { h *= 0.45; }
    if (m.use_ == 6u) { h *= 1.7; }
    if (m.use_ == 7u || m.use_ == 5u) { h *= 0.35; }
    h *= mix(1.0, 0.5, smoothstep(0.3, 0.8, m.canopy));
    h *= mix(0.22, 1.0, smoothstep(0.0, 2.2, m.path)) * mix(1.0, 0.4, m.wear);
    h += 0.28 * smoothstep(0.6, 0.95, m.moist) * smoothstep(5.0, 0.5, m.water);
    return max(h, 0.035);
}
// 0 lush, 1 straw-dry.
fn dryness(p: vec2f, m: Ground) -> f32 {
    return sat(0.42 - 0.65 * (m.moist - 0.3) + 0.45 * noise2(p * 0.05, g.seed ^ 221u) + 0.3 * noise2(p * 0.6, g.seed ^ 222u) - 0.2 * m.canopy);
}
