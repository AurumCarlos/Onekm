// Nobody has a leaf in the eye: foliage starts to fade at 46 cm and is gone at 36 cm. The band is
// narrow, or plants would stand there like ghosts.
// Each pixel keeps its share of the frames, so stills and the temporal filter see a smooth fade.
const LENS_GONE = 0.36; const LENS_FULL = 0.46;
fn in_lens(pos: vec4f) -> bool {
    let depth = 1.0 / max(pos.w, 1e-6); if (depth > LENS_FULL) { return false; }
    let q = (pos.xy - g.screen.xy * 0.5) / view.px;
    let k = smoothstep(LENS_GONE, LENS_FULL, depth * sqrt(1.0 + dot(q, q))); if (k >= 1.0) { return false; }
    return fract(u01(hash2(vec2i(pos.xy), 977u)) + g.frame * 0.61803399) >= k;
}
