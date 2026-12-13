# Native115b baseline/cache route: FAILED before first frame

The final115b fixed source and EXE passed check/build, but the first authorized native route failed during initial map startup. No second Planet route was run.

- Immutable manifest `1564cd82eefc772a04382b9ed0080823e670b6d77fb68477f7de2864d09986c8`, all1790 files verified.
- EXE `2668167bf8581039357d0ae239a30eaa8b60743e94bbfc13f1a00fe1c6f86936`.
- PID **53412**, start `2026-12-05T07:04:54.644514+00:00`, end `2026-12-05T07:06:35.855700+00:00`, natural **exit101**.
- Original840-frame maze actions were preserved exactly. Root approved an appended CopperWall cache build/demolish segment, giving intended1100frames. No input trace or requested screenshot was reached.

## Actual failure

```text
thread 'main' (3112) panicked at crates\mindustry\src\core\simulation_events.rs:321:67:
called `Option::unwrap()` on a `None` value
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

The actual compiled source line321 is `minimap: self.services.minimap.as_deref_mut().unwrap(),` inside non-headless `TileRenderContext` construction. The log's last successful stage is OpenGL/fonts/sprites/menu initialization, before the first-native-frame announcement. There are **0 InputTrace/UiTrace records**, **0 actual screenshots**, and **0 saved games**. This run proves none of the intended cache/build/save behaviors.

The panicked process was observed still alive briefly and termination permission was requested. It exited naturally101 before that permission arrived; no forced termination command was executed. Native process count subsequently returned0, and the original runner session was collected.

## Preserved artifact and next action

Root installed114c remained SHA `f91bc40dbf4258542c7ecaca2ac7d589ed06273c617b6a6571f2cf741d06fda8`. Current bundled artifact was not changed. The second approved Planet160 route was not launched because the first failed. No source edit, Cargo/tests/Git, direct World injection, retry or root replacement occurred. Root assigned the real startup render-service owner to correct the missing actual host context, not skip the event.

Evidence: `native115b-acceptance.json`, `native115b-cache-run.json`, `native115b-cache-profile-state.json`, original events/preparation and stdout/stderr.
