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

## Continuous LOD by collapsing geometry, then one card per tree
Leaves and blades are stored in random order. A distant plant draws a prefix of them and
enlarges the survivors, and those near the cut shrink to nothing. Below about 50 pixels a
tree becomes one card whose crown is computed in the fragment shader from the direction of
view: no baked impostor, no texture. The card grows while the last leaves shrink. Before the
card existed, far forests looked bare and cost most of the G-buffer pass (street view, low
preset, HD 520: 82 ms with trees, 26 ms without).

## Trees are bucketed on the CPU
About 55,000 trees are selected per frame on the CPU, which costs a few milliseconds
(4.6 ms per frame for all CPU work at the low preset on the development laptop).
Moving this to the GPU is the first thing to do if the CPU becomes the limit. Parts and ground cover, which are counted in hundreds of
thousands, are culled on the GPU.

## Wide shadow cascades are redrawn in turn
The far cascades hold most of the geometry and change least. They are redrawn every 2, 4 and
8 frames, or at once when the eye, the view direction or the sun has moved too far; in between
the kept matrix is shifted to the new eye. Still captures always redraw everything.

## Noise octaves are turned
Gradient noise is weakest along its lattice, which showed as a weave on flat plaster.
Every octave is evaluated in a rotated frame and its gradient is rotated back.

## Unchecked shaders
Shaders run without the bounds checks and loop guards wgpu adds by default. Every index is
clamped or comes from buffers this program filled. `ONEKM_VALIDATE=1` turns the checks back on,
and a unit test validates every module with naga, without a GPU.

## Sound is synthesised sample by sample
Filtered noise, short chirps and crackles, mixed from the surroundings of the listener.
It sits behind the `audio` cargo feature so that a machine without ALSA can still build.
