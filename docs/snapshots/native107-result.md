# Native107 startup acceptance: failed

- Fixed executable: `snapshot107-bin/Mindustry.exe`, SHA256 `e38404b99b696166018acb692438ce899a138dbb1261420e6054861df0969d34`.
- Fixed source manifest: `snapshot107-src.json`, SHA256 `d4da7ed02d494613c1ca22c909a05f7410eabec072f177018badab49ae6b589a`.
- Build exit: **0**, recorded in `build107-exit.txt`.
- Actual game launches: **1**. PID **28264**, `2026-12-05T03:27:13.342169+00:00` to `2026-12-05T03:27:16.990116+00:00`.
- Natural abnormal exit: **3221225725 / 0xc00000fd** (Windows stack overflow). No termination was requested.

## Observed failure

Original stderr ends with:

```text
thread 'main' (49196) has overflowed its stack
```

The initial real startup produced two framebuffer PNG/JSON pairs, then failed. No final menu PNG exists. The save/build/demolish/reset/load scenario was **not run**; its separate profile remains empty. No repeated launch occurred.

| Stage | Completed / total | Remaining | Elapsed | Actual framebuffer |
| --- | --- | --- | --- | --- |
| 0 settings | 0 / 31 | 31 | 35 ms | 1350 x 1050, window scale 1.5, UI scale 1 |
| 2 tech | 2 / 31 | 29 | 201 ms | 1350 x 1050, window scale 1.5, UI scale 1 |

`tech` is the last **captured** stage, not a proven location of the stack overflow: the natural 50 ms task budget may execute several further tasks between draws.

## Actual rendering provenance

The fixed source runs `scene.draw -> gpu.render -> capture_frame -> swap_buffers` at `startup_launcher.rs:184-190`. The GPU binds the default framebuffer and submits the final compositing draw at `load_renderer_gpu.rs:675-681`; capture then reads RGBA pixels and vertically flips them before writing PNG. The images are real startup framebuffer observations, not generated or assembled illustrations. Capture occurs **before** the same surface's swap, not after it.

The queue contains 31 tasks. Fast stages may share the update budget and have no screenshot; `--frames 5` applies to the subsequent Application loop and does not request five loading frames. The five-file overlay count is unrelated to image count.

Viewed images show the actual gold grid/diamond scene: settings has the dark outlines and central empty black band; tech has bloom and central chevrons. No text is visible in these frames while the font task has not completed. Full startup/menu visual acceptance is **failed** because startup does not complete.

## Evidence

- `native107-startup-run.json`: exact argv, fixed source/EXE/build hashes, PID, timestamps, natural exit, stdout/stderr/capture/profile hashes.
- `native107-loading/loading-00-settings.png` and `.json`.
- `native107-loading/loading-02-tech.png` and `.json`.
- `native107-startup.stderr.log`: untouched capture records and stack-overflow message.
- `native107-acceptance.json`: full evidence hashes, observed stages, read-only source contract and unrun save status.
- `native107-preparation.json`: initial empty isolated profiles and unchanged baseline input actions (output prefix replacement only).

The runner's first Python preflight stopped before process creation because the build exit is stored in `build107-exit.txt`, not in the build JSON. Reading the existing exit artifact corrected the gate; there was still exactly one game launch. No source edits, Cargo/tests, Git, direct state injection or root EXE replacement occurred. The native execution slot is released.
