# Decisions

## Rust + wgpu 31 on Vulkan (kept as requested)
Versions were checked on crates.io on 2026-12-28: wgpu 31.0.1, winit 0.30.13, glam 0.34.4,
cpal 0.18.2. wgpu gives indirect draws, compute, timestamp queries and an allocator
report (used for the VRAM figure). DX12 is compiled in as the fallback on Windows.

## Materials are functions, not textures
A texture has a resolution, and at 20 cm from the ground any affordable texture is
blurry. All materials are evaluated per pixel from position. Each noise octave fades
out when its wavelength gets close to the pixel footprint, which replaces mip-mapping.
Cost: heavy pixel shading. It is paid once per pixel thanks to the G-buffer.

## Thin G-buffer with an instance id
The G-buffer stores normal, four auxiliary values and a 32-bit id. The resolve pass
reads the part instance back from its storage buffer and rebuilds the local position
from depth. Half-float local coordinates would not resolve a millimetre on a 3 m beam.

## One "part" primitive for everything built
Stones, tiles, beams, planks, furniture and boulders are all 48-byte instances of a few
template meshes. One culling shader, one draw path, one hash.

## Continuous LOD by collapsing geometry
Leaves and blades are stored in random order. A distant plant draws a prefix of them and
enlarges the survivors, and those near the cut shrink to nothing. No impostors, no
cross-fade, no pop.

## Trees are bucketed on the CPU
There are only a few thousand trees, so culling and LOD selection cost a fraction of a
millisecond on the CPU. Parts and ground cover, which are counted in hundreds of
thousands, are culled on the GPU.
