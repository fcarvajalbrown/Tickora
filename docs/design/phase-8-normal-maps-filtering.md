# Phase 8 design, item 5: normal maps, mipmaps, filtered and anisotropic sampling

Status: built without a design review; for Felipe to review.

Up to item 4 every texture is sampled nearest with one mip level, and light sees only the flat triangles. Distant floors sparkle and rock walls look like printed paper. This item adds a per-scene sampling mode with CPU-built mip chains, and normal maps read from the mesh's glTF material.

## Sources checked

- HPL2's open source (`FrictionalGames/AmnesiaTheDarkDescent`):
  - `cMaterialManager` defaults to bilinear filtering with anisotropy 1; the game reads `TextureFilter` and `TextureAnisotropy` from its config, and the editors default to trilinear. `cSDLTexture` generates mipmaps and maps trilinear to `GL_LINEAR_MIPMAP_LINEAR`.
  - `cMath::CreateTriTangentVectors` builds one tangent per vertex: it sums the triangles' S and T directions, merges vertices with equal position and normal, makes the tangent orthogonal to the normal (Gram-Schmidt) and stores the handedness in the fourth component.
  - The GLSL shaders are not in the repository, so how HPL2 decodes and combines the sample was not read.
- Frictional's HPL3 wiki, materials page: normal maps are tangent space, rgb = xyz, converted to two channels for compression; every texture ships with its mipmaps and a box filter is normally good enough. It does not mention anisotropy.
- Forum posts quoting SOMA's user settings show `TextureFilter="2"` with `TextureAnisotropy` values of 4 and 16. These are not official documentation.
- Not found for HPL3 after repeated searches: which way its normal maps read green, and its tangent code.

## Choices

| Question | Choice | Why |
|----------|--------|-----|
| Who filters | `Scene3::sampling`, default `Sampling::Nearest` | Existing goldens and hosts keep their pixels. The mine sets `Trilinear { anisotropy: 8 }`. |
| Mip chain | Built on the CPU in `tickora_render::texture`, floats carried between levels | Deterministic, no GPU blit pass, and testable without an adapter. |
| Downsampling | Area weights | An even side is a plain 2x2 box; an odd side still counts every texel once. No weight crosses the image edge, so a tiling texture stays tiling under the repeat sampler. |
| Colour levels | Averaged after the renderer's 2.2 decode, then re-encoded | Averaging encoded bytes darkens the distance. |
| Normal levels | Averaged as vectors, then renormalised | Averaging colours would shorten the vectors. Opposed vectors fall back to flat. |
| Tangents | Per vertex, computed once at mesh load, following HPL2 | The HPL choice. A frame derived in the fragment shader would add no vertex data, but depends on screen derivatives, which differ between adapters and break down where a mapping is degenerate. |
| Map orientation | glTF: red along increasing u, green against increasing v | The convention of the files being read, and the OpenGL flavour Poly Haven ships. |
| Where the map comes from | The GLB material's `normalTexture`, an embedded PNG on `TEXCOORD_0`, with its `scale` | Keeps a mesh self-contained. Anything else is refused with an error. |
| Lighting | Diffuse and specular use the bent normal; the shadow receiver offset keeps the triangle's normal | The offset is a property of the geometry casting the shadow. |

Tangents are computed from the positions after the glTF to Unreal axis swap, so the reflection is already in them. Vertices merge only when their position, normal and handedness all match; HPL2 merges without looking at handedness, which cancels the tangent along a mirrored seam. The renderer turns the tangent by the instance's rotation and the vertex shader rebuilds the bitangent from the normal and the handedness, as HPL2's fourth component is meant to be used.

A surface without a normal map uses the same vertex data, the same pipeline and the same shader arithmetic as before. Normal-mapped batches have a second pipeline and a third vertex buffer with 16 bytes per vertex: the turned tangent and the handedness. The unlit and wireframe views ignore normal maps.

## The mine

`tools/cc0_textures/fetch_polyhaven.py --normals` adds each asset's OpenGL normal map to the download and to the hash in `specs/mine/cc0_textures.json`. `psx_bake.py` averages the 1k maps to 128 px as vectors into `assets/gen/mine/normals/` for the materials listed under `normal_maps` in `specs/mine/psx_bake.json`. `interior_kit` embeds them in the GLBs, from `specs/mine/normal_maps.json`.

Rock, gravel, timber, rust and paint have normal maps. Skin and bone borrow the rusty metal colour map for the creature and have none, so the creature does not get metal bumps.

## Testing

- Unit tests: mip sizes and values, including non-square and odd sizes; linear colour averaging; vector averaging of normals; tangent direction and handedness, mirrored and degenerate; batches sharing equal normal maps and leaving unmapped surfaces byte for byte as before.
- `tests/normal_maps.rs`: a ridge lit from +X and from +Y brightens the facing side, with plain, mirrored and quarter-turned UVs and yawed and rolled instances, loaded from a GLB built in the test.
- `tests/surface.rs`: a minified checker stays grey under filtering; the window cache follows a change of sampling.
- Existing goldens and scenarios, unchanged.
- Before and after renders from `examples/mine_shot.rs`.

## Limits

- The sampler filters encoded bytes and the shader decodes afterwards. HPL3 decodes before filtering. Matching it means sRGB texture formats, whose curve is not the 2.2 power the goldens were recorded with.
- Mip values come from `powf`, so another platform's maths library could round a texel differently.
- A surface seen at a grazing angle to a light shows dark grain where the map turns texels away from it.
- Specular maps, which the item 4 design placed alongside normal maps, are not part of this item.
