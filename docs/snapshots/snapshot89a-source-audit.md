# snapshot89a immutable-source audit

Read-only audit of the fixed snapshot, not the moving workspace. No Cargo, tests, native game, index modification, commit or push.

- Manifest SHA256: `7858aa99370e2527d50373766009191f958e7b00e17729f699abfa0276b40b27`.
- Source files: **1664**; SHA mismatches 0, missing 0, unlisted 0.
- Published parent: `a6fb437c2666e75ffa4b1f0d81179d919ea4e7f7`; tree `648ce255a41a2d31dbabbfe910d32c8daa5b3df6`.
- Source delta: **28 modified, 3 added, 0 removed**. Exact lists are in the JSON report.
- Relative to diagnostic89, exactly the two declared observation overlays changed: desktop `inspection.rs` and `main.rs`.
- All 554 vendor blobs including the lock match the published parent. Reuse the prior audit of 553 locked FreeType source files; no full upstream rescan.
- Five license provenance entries match their recorded SHA256 and parent blobs. The frozen native LICENSE was read from snapshot89a; remaining license texts/provenance should be inherited unchanged from the exact published parent.
- Current fixed source audit passed: **True**. This is byte/scope/provenance evidence, not gameplay or UI approval.
