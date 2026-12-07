# Chrome Hero

A Rust ray tracer lit by a real HDR photograph of the sky (image-based lighting). A gold sci-fi helmet,
a matte floor and a glass ball pick up reflections, refraction and shadows from the environment map.
CS 116A final project, **Project G: image-based lighting with HDR environment maps**. Solo project by Minh Long Hang.

> **TODO (student):** put the hero image here: `![hero](images/hero.png)`

## Build and run

You need Rust (https://rustup.rs). Everything below runs from the repository folder, with forward slashes in paths.

```
cargo test                      # 103 tests, should all pass
cargo run --release             # the four original point-light (Blinn-Phong) renders
cargo run --release -- preview assets/goegap_1k.hdr
```

Main command (importance sampling and all CPU cores are the defaults):

```
cargo run --release -- ibl assets/goegap_1k.hdr --scene helmet --model assets/helmet/helmet_parts3.obj \
    --spp 256 --width 1920 --height 1080 --out images/hero.png
```

Options: `--scene spheres|placeholder|helmet`, `--model file.obj`, `--model-yaw degrees`, `--spp N`,
`--width N`, `--height N`, `--exposure X`, `--yaw degrees` (spins the sky), `--clamp 20|off`,
`--sampling cosine|importance`, `--bvh on|off`, `--threads N`, `--lighting hdr|points`,
`--glass-ball on|off`, `--out file.png`. Make the `images` folder first (`mkdir images`).

### Reproducing the required images

| Image | Commands |
| --- | --- |
| Hero | the main command above |
| Before (point lights) | `cargo run --release -- ibl assets/goegap_1k.hdr --scene helmet --model assets/helmet/helmet_parts3.obj --lighting points --width 1920 --height 1080 --out images/before.png` |
| After (HDR lighting, same camera) | the main command above, with `--out images/after.png` |
| Bug image: fireflies | `... --spp 16 --sampling cosine --clamp off --out images/fireflies_raw.png` |
| Bug "fix" steps | `... --spp 16 --sampling cosine --out images/fireflies_clamped.png`, then `... --spp 16 --sampling importance --out images/fireflies_importance.png` |
| Noise measurement | render `--spp 1024 --out images/reference.png`, then `cargo run --release -- compare images/reference.png images/fireflies_raw.png images/fireflies_clamped.png images/fireflies_importance.png` |
| BVH timing | `... --spp 2 --width 160 --height 120 --threads 1 --bvh on`, and again with `--bvh off` |

(`...` stands for `cargo run --release -- ibl assets/goegap_1k.hdr --scene helmet --model assets/helmet/helmet_parts3.obj`.)

## Lectures this builds on and where the technique lives

| Lecture | Technique | File |
| --- | --- | --- |
| Image-Based Lighting | direction to (u, v), bilinear lookup, HDR values above 1 | `src/envmap.rs` |
| Image-Based Lighting | exposure, Reinhard tone mapping, gamma | `src/tonemap.rs` |
| Image-Based Lighting | importance sampling of the map (luminance times sin theta) | `src/envsampler.rs` |
| Sampling | seeded random numbers, cosine-weighted directions, jitter, multiple importance sampling | `src/sampling.rs`, `src/trace.rs`, `src/render.rs` |
| Refraction | reflect, refract, Fresnel (Schlick), total internal reflection | `src/refract.rs`, `src/trace.rs` |
| Meshes and Mesh Rendering | triangles, OBJ with named parts, normals, placement | `src/mesh.rs`, `src/objreader.rs`, `src/scenes.rs` |
| Bounding volume hierarchies | median-split BVH | `src/bvh.rs` |
| Earlier lectures | camera, spheres, planes, Blinn-Phong, hard shadows | `src/camera.rs`, `src/sphere.rs`, `src/plane.rs`, `src/material.rs` |

## Assets and credits

| Asset | Source | License |
| --- | --- | --- |
| `assets/venice_dawn_1_1k.hdr` | Poly Haven, Venice Dawn 1 | **TODO: copy author and license from its page** (Poly Haven assets are CC0) |
| `assets/goegap_1k.hdr` | Poly Haven, Goegap | **TODO: copy author and license from its page** |
| `assets/helmet/wirefamerender.obj` and the parts file made from it | "lowpoly scifi helmet Free low-poly 3D model" by aaakunkun, CGTrader, downloaded Dec 6, 2026 | **TODO: page URL and license text** ("Royalty Free License (no AI)") |

The helmet's own textures and `.mtl` file are not used. Materials are assigned in code, per named part:
the shell is a gold-tinted mirror, the dome and the mouth plate are matte dark gray.
`tools/prepare_helmet.py` triangulates the model and splits it into the parts `shell`, `dome` and
`mouth_black` by height. **TODO: add that script to the repository.**

## Measurements

State the conditions with every number (the handout requires it).

| What | Result | Conditions |
| --- | --- | --- |
| BVH on versus off | 0.1 s versus 19.8 s (about 200 times faster) | placeholder helmet, 15,200 triangles, 160x120, 2 samples per pixel, 1 thread, cosine sampling. **TODO: CPU model, and repeat on the real helmet (4,324 triangles)** |
| Multi-core rendering | **TODO** | 1 thread versus all threads, same scene and settings |
| Noise: cosine versus importance sampling | **TODO: output of the `compare` command** | Goegap map, 16 spp, against a 1024 spp reference |

## References

1. P. Debevec, "Rendering synthetic objects into real scenes: bridging traditional and image-based graphics with global illumination and high dynamic range photography," SIGGRAPH 1998.
2. E. Reinhard, M. Stark, P. Shirley and J. Ferwerda, "Photographic tone reproduction for digital images," ACM Transactions on Graphics 21(3), 2002. https://doi.org/10.1145/566654.566575
3. J. F. Blinn and M. E. Newell, "Texture and reflection in computer generated images," Communications of the ACM 19(10), 1976.
4. P. Debevec and J. Malik, "Recovering high dynamic range radiance maps from photographs," SIGGRAPH 1997.
5. E. Veach and L. Guibas, "Optimally combining sampling techniques for Monte Carlo rendering," SIGGRAPH 1995 (the multiple importance sampling in `src/trace.rs`).
6. S. Marschner and P. Shirley, Fundamentals of Computer Graphics (course textbook).
7. M. Pharr, W. Jakob and G. Humphreys, Physically Based Rendering: From Theory to Implementation.

**TODO: check every citation against the original (authors, venue, year, pages, DOI) before submitting, and be ready to say what each one contributed.**

## Known limits

- The renderer reads triangle OBJ files only. It ignores `.mtl` files and textures.
- The border between the helmet's dome and shell follows triangles (it is cut by height), so it is slightly jagged.
- Glass is clear or tinted; there is no absorption with thickness, no dispersion and no caustics.

## Process

**TODO (student): state how you worked.** For example: planned with a written spec, then plan, then tests, then code;
code was written with help from an AI assistant (Claude), and I can explain every line.

Video: **TODO (link)**. Poster: **TODO**. Who built what: solo project, all work mine.
