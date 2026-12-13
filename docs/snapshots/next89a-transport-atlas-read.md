# next89a transport CPU atlas review

## Result

The 86 original fixture PNGs independently match every manifest PNG SHA256, raw RGBA SHA256, 32 x 32 size and opaque-pixel count.

All seven actual runtime CPU atlas crops are 32 x 32. Their full raw RGBA hashes differ from the original PNGs because transparent RGB values have undergone the ordinary two-iteration atlas bleed. Every alpha byte and every nontransparent source pixel is identical. Every actual crop also matches the complete output of the frozen source-equivalent two-iteration bleed, byte for byte.

| Region | Original opaque pixels | Changed transparent RGB pixels | Changed alpha pixels | Changed visible RGBA pixels | Full RGBA matches normal bleed |
| --- | ---: | ---: | ---: | ---: | --- |
| item / prism-conveyor-0-0 | 808 | 216 | 0 | 0 | yes |
| item / prism-armored-conveyor-0-0 | 808 | 216 | 0 | 0 | yes |
| liquid / prism-liquid-block-top | 330 | 394 | 0 | 0 | yes |
| liquid / prism-conduit-top-0 | 330 | 394 | 0 | 0 | yes |
| liquid / prism-armored-conduit-top-0 | 330 | 394 | 0 | 0 | yes |
| liquid / prism-liquid-junction | 824 | 200 | 0 | 0 | yes |
| liquid / prism-liquid-router | 330 | 394 | 0 | 0 | yes |

## Source and actual runtime evidence

Frozen source: target/verification/snapshot89a-src/crates/desktop/src/mod_atlas.rs:68-126 performs iterative RGB propagation into transparent pixels; alpha remains unchanged. Lines 291-305 load each ordinary Mod PNG, call bleed(&mut image, 2) for linear non-pregenerated sprites, then pack its canonical name. This is RGB bleed, not premultiplication. Actual AtlasTrace entries show fixed_linear=Some(true) and pixel_source=published_cpu_crop gpu_readback=false.

next89a-transport-atlas-read.json retains the seven source/crop PNG hashes, original/actual/bleed RGBA hashes, difference counts and original AtlasTrace lines. The source-equivalent operation was performed only in memory for comparison; no images, fixture inputs or game source were written. Actual crop RGBA hashes match their runtime trace hashes.

Acceptance covers published CPU atlas region content and normal sprite-loading transformation. GPU framebuffer appearance is a separate observation.
