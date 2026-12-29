// Outline of a leaf in its own frame: u across in [-1, 1], v from stem 0 to tip 1.
// Negative inside. Exact at any zoom, which a texture could not be.
fn leaf_sdf(sp: u32, u: f32, v: f32, r: f32) -> f32 {
    let x = abs(u);
    if (v < 0.0 || v > 1.0) { return 1.0; }
    var w: f32;
    switch sp {
        case 0u, 27u: { w = 0.98 * pow(sin(PI * pow(v, 0.80)), 0.75) + 0.02 * abs(sin(v * 38.0)); }                  // beech
        case 1u: { w = (0.35 + 0.65 * smoothstep(0.0, 0.65, v)) * sqrt(sat(1.0 - pow(v, 5.0))) * (0.70 + 0.30 * cos(v * 31.0 + r)) * smoothstep(0.0, 0.05, v); } // oak
        case 2u: { w = pow(sat(1.0 - v), 0.75) * smoothstep(0.0, 0.16, v) * 1.15 + 0.05 * abs(fract(v * 13.0) - 0.5); } // birch
        case 3u: { w = 0.95 * sqrt(sat(1.0 - pow(2.0*v - 1.12, 2.0) * 0.82)) * smoothstep(0.0, 0.06, v) + 0.02 * abs(sin(v * 44.0)); }      // alder, round
        case 4u: { w = 0.9 * pow(sin(PI * v), 0.9); }                                                            // willow
        case 5u: { w = 0.95 * pow(sin(PI * pow(v, 0.9)), 0.62) + 0.03 * abs(fract(v * 17.0) - 0.5); }            // apple, cherry
        case 8u: { w = pow(sin(PI * pow(v, 0.7)), 0.7) + 0.09 * abs(fract(v * 10.0) - 0.5) - 0.02; }             // hazel
        case 9u: { w = 0.9 * pow(sin(PI * v), 0.7); }
        case 10u: { w = 0.84 * pow(sin(PI * pow(v, 0.92)), 0.62) + 0.085 * pow(fract(v * 17.0 + 0.35 * x), 2.0) * smoothstep(0.05, 0.2, v) * smoothstep(1.0, 0.85, v); } // chestnut, bristle teeth
        case 11u: { w = 0.74 * pow(sin(PI * v), 0.6) + 0.34 * pow(abs(cos(v * 17.0 + 0.6)), 3.0) * smoothstep(0.02, 0.1, v) * smoothstep(1.0, 0.92, v); }    // holly, spines
        case 12u: { w = 0.95 * pow(sin(PI * pow(v, 1.1)), 0.55); }                                               // box
        case 13u: { // three blunt lobes
            let mid = 0.46 * sqrt(sat(1.0 - pow((v - 0.66) / 0.34, 2.0))); let out = smoothstep(0.02, 0.12, v) * sat(1.0 - abs(v - 0.44) * 2.6) * 1.25;
            w = max(mid, min(out, 1.0)); if (x > mid && v > 0.44 + 0.22 * (1.0 - x)) { w = mid; }
        }
        case 14u: { w = 0.92 * pow(sin(PI * pow(v, 0.95)), 0.8) + 0.03 * abs(fract(v * 15.0) - 0.5); }           // ash, walnut leaflet
        case 15u: { w = (0.30 + 0.70 * smoothstep(0.05, 0.40, v)) * sqrt(sat(1.0 - pow(v, 4.0))) * (0.66 + 0.34 * cos(v * 21.0 + 0.8)) * smoothstep(0.0, 0.06, v); } // hawthorn
        case 16u: { // ivy: a long middle lobe, two at the sides, two short ones at the base
            let mid = 0.60 * pow(sat((1.0 - v) * 1.50), 0.75) * smoothstep(0.0, 0.10, v); let side = sat(1.0 - abs(v - 0.40 - 0.10 * x) * 3.6); let low = 0.66 * sat(1.0 - abs(v - 0.13) * 6.5);
            w = max(mid, max(pow(side, 0.60) * 0.88, pow(low, 0.8))) * (1.0 + 0.05 * sin(v * 17.0 + r)); }
        case 18u: { w = 1.05 * pow(v, 0.75) * sqrt(sat(1.0 - pow(v, 7.0))); if (v > 0.80 && x < (v - 0.80) * 1.7) { return 1.0; } } // notched leaflet
        case 19u: { w = 0.98 * pow(sat(1.0 - v), 0.62) * smoothstep(-0.02, 0.13, v) + 0.03 * abs(fract(v * 9.0) - 0.5); if (v < 0.10 && x < 0.16) { return 1.0; } } // heart
        case 20u: { w = smoothstep(0.0, 0.03, v) * (1.0 - 0.10 * v) * sqrt(sat((1.0 - v) * 5.0)); }              // strap
        case 21u: { // pinna cut almost to its rib in oblong, toothed lobes that lean forward
            let q = fract(v * 14.0 - x * 0.55) * 2.0 - 1.0; let lobe = sqrt(sat(1.0 - pow(abs(q) * 1.06, 3.0)));
            w = pow(sat(1.0 - v * 0.97), 0.62) * smoothstep(0.0, 0.04, v) * (0.13 + 0.87 * lobe) - 0.05 * abs(fract(v * 42.0 + x) - 0.5); }
        case 28u: { // ivy of the shade: three broad shallow lobes
            let mid = 0.74 * pow(sat((1.0 - v) * 1.35), 0.80) * smoothstep(0.0, 0.07, v); let side = 0.97 * pow(sat(1.0 - abs(v - 0.30 - 0.16 * x) * 2.7), 0.62); w = max(mid, side); }
        case 29u: { // ivy with a long narrow middle lobe
            let mid = 0.46 * pow(sat((1.0 - v) * 1.25), 0.70) * smoothstep(0.0, 0.10, v); let side = sat(1.0 - abs(v - 0.24 - 0.24 * x) * 4.6); w = max(mid, 0.95 * pow(side, 0.75)); }
        case 30u: { w = 0.96 * pow(sat(1.0 - v), 0.60) * pow(smoothstep(-0.02, 0.24, v), 0.8) + 0.03 * sin(v * 11.0); } // ivy that has flowered: whole
        case 22u: { w = (0.22 + 0.78 * smoothstep(0.1, 0.8, v)) * sqrt(sat((1.0 - v) * 3.5)) * (0.34 + 0.72 * fract(-v * 6.5 + 0.3)); }     // dandelion
        case 23u: { // cut to the rib in toothed lobes
            let q = fract(v * 5.0 - x * 0.75) * 2.0 - 1.0; let lobe = sqrt(sat(1.0 - q * q * 1.25)); let tooth = 0.10 * abs(fract(v * 20.0 + x * 2.0) - 0.5);
            w = (0.10 + 0.95 * lobe) * pow(sat(sin(PI * pow(v, 0.8))), 0.55) - tooth; }
        case 24u: { w = 0.97 * sqrt(sat(1.0 - pow(2.0 * v - 1.0, 2.0))) + 0.04 * sin(v * 40.0) * sin(PI * v); }  // round, crenate
        case 26u: { w = (0.25 + 0.75 * pow(abs(fract(v * 5.5) * 2.0 - 1.0), 1.6)) * sqrt(sat((1.0 - v) * 3.0)) * smoothstep(0.0, 0.08, v); } // spiny lobes
        case 17u: { w = (0.42 + 0.58 * smoothstep(0.0, 0.6, v)) * sqrt(sat(1.0 - pow(v, 5.0))) * (0.78 + 0.22 * cos(v * 27.0 + r)) * smoothstep(0.0, 0.05, v); } // downy oak
        default: { w = 1.0; }
    }
    return x - w;
}
// A fan of needles standing on a shoot: u along it, v outward.
fn needle_sdf(u: f32, v: f32, r: f32, n: f32) -> f32 {
    if (v < 0.0 || v > 1.0) { return 1.0; }
    // No comb: each needle leans, bends and ends where it likes.
    let k = (u * 0.5 + 0.5 - v * 0.28 + 0.035 * sin(v * 3.0 + r)) * n + r; let i = floor(k); let h = fract(sin(i * 12.99 + r) * 43.7); let h2 = fract(h * 17.3);
    return abs(fract(k) - 0.30 - 0.4 * h - 0.34 * (h2 - 0.5) * v) - (0.20 - 0.13 * v) * step(v, 0.50 + 0.50 * h2);
}
