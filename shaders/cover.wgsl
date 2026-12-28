struct Cover {
    x: f32, y: f32, z: f32,
    seed: u32,
    yaw_scale: u32,  // 2 x f16
    normal: u32,     // ground gradient, 2 x f16
    tint: u32,       // dryness, wetness, species, height fraction
    kind: u32,
}
