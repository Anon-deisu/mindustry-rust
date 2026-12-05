# Loading capture source-contract review

Result: **PASS**. Read-only source review; only this report and its JSON evidence were written.

## Identity and hashes

- The five combined-overlay files match their manifest hashes and are byte-identical to the five live source files.
- The same five diagnostic106-src files retain their original frozen-manifest hashes; diagnostic106-src.json also retains the combined manifest's recorded base hash.
- The three B capture-overlay files match the updated B manifest and their combined-overlay counterparts.
- No snapshot or source files were modified during this review.

## Contract

- The same main-thread future retains the actual World, UI, Application, Settings and native handles across loading awaits.
- Capture reads the real default framebuffer after the loading GPU draw and before swap_buffers.
- Only initial startup is captured. Each actual stage can render at most once; finish renders once: 31 real tasks, at most 32 PNG/JSON pairs.
- Metadata uses the real task queue, current index/name, completed count and task statuses. Capture introduces no stage advancement, requested render or stage wait.
- Existing Application --frames and --capture logic is unchanged.
- Final UI resize reads the actual current window dimensions and scale after all loading awaits.
- Combined source changes contain the declared startup/render leaves and capture hook, not AI or Consumer migration hunks.

## Resolved finding

The previous queued_tasks label included the current task, unlike tasks[].status == "queued". It is now remaining_tasks with format argument remaining; the value remains tasks.len() - completed. Live, B and combined launcher copies contain the corrected field.

## Final hashes

- Combined manifest: `f871076233acfb59b614716c5201f9b187064cede0afe758355c5db8a71033bc`
- Capture manifest: `802d8f3bffbac823ecd619948ca9f59277c3270dc0c933de1b27b393ac3f9595`
- Startup launcher (live / B / combined): `2d063b64ba2e7339bc50ea2a6077a5c42a714091fae39df36b64ae033fa337bc`

| File | Combined SHA-256 |
| --- | --- |
| `crates/desktop/src/main.rs` | `7c10e03418596b60c91a574ba3a9472b8c7cbd5f0ac7e1be6883cb0ea073caf4` |
| `crates/desktop/src/startup_launcher.rs` | `2d063b64ba2e7339bc50ea2a6077a5c42a714091fae39df36b64ae033fa337bc` |
| `crates/desktop/src/load_renderer_gpu.rs` | `6041637031f7b6189ca9745a5a7effbee7513fb66d7f1cbce563580b808710ec` |
| `crates/mindustry/src/graphics/load_renderer.rs` | `f5fc1d9fc34e46c6d3572425400e80470c20b91e0f5dc9f8d70cf6389ee2c45e` |
| `crates/desktop/src/desktop_launcher.rs` | `4597cbdb34aeab02c12448c8369384da0657289a158cfb733b2d5bb55f6861b8` |

No Cargo, tests, native execution or Git commands were run.
