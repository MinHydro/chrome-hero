# Chrome Hero

A Rust ray tracer lit by a real HDR photograph of a desert (image-based lighting). A textured sci-fi helmet
reflects the sky and the ground, and every surface picks up its light from the environment map: mirror
reflections, glass refraction and diffuse light, with importance sampling of the map.
CS 116A final project, **Project G: image-based lighting with HDR environment maps**. Solo project by Minh Long Hang.

![Chrome Hero: a sci-fi helmet lit only by a desert HDR map](images/hero.png)

*Hero image: the helmet is lit only by the Goegap HDR map (no point lights). The metal parts mirror the sky and the ground.*

## Before and after

| Before: point lights and Blinn-Phong | After: HDR image-based lighting (same scene, same camera) |
| --- | --- |
| ![before](images/before.png) | ![after](images/hero.png) |

The "before" image is the original renderer: two point lights, hard shadows, and a gray room. Mirror metal cannot
be shown, so it becomes ordinary shiny gray. In the "after" image the whole environment lights the helmet, and
the shiny parts reflect it.

## Bug image: fireflies

With a tiny, very bright sun in the map, most random paths miss it, and a few hit it and become white dots.

| Raw (cosine sampling, no clamp) | Clamp 20 (cosine sampling) | Importance sampling (the fix) |
| --- | --- | --- |
| ![raw](images/fireflies_raw.png) | ![clamped](images/fireflies_clamped.png) | ![importance](images/fireflies_importance.png) |

All three: 640x480, 16 samples per pixel, same camera. Clamping limits the bright samples but also removes light.
Importance sampling aims rays at the bright part of the sky, so the sun is found directly and the picture is
correctly lit. Multiple importance sampling (`src/trace.rs`) keeps the sun from being counted twice.

## Glass, mirror and matte in the HDR

![matte, chrome and glass balls lit by the desert HDR](images/spheres.png)

The same lighting on a matte red ball, a chrome ball and a glass ball. The chrome ball mirrors the desert and its
neighbors, the glass ball flips the horizon (refraction, index 1.5, Fresnel reflection at the edges), and all three
cast sun shadows. 1920x1080, 128 samples per pixel.

## Measurements

Hardware: Intel Core i5-12500H (16 threads), Windows. Scene: the textured helmet (4,324 triangles) lit by the
Goegap HDR map, importance sampling.

| What | Result | Conditions |
| --- | --- | --- |
| BVH on versus off | 0.1 s versus 4.6 s (about 46 times faster) | 160x120, 2 samples per pixel, 1 thread. The timer has 0.1 s resolution, so the ratio is approximate |
| Multi-core rendering | 5.1 s with 1 thread versus 0.6 s with 16 threads (about 8.5 times faster) | 640x480, 16 samples per pixel, BVH on, same scene and settings. The 16 threads are 4 performance cores with hyper-threading plus 8 efficiency cores, so less than 16 times is expected |
| Noise (RMSE against the reference, lower is better) | cosine, no clamp: **16.18**; cosine, clamp 20: **16.12**; importance: **5.02** | 640x480, 16 samples per pixel, 0 to 255 scale, reference = 1024 samples per pixel with importance sampling |
| Brightness lost (mean offset against the reference) | cosine, no clamp: -5.93; clamp 20: -5.94; importance: -0.33 | same images. A negative number means the image is darker than the reference |

Importance sampling has about 3.2 times lower error than cosine sampling. Clamping the bright samples changes the
error very little and does not bring back the missing light, because most paths never find the sun at 16 samples.
Importance sampling finds the sun directly.

Two caveats. The reference itself uses importance sampling, so the comparison shows that both methods converge to
the same answer; the clamp is deliberately biased. And the offsets are measured in display space, after tone
mapping, where very bright samples saturate and cannot make up for the many dark pixels.

## Build and run

You need Rust (https://rustup.rs). Everything below runs from the repository folder, with forward slashes in paths.

```
cargo test                      # 118 tests, should all pass
cargo run --release             # the four original point-light (Blinn-Phong) renders
cargo run --release -- preview assets/goegap_1k.hdr
mkdir images                    # the folder the renders are saved to
```

Hero command (importance sampling and all CPU cores are the defaults):

```
cargo run --release -- ibl assets/goegap_1k.hdr --scene helmet --model assets/helmet/helmet_parts3.obj \
    --albedo assets/helmet/hell_Albedo.png --metalness assets/helmet/hell_Metalness.png --floor off \
    --spp 256 --width 1920 --height 1080 --exposure 1.5 --out images/hero.png
```

Options: `--scene spheres|placeholder|helmet`, `--model file.obj`, `--model-yaw degrees`, `--spp N`,
`--width N`, `--height N`, `--exposure X`, `--yaw degrees` (spins the sky), `--clamp 20|off`,
`--sampling cosine|importance`, `--bvh on|off`, `--threads N`, `--lighting hdr|points`,
`--glass-ball on|off`, `--albedo color.png`, `--metalness metal.png`,
`--floor on|off` (off = no gray floor, so the HDR sky and ground stay visible), `--out file.png`.

Without `--albedo` and `--metalness` the helmet uses simple materials set in code (a gold mirror shell with
dark matte dome and mouth plate), which is also how the helmet looked before texture mapping was added.

### Reproducing the images

`BASE` below stands for this command:

```
cargo run --release -- ibl assets/goegap_1k.hdr --scene helmet --model assets/helmet/helmet_parts3.obj \
    --albedo assets/helmet/hell_Albedo.png --metalness assets/helmet/hell_Metalness.png --floor off
```

| Image | Commands |
| --- | --- |
| Hero (the "after" image) | the hero command above |
| Before (point lights, same camera) | `BASE --lighting points --width 1920 --height 1080 --out images/before.png` |
| Bug image: fireflies | `BASE --spp 16 --sampling cosine --clamp off --out images/fireflies_raw.png` |
| Bug "fix" steps | `BASE --spp 16 --sampling cosine --out images/fireflies_clamped.png`, then `BASE --spp 16 --sampling importance --out images/fireflies_importance.png` |
| Noise comparison against a reference | `BASE --spp 1024 --out images/reference.png`, then `cargo run --release -- compare images/reference.png images/fireflies_raw.png images/fireflies_clamped.png images/fireflies_importance.png` |
| Glass, mirror and matte balls in the HDR (`images/spheres.png`) | `cargo run --release -- ibl assets/goegap_1k.hdr --scene spheres --spp 128 --width 1920 --height 1080 --out images/spheres.png` |

## Lectures this builds on and where the technique lives

| Lecture | Technique | File |
| --- | --- | --- |
| Image-Based Lighting | direction to (u, v), bilinear lookup, HDR values above 1 | `src/envmap.rs` |
| Image-Based Lighting | exposure, Reinhard tone mapping, gamma | `src/tonemap.rs` |
| Image-Based Lighting | importance sampling of the map (luminance times sin theta) | `src/envsampler.rs` |
| Sampling | seeded random numbers, cosine-weighted directions, jitter, multiple importance sampling | `src/sampling.rs`, `src/trace.rs`, `src/render.rs` |
| Refraction | reflect, refract, Fresnel (Schlick), total internal reflection | `src/refract.rs`, `src/trace.rs` |
| Meshes and Mesh Rendering | triangles, OBJ with named parts, normals, placement | `src/mesh.rs`, `src/objreader.rs`, `src/scenes.rs` |
| Texture Mapping | texture coordinates per corner, interpolated like normals, bilinear lookup, sRGB decoding, metalness map | `src/texture.rs`, `src/mesh.rs` (`surface_material`), `src/objreader.rs`, `src/trace.rs` |
| Bounding volume hierarchies | median-split BVH | `src/bvh.rs` |
| Earlier lectures | camera, spheres, planes, Blinn-Phong, hard shadows | `src/camera.rs`, `src/sphere.rs`, `src/plane.rs`, `src/material.rs` |

## Assets and credits

| Asset | Source | License |
| --- | --- | --- |
| `assets/goegap_1k.hdr` | "Goegap" HDRI by **Greg Zaal**, Poly Haven (https://polyhaven.com/a/goegap) | CC0 |
| `assets/venice_dawn_1_1k.hdr` | "Venice Dawn 1" HDRI, Poly Haven (https://polyhaven.com/a/venice_dawn_1) | CC0 |
| `assets/helmet/wirefamerender.obj` and the files made from it | "lowpoly scifi helmet Free low-poly 3D model" by **aaakunkun**, CGTrader (https://www.cgtrader.com/designers/aaakunkun?utm_source=credit&utm_source=credit_item_page), downloaded Dec 6, 2026 | Royalty Free License (no AI), as shown on the model's page |
| `assets/helmet/hell_Albedo.png`, `assets/helmet/hell_Metalness.png` | texture maps from the same CGTrader model (they are packed inside its `.blend` file; extracted as PNG) | same as the model |

Helmet preparation: the downloaded OBJ has quads and larger faces, and the renderer reads triangles only.
`tools/prepare_helmet.py` triangulates it and splits it into the parts `shell`, `dome` and `mouth_black` by height
(`helmet_parts3.obj`). The `.mtl` file is not read. Roughness and normal maps are not used.

## References

1. P. Debevec, "Rendering synthetic objects into real scenes: Bridging traditional and image-based graphics with global illumination and high dynamic range photography," SIGGRAPH, 1998.
2. E. Reinhard, M. Stark, P. Shirley and J. Ferwerda, "Photographic tone reproduction for digital images," ACM Transactions on Graphics 21(3), 2002. https://doi.org/10.1145/566654.566575
3. J. F. Blinn and M. E. Newell, "Texture and reflection in computer generated images," Communications of the ACM 19(10), 1976.


## Known limits

- The renderer reads triangle OBJ files only. It ignores `.mtl` files. Textures come only from `--albedo` and `--metalness`; roughness and normal maps are not used, so the metal looks sharper than in Blender.
- With `--floor off` nothing catches the helmet's shadow, so it floats; the gray floor is the alternative but it hides the HDR ground.
- Glass is clear or tinted; there is no absorption with thickness, no dispersion and no photon-mapped caustics (light focused through glass is found only by random bounces, so it is noisy). The helmet itself has no glass; glass is shown in the sphere scene.
- The border between the helmet's dome and shell (used when no textures are given) follows triangles, so it is slightly jagged.

## Process

I planned the project with a written spec first, then a plan, then tests, then code. The code was written with help
from an AI assistant (Claude). I ran the tests myself (118 pass), chose the scenes and settings, checked every
image, and I can explain every line of the code. The measurements and images in this README were made on my own
machine with the commands listed above.

[Video](https://drive.google.com/file/d/1a-SL4-1VZkuz6hA-_MucOb0ZqMr0T1oa/view?usp=sharing). [Poster](https://drive.google.com/file/d/1gLMtBnefEjro-rfZ1CDcQbLldYNtAOFH/view?usp=sharing). Who built what: solo project, all work mine.
