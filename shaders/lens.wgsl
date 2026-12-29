// Nobody has a leaf in the eye: foliage goes between 48 and 38 cm from the lens. Each leaf has its
// own distance in that band and fades within 2 cm, so a branch thins out leaf by leaf instead of
// hanging there like a ghost.
const LENS_GONE = 0.38; const LENS_FULL = 0.48; const LENS_FADE = 0.02;
fn in_lens(pos: vec4f, id: u32) -> bool {
    let depth = 1.0 / max(pos.w, 1e-6); if (depth > LENS_FULL) { return false; }
    let q = (pos.xy - g.screen.xy * 0.5) / view.px;
    let own = LENS_GONE + (LENS_FULL - LENS_GONE - LENS_FADE) * u01(hash_u(id ^ 0x5bd1u));
    let k = smoothstep(own, own + LENS_FADE, depth * sqrt(1.0 + dot(q, q))); if (k >= 1.0) { return false; }
    return fract(u01(hash2(vec2i(pos.xy), 977u)) + g.frame * 0.61803399) >= k;
}
