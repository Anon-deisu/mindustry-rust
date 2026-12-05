# Snapshot105 fixed-source implementation scope

Read-only scope review for publication. The reviewed source is `target/verification/snapshot105-src`, not the moving repository worktree. No Cargo, game run, tests, Git write or source change was performed. This report does not repeat the publication owner's complete source-hash audit.

## Fixed boundary

- Parent checkpoint: published89d, commit `0cf9a4682be9f1269d2d2ae5d663231102dc4209`.
- Snapshot105 manifest SHA256: `4ae354c8716bcb762fe822205f34184a513b2321f113de166982aa35f4c96569`.
- Manifest comparison with fixed89d: **58 added source paths and187 changed paths**. These are source changes, not approved functionality counts.
- Snapshot105 differs from diagnostic102 in exactly eight existing UI files: `editor/{map_assets_dialog,map_info_dialog,map_objective_fields,map_objectives_canvas,sector_generate_dialog}.rs`, `ui/dialogs/{editor_maps_dialog,map_generate_dialog,mod_browser_dialog}.rs`. No new gameplay implementation was inserted between102 and105.
- The102 workspace check and desktop build passed. The exact105 desktop build passed. These build facts are distinct from the behavioral coverage below; no separate105 workspace check is claimed.

## Actual acceptance: keep separate from implementation

| Exact executable | Actual route | Accepted scope |
|---|---|---|
|102|Maze build/save/demolish/reset/load/demolish|Duo250HP/copper165 ->183 -> empty reset ->165+Duo250 ->183; original core persists.|
|102|EditorMaps -> NewMap -> MapInfo -> Assets -> Save|New200x200 map, real description/author inputs, six empty asset tabs, actual MSAV tags persisted. This run exposed image misalignment in newly introduced editor UI; it was not visual approval.|
|105|Same real editor sequence after the eight-file UI fix|New Native105 map and actual metadata persistence; MapInfo/EditorMaps/selected Assets/search images visibly corrected in the viewed frames. Independent final pixel metrics belong to the root/metrics evidence, not this source review.|

The102 save baseline remains a102 run, not a renamed105 run. The six actual Assets tabs are Patch, Content, Bundle, Image, Sound, Music. The original screenshot names for the third/fourth tabs are swapped and remain historical: `assets-image.png` depicts Bundle; `assets-bundle.png` depicts Image. No asset import/edit/audio-preview execution, objective progression, online Mod download, multiplayer command exchange, power/repair-specific scenario or graphics-setting scenario is established by these editor runs.

Sources: `native102-result.md`, `native102-acceptance.json`, `native105-result.md`, `native105-acceptance.json`, and their actual run/metadata records. The publication owner's independent review verifies the hashes; this scope review read the result boundaries and checked frozen source presence.

## New source implementation present relative to89d

The following rows are **implemented/connected source and compiled baseline**, not individually native-accepted features. Paths below omit `crates/mindustry/src/` unless prefixed `desktop/` or `server/`.

| Area | Concrete frozen implementation and call-path evidence | Important scope still open |
|---|---|---|
|Editor library and metadata|New `ui/dialogs/editor_maps_dialog.rs`, `desktop/editor_maps.rs`; MapRef-keyed preview/import/remove operations; restored main Editor -> library -> NewMap route. New `editor/map_info_dialog.rs` and `desktop/map_info_editor.rs` connect real tags/Rules/child dialogs.|Only create/metadata/empty-tab/save route has native evidence. Damaged-map preview failure handling, Steam backend and complete mutable Rules/Map-body identity remain separate.|
|Map assets|New `editor/map_assets_dialog.rs`, `map_assets_io.rs`; `desktop/map_assets_{editor,runtime,icons}.rs` and `map_asset_audio.rs` connect six views, real asset file/ZIP/clipboard operations, icon regeneration, image/audio resources and existing MSAV asset storage.|Frozen105 still uses immediate content-unapply repair rather than original deferred `reloadContent(false)` object lifetime. Asset import/edit/save-load/audio listening and exact border/tooltips are not accepted by empty-tab navigation.|
|Editor operations|New Resize, Processors and SectorGenerate dialogs/hosts; real TileRef-preserving resize/configuration, original processor references and edit/icon/delete operations, canonical SectorLoader and EditorTile reconstruction. MapInfo reaches their typed actions.|These operations are not exercised by the recorded102/105 route. Generic SetTile network receive remains absent in frozen desktop dispatch. Shared ScrollPane behavior and original chunked editor GPU cache are incomplete.|
|Map objectives|New Objective canvas/dialog/field/marker files and desktop host. Frozen `game/map_objectives.rs` has `ObjectiveRef` and independently shared `ObjectiveMembership`; `core/logic.rs:680` calls `update_map_objectives`. RuntimeServices carries actual `Option<CommandSelection>`, and native client has CompleteObjective handling.|Objective editing/progression/network completion is not native-accepted. SetObjectives/ClearObjectives receive paths, marker-building identity, shared Logic-host reentrancy and full pointer/gesture behavior remain separate.|
|Mod browser/content/reload|New `mod_browser_dialog.rs`, `mod_content_dialog.rs`, `desktop/mod_catalog.rs` and GPU icon owner. Actual catalog/GitHub package path, typed ViewContent routing, `Mods::prepare_reload` and `new_imports`, dependency prompt/status and confirmation-driven exit are present.|No online catalog/download/import/reload run is claimed. Downloading a Java archive does not provide JVM execution. Exact Java date leniency, broader Mod update/import lifecycle and full compatibility remain open.|
|Command targets and desktop selection|New `ai/types/command_target.rs`; frozen `CommandAI.attack_target` is `Option<CommandTarget>` while queue targets retain UnitRef/BuildingRef. New `input/command_selection*` and native gesture bridge own real shared UnitRef selection and actual pointer/keyboard/render paths.|Automatic AIController/WeaponMount targets and `CommandAI.target_build` retain their older ID representations. Selection/commands have compiled source, not a native RTS or multiplayer acceptance result. Separate command/stance fragment and full Scene listener/touch semantics remain open.|
|Command RPC and building positions|Frozen `net/input_calls.rs` contains CommandUnits and CommandBuilding decoder/body/forward paths. `world/command_building.rs` defines one `Rc<RefCell<Vec2>>` command-position handle for five building families. Desktop and dedicated-server hosts actually call `read_input_call`.|This is reachable network code, not evidence of a successful client/server command exchange. Other RPC families and codecs are not inferred complete.|
|BoostAI|New BoostAI controller, factory/state/reconstruction and standalone/nested CommandAI dispatch are present; strong command targets close the earlier command attack-target retention gap.|Shared automatic targeting remains outside the command-target migration; no Boost-specific gameplay run is claimed.|
|Power and reactor payloads|New HeaterGenerator and LongPowerNode definitions/states, neoplasia-reactor/beam-link content, real runtime/heat/power/configuration/save/render/Mod factory arms. `payloads/reference_update.rs` preserves complete Variable/Consume/Heater payload holder state while invoking original-reference updates. PowerNode placement preview and manual reference configuration are connected.|Specific heat/pressure/explosion, link/unlink/carried and Mod-class runs are pending. Public TextureRegion reflection, other payload families and wider canonical-definition/reentrant ownership are not completed by these leaves.|
|RepairTurret|New `units/repair_turret*` files plus Defense/runtime/save/config/GC and shared repair-beam drawing; actual repair-point/repair-turret definitions and UnitRef targeting/consumption paths are present.|Healing/coolant/power behavior has no dedicated native acceptance. Declarative Mod factory and full native carried-payload drawing are not implied.|
|Placement|New shared `input/placement_hooks.rs`, bridge DP and original BuildPlanRef replacement/configuration path; actual DesktopInput reads `blockreplace`; PowerNode line/preview integration is included.|Complete upgradeLine/endRotation/overrideLineRotation and source static-scratch reentrancy remain separate. No auto-bridge/crossing/native placement route was accepted in102/105.|
|Building bars and ambient audio|New ordered/persistent building-bar providers cover base/liquid/power/production/mining/heat. Original transient attrsum/liquidDrop state and real GameState.env_attrs flow are present; `desktop/main.rs:1803` calls actual `sync_world_ambient`.|Not all subclass bars/displayConsumption are implemented. Audio listening/performance and each building's bar behavior are not separately accepted.|
|Mixed entity draw group and debugging|New `entities/draw_group.rs`, `desktop/native_draw_group.rs`, PlayerRenderer and DebugCollisionRenderer. `World.draw_entities` is the shared group, and main uses its actual traversal at line2150; same-identity entity membership/index paths are integrated.|Queued effect-creation timing, all numeric spatial/update queries, pool alias semantics and broader rendering lifecycle are not fully source-equivalent. The save/editor smoke runs do not approve every draw family or drawhitboxes view.|
|Pixelator and environments|New CPU/GPU pixelation providers, actual low-resolution target and Light/Fog composition, camera snapping/inverse view; new EnvRenderers registry and real caustics/rays/distortion GPU paths. Frozen main calls `renderer.append_environment` at2071, and Renderer owns `EnvironmentGpu`.|Pixelation toggles/cutscenes/odd dimensions and underwater/scorching views lack targeted native acceptance. General deferred draw reentry and arbitrary replacement-shader effect buffers remain separate.|
|Legacy blocks|New typed four-class `world/blocks/legacy.rs`, exact revision-specific bytes and original end-map remove/replace lifecycle, plus permitted full-class Mod parsing.|Historic original-save/map compatibility is not certified by the current-v13 Maze baseline. Block definition identity remains the pre-migration representation.|

## Moving-worktree features explicitly excluded

Frozen105 proves the boundary directly:

- `core/world.rs:50` still declares `pub blocks: Vec<Block>`.
- `world/building.rs:20` still declares `pub block: ContentId`.
- `modding/data_patcher.rs:695` still truncates `context.world.blocks` during original-count restoration.
- `modding/data_manager.rs` contains neither `reload_content_with_arrays` nor the new `content_array_fix` session field.
- `world/block_store.rs` and `world/definition.rs` are absent.
- `desktop/editor_in_game.rs` and `desktop/nv_gpu_info.rs` are absent; the frozen editor command enum has no EditInGame variant.

Therefore the later broad canonical BlockStore/Definition/Consumer identity migration, later automatic-target work, game-in-editor lifecycle and NVX startup helper cannot be advertised as part of105 merely because their result reports or live source now exist. The report names next96/next97 refer to task generations; those labels alone do not imply inclusion. The specifically controlled CommandTarget/selection/Objective changes are present and were verified above.

## Suggested publication wording

**Source implementation:** this checkpoint integrates the new editor, Mod browsing/reload, selected gameplay-block, command/Objective, mixed-draw and graphics providers listed above, with the102 workspace check and105 desktop build evidence.

**Actual acceptance:** real102 save/reset/load and real102/105 EditorMaps -> MapInfo -> empty Assets tabs -> saved metadata routes;105 fixes the newly introduced editor icon baseline paths. Keep source implementation and these narrow runtime/visual outcomes in separate paragraphs or columns. Earlier89a transport and89d UI evidence remains separately dated. No full-game/frontend completion or per-file approval follows from the added-source count.

## Implementation records consulted

`next88-{boost-ai,heater-generator,long-power-node}-result.md`; `next89-{placement,variable-payload,map-assets,liquid-bars}-result.md`; `next90-{editor-maps,mod-browser,pixelator,repair-turret,map-assets-icons}-result.md`; `next91-{draw-group,env-renderers,legacy,mod-content,mods-reload}-result.md`; `next92-{map-info,map-objectives,map-processors,map-resize,sector-generate,production-bars,power-preview}-result.md`; `next96-{command-targets,command-selection,command-building}-result.md`; `next97-{objectives-runtime,command-network-host}-result.md`.

Earlier implementation handoffs sometimes list an API as pending that a later handoff closes (e.g. Mod reload, PowerNode preview, MapInfo hierarchy, CommandAI attack targets). This report resolves those examples against actual fixed105 source instead of reproducing obsolete pending statements. Remaining listed limits are deliberately distinct from the successfully compiled source and accepted routes.
