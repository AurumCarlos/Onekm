// Outline of a leaf in its own frame: u across in [-1, 1], v from stem 0 to tip 1.
// Negative inside. Exact at any zoom, which a texture could not be.
fn leaf_sdf(sp: u32, u: f32, v: f32, r: f32) -> f32 {
    let x = abs(u);
    if (v < 0.0 || v > 1.0) { return 1.0; }
    var w: f32;
    switch sp {
        case 0u: { w = 0.98 * pow(sin(PI * pow(v, 0.80)), 0.75) + 0.02 * abs(sin(v * 38.0)); }                  // beech
        case 1u: { w = (0.35 + 0.65 * smoothstep(0.0, 0.65, v)) * sqrt(sat(1.0 - pow(v, 5.0))) * (0.70 + 0.30 * cos(v * 31.0 + r)) * smoothstep(0.0, 0.05, v); } // oak
        case 2u: { w = pow(sat(1.0 - v), 0.75) * smoothstep(0.0, 0.16, v) * 1.15 + 0.05 * abs(fract(v * 13.0) - 0.5); } // birch
        case 3u: { w = 0.95 * sqrt(sat(1.0 - pow(2.0*v - 1.12, 2.0) * 0.82)) * smoothstep(0.0, 0.06, v) + 0.02 * abs(sin(v * 44.0)); }      // alder, round
        case 4u: { w = 0.9 * pow(sin(PI * v), 0.9); }                                                            // willow
        case 5u: { w = 0.95 * pow(sin(PI * pow(v, 0.9)), 0.62) + 0.03 * abs(fract(v * 17.0) - 0.5); }            // apple
        case 8u: { w = pow(sin(PI * pow(v, 0.7)), 0.7) + 0.09 * abs(fract(v * 10.0) - 0.5) - 0.02; }             // hazel
        case 9u: { w = 0.9 * pow(sin(PI * v), 0.7); }
        default: { w = 1.0; }
    }
    return x - w;
}
// Conifer sprig: a stem with rows of needles. Same convention.
fn sprig_sdf(u: f32, v: f32, r: f32, n: f32) -> f32 {
    if (v < 0.0 || v > 1.0) { return 1.0; }
    let x = abs(u);
    let side = select(0.5, 0.0, u > 0.0);
    let vv = v - x * 0.13;
    let k = fract(vv * n + side) - 0.5;
    let len = 0.98 * smoothstep(1.08, 0.7, v) * smoothstep(-0.08, 0.1, v) * (0.85 + 0.15 * sin(floor(vv * n + side) * 7.7 + r));
    let needle = max(abs(k) - (0.23 + 0.12 * smoothstep(20.0, 6.0, n)) * (1.0 - 0.6 * x), x - len);
    return min(needle, x - 0.07);
}
