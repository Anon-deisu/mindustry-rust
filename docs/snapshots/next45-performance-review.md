# Process performance feature: read-only acceptance review

## Result
The Windows implementation meets the requested design: Settings -> Developer -> process performance statistics, with current-process OS counters sampled by an independent worker rather than game/FPS counters. No new concrete Windows requirement omission was found in the inspected source. Visual acceptance is still open. No game, Cargo, smoke program, or test was run for this review. No source was modified.

## Source evidence
- `crates/mindustry/src/ui/dialogs/settings_menu_dialog.rs:133,151,484`: Chinese/English title and explanation; developer-category checkbox, default false, using existing settings persistence. UTF-8 source is correct; PowerShell default text decoding initially displayed mojibake, not a source defect.
- `crates/desktop/src/main.rs:1545`: synchronizes the setting before simulation update, including menu/paused states.
- `crates/desktop/src/process_metrics.rs:65,100,117`: enable starts a named thread and fresh baseline; disable wakes its channel and joins the same worker; Drop invokes shutdown. A disconnected channel means an already-exited worker, then join still runs.
- `process_metrics.rs:138,167`: monotonic Instant deltas; worker sleeps on recv_timeout for one second independent of simulation. First differential CPU/I/O sample remains absent and UI says Sampling, not a fabricated zero. Cadence is one-second waits plus OS-query duration, not a hard real-time clock.
- `process_metrics.rs:292,325-371`: current PID and pseudo-handle only; thread snapshot counts entries belonging to that PID. CPU uses GetProcessTimes kernel+user delta divided by elapsed wall time and all active logical CPUs. 100% means total-machine logical CPU capacity, not one core. Working set is resident process memory; PrivateUsage is private committed bytes, not resident private memory. Read/write are process transfer rates including cached/device I/O, not physical disk rates. UI uses MiB/KiB per second with those labels.
- `crates/desktop/src/performance_overlay.rs:24,34`: transitions only, explicit Failed status on sampling errors, no fabricated counter values. UI copies latest completed sample; OS queries stay on worker. Separate DrawList avoids caller drawing-state mutation.
- `crates/desktop/src/native_ui_scene.rs:513`: one overlay call shared before normal/planet rendering branch.
- Non-Windows backend explicitly returns Unsupported. It has not been implemented for Linux/macOS/mobile; this review accepts only the current Windows environment. GPU usage is not collected; the user did not specify a GPU counter requirement.

## Existing runtime evidence checked, not repeated
- `process-metrics-smoke.rs` and `process-metrics-smoke.log`: standalone real process sample PID 48768, 32 logical CPUs, CPU 0.138511%, working set 4,820,992 bytes, private committed 741,376 bytes, 5 threads. Program checks same PID, established differential sample, positive thread count, then disable and Disabled state. Shutdown confirmation is present. This is not independent numerical benchmarking of Windows counters.
- `native44a-performance-run.json`: actual native input run exited 0, EXE SHA256 b3a90d2fc81b13cceb167b8024e9d028b0b2a969d1d425464bf61574015b7ab1. Settings readback records process-performance-stats=true.
- `native44a-performance-off-run.json`: subsequent physical input run exited 0; settings readback records false. These two runs establish persisted UI toggling, not an instrumented observation of the game sampler thread count after disable. The shared shutdown implementation is separately established by the smoke run and source.
- Current files exactly match verified snapshot44a SHA256: process_metrics.rs `7bba57839505a620897c17d81249a2fb7feff9548ea3280004777596b785877a`; performance_overlay.rs `0ed95677872921ba63f4f5cafd7497bf08d9f1febd14a56e0dbd3454e9bb6933`; settings_menu_dialog.rs `15b48f783ce0acc50f06ef91bd8dc20bcff515ff8e29bfd799983a541b5fbae5`.

## Visual status
Attempted tools.view_image on `native44a-performance-final.png` and forwarded returned image_url through image(). Tool completed without showing a visible image in this agent context. The panel text, placement, clipping and actual visible sample values therefore have NOT been visually approved. File existence or successful process exit is not substituted for image inspection.
