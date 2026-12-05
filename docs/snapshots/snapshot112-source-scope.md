# Snapshot112 fixed-source implementation and native scope

Read-only review of `target/verification/diagnostic112-src`, for publication after snapshot109b (`a2d85fdf19aa9f53f011a041f24a2fb2f90b3dfb`). Only this report and its companion JSON were written. No source/candidate edits, Cargo, tests, native process or Git command were run. Existing native evidence was read, not rerun; no full upstream/vendor or duplicate full native audit was performed.

## Exact checkpoint

- Manifest SHA256: `d21bd6ae92f55dc7c89e1b6e5242d3102f679e35b11822a87ae0de571e07670c`.
- Frozen: `2026-12-05T03:40:51.593463+00:00`;1,752 source/Cargo/vendor paths.
- Relative to109b:10 added,254 modified,0 deleted paths. These are source-path counts, not functionality-completion percentages.
- The fixed112 offline/locked workspace check and desktop build both exited0; error records are empty. Build success is not a feature-by-feature runtime result.
- All eight accepted109b new-UI icon source files are byte-identical in112. `desktop/startup_launcher.rs` is also byte-identical. The112 run did not repeat editor navigation or loading-stage captures.109b editor and109a loading acceptance remain separately dated records.

The implementation boundary is the fixed manifest and actual source, not task numbering or the present working tree.

## Implementation present in fixed112

The following concrete frozen call paths and types were read and checked against the manifest. Their presence and compilation are separate from the single native baseline described below.

| Area | Fixed112 implementation evidence | Dedicated behavior not established by the baseline |
|---|---|---|
| Original-reference automatic targets | `entities/units/ai_controller.rs:90-91` stores target/bomber-target as `WeaponTargetRef`; `weapon_mount.rs:12-15,93` carries UnitRef, BuildingRef or EntityHandle. `weapon_target.rs` resolves the original target through the real worlds. This is newer than109b's old target-ID representation. | Every AI controller, retarget/removal/replacement case, point-defense and repair weapon scenario. |
| Shared Consumer ownership | `consumer_ref.rs` owns `Rc<RefCell<Consumer>>`; `world/block.rs:49-54` retains ConsumerRef for power and the declared/optional/nonoptional/update arrays. The provider contains real efficiency/update/trigger paths; `retained_objects.rs` scans shared Consumer allocations. | All consumption/booster filters, dynamic producer requirements, reflected mutation, lifecycle and UI predicates. |
| UnitGroup membership and lifecycle | `entities/unit_group.rs` defines the UnitRef-based EntityReferenceGroup and original-reference resolution. `unit_world.rs:83,117` owns the group; actual remove paths update it. Core clearing uses the real runtime services and group lifecycle. | Every ordering/spatial query, same-ID replacement, removal/readd, pooled reuse and all unit/controller families. |
| Logic Building and carried-object references | `logic/l_var.rs` stores BuildingRef; LExecutor processor/links and LogicLink.last_build/connections hold original BuildingRef. New `building_state.rs` accesses actual logic state; payload and transport adapters retain real BuildingRef/UnitRef owners. | Full instruction semantics, linked-building replacement, carried processor/network roundtrips, all payload and transport cases. |
| Actual-frame effects | `core/runtime_context.rs:118-159` invokes Effect.create at the actual source call site through UnitFrameContext, with current viewport/settings/state and original delayed Time behavior. Core logic constructs this real frame for affected updates and clearing; desktop effect/render adapters are part of the fixed delta. | Every ability, projectile, status, environmental effect, delayed ordering and graphics setting. |
| Reset event integration | `io/save_runtime.rs` clears actual groups through RuntimeServices and fires ResetEvent. `desktop/main.rs:431` registers the real landing-queue reset listener; `landing_runtime.rs:31-36` resets that queue through the event context. | The recorded empty reset is accepted; campaign delivery/queue progression and all event listeners are not separately exercised. |
| Transport initialization and placement | New `distribution/transport_init.rs` performs original-reference initialization; `input/placement_chain.rs` provides actual chained/next building queries. The fixed delta includes transport/ref adapters and placement callers. | Specific conveyor/bridge/liquid/stack initialization, line overrides, chained removal and all construction variants. |
| Build turret and builder plans | New `build_turret_runtime.rs` is reached from `defense/runtime_execution.rs:348`; `desktop/main.rs:2132` calls the new native builder-plan renderer. | Specialized build-turret construction, range/payload cases and plan-preview rendering, rather than the ordinary Duo build baseline. |
| Campaign and building bars | The fixed source includes landing/accelerator/native campaign edits plus new campaign/diode bar providers. These changes are present independently of the later campaign lifecycle work below. | Launch/arrival/rules persistence, all campaign states and per-building bar behavior. |

The previous canonical BlockStore/Definition/IO foundation remains the base. The report describes the newly integrated source families, not a claim that all original gameplay, compatibility or UI behavior is complete.

## One actual112 native integration run

`native112-result.md`, `native112-scope.json`, `native112-save-run.json` and `native112-acceptance.json` record the sole run:

- EXE SHA256 `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`.
- PID6116,840 Application frames, fresh `native112-save-profile`, natural exit0; started `2026-12-05T03:49:13.109958+00:00`, ended `2026-12-05T03:49:45.504972+00:00`.
- The existing109a baseline input was reused with capture-prefix substitution only. No direct state injection, retries, new scenario or editor replay was introduced.
- Actual build/save: copper165, Duo at(114,84),team1,250HP and core-shard at(111,84),1100HP.
- Demolish: copper183 and core only. Reset: tick0, no player/units/inventory/buildings. Load: copper165 and Duo250 restored with core intact. Post-load demolish: copper183 and core only.
- Real save and backup, stderr/stdout and four rendered captures are hashed in the original evidence. The original reviewer viewed saved/loaded/final images. No panic, stack overflow or GL error was recorded.

The changed reference/reset/render paths directly intersect this old baseline, which is why one replay was useful. It accepts the **basic build/save/demolish/reset/load integration chain**, not all target, Consumer, effects, logic, UnitGroup, campaign or build-turret behavior. At the time of the run the installed root artifact remained109b; publication/installation of112 is root's later action, not this scope review's result.

## Explicit exclusions: later live work is not imported

A delegated read-only comparison checked the frozen files against the later campaign/logic report claims. These exclusions follow actual missing paths/call sites, not their task numbers:

1. `world/blocks/campaign/content_init.rs` is absent; `campaign/mod.rs` and `block_content_init.rs` do not contain the later campaign initialization provider/export/dispatch.
2. `Mods::prepare_content_with_bundle` and the corresponding Patcher capacity callback still call the base Block capacity path; the later Accelerator subtype capacity callback is absent from the frozen distribution runtime.
3. The frozen logic assembler and LInstruction do not contain the later `fetch`/`status` opcode/execution branches or `apply_status_ref` path.
4. Frozen logic runtime sensing dispatch includes defense then turret state; the later production `sense_state` branch is absent.

After112 overlays, later next112 changes and113 live work must not be described as included merely because their reports exist. Conversely, target/Consumer/effects/logic-Building/UnitGroup source is genuinely present in112 and must no longer be described using109b's old exclusions.

## Publication wording

**Source implementation:** fixed112 integrates the target, Consumer, UnitGroup, logic-Building, actual-frame effects, reset, transport/placement, campaign/bar and build-turret/builder-plan paths listed above; its workspace check and desktop build passed.

**Actual acceptance:** one existing840-frame build/save/reset/load baseline passed on the exact112 executable. Earlier109b editor/UI and109a loading results retain their original dates and executable hashes. Specialized new behaviors remain separately unexercised.

Companion `snapshot112-source-scope.json` records manifest deltas, all eight unchanged UI identities, selected frozen-source hashes and original evidence hashes. No completion percentage is inferred from source counts.
