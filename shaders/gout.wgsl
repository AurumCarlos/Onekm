struct GOut {
    @location(0) n: vec4f,
    @location(1) aux: vec4f,
    @location(2) id: u32,
}
fn gout(n: vec3f, aux: vec4f, id: u32) -> GOut {
    return GOut(vec4f(normalize(n) * 0.5 + 0.5, 0.0), aux, id);
}
