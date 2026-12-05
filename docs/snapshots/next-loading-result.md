# Real startup completion and loading-frame observation

## One-build handoff

Use `next-loading-combined-overlay/` with `next-loading-combined-manifest.json` on a separate copy of `diagnostic106-src`. The manifest records each of the five base and output SHA256 values and zero-based half-open text-change ranges. `diagnostic106-src` and its manifest remain unchanged. The five current live files equal the combined outputs byte for byte.

The combined output already includes both layers below and the final resize; apply it once.

- A: `next100-startup-final-overlay/` and `next100-startup-final-manifest.json` contain the existing startup completion hunks: same native Rc handles, original Settings at actual task boundaries, cancellation/error ownership, loading TechFont DPI, post-await final size/scale, GPU ping-pong, and original scene batch order.
- B: `next-loading-capture-overlay/` and `next-loading-capture-manifest.json` add only the loading inspection configuration, framebuffer readback, and help entry over A.
- `next100-startup-handoff-resize.patch` / corresponding overlay and manifest isolate the requested final-size/scale hunk against 106. It is already included in A and combined.

## Capture interface

```text
--capture-loading <directory>
```

This flag observes the initial real startup only. Each naturally rendered loading frame is read once after `LoadRendererGpu::render` completes and before the same surface's `swap_buffers` call. The GPU has already drawn the final composited image to the default framebuffer. Readback uses RGBA pixels and vertical flipping, then writes:

```text
loading-00-settings.png
loading-00-settings.json
...
loading-31-complete.png
loading-31-complete.json
```

Stage numbers are actual zero-based queue indices. Fast tasks can share the existing 50 ms update budget and therefore have no image. Captures neither request extra renders nor wait for named stages. The fixed 31-task queue permits at most 32 PNG/JSON pairs, including completion. Zero-sized windows retain the existing no-draw behavior.

Each JSON records the real stage index/name, completed/remaining/total task counts, framebuffer dimensions, actual window/UI scale, elapsed milliseconds, and every queued descriptor's index, name, type, and completed/current/queued status. `remaining_tasks` includes the current task. Capture I/O errors return through the existing loading error path.

Ordinary Application `frames`, `--frames`, and `--capture` retain their existing logic. Loading inspection does not read or change the Application frame counter.

## Changed files

| Path | Scope |
| --- | --- |
| `crates/desktop/src/main.rs` | Startup ownership/settings handoff and the new help entry |
| `crates/desktop/src/startup_launcher.rs` | Existing startup completion; final resize; real loading capture |
| `crates/desktop/src/load_renderer_gpu.rs` | Existing source ping-pong completion |
| `crates/mindustry/src/graphics/load_renderer.rs` | Existing immediate mesh / buffered circle ordering |
| `crates/desktop/src/desktop_launcher.rs` | Optional `capture_loading` configuration and flag |

No AI or Consumer migration is included. Existing renderer/font/planet/camera/module files required by startup already match 106 and need no overlay.

## Verification

- `next-loading-parse.json`: all five exact output files passed `rustfmt --emit stdout --config skip_children=true`, exit 0; source bytes unchanged.
- `next-loading-source-contract-review.md` / `.json`: independent read-only contract/hash review, including the final `remaining_tasks` metadata naming correction.
- Cargo, tests, native execution, and Git were not run by this task. The root owns the single combined build and actual startup acceptance.
