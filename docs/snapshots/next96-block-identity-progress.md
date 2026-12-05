# next96 canonical Block migration progress

This is the live migration window, separate from root's fixed diagnostic snapshots. The whole migration is **in progress**; local syntax checks are not a workspace typecheck or game acceptance. No Cargo, tests, game runs, Git operations, snapshot edits or EXE publication are performed by this branch.

## Scope and frozen ownership contracts

- Block-only migration. Reuse existing `ctype::ContentRef`; no new content identity token/counter. Non-Block Content and unrelated nested Weapon/Pattern object ownership remain separately scoped.
- `BlockStore` owns each original complete base once. Active loader membership is a handle sequence; inactive reachable bodies remain addressable by identity. `declare(Block, BlockClass)` consumes the original base; `resolve(&ContentRef)` never falls back to the reusable ID.
- Exact immutable class metadata includes named classes and distinct anonymous source-declaration sites. The current 447 built-in declarations have an explicit class mapping; constructor/default ordering is preserved across later initialization stages.
- `Definition<T>` stores one subtype configuration in a shared allocation and retains its original base ContentRef. Clone clones only the handle. Borrow guards end before callbacks; reentrant code then borrows the same original body again. No whole-Block/config cloning is used to evade callback borrows.
- All subtype maps use original `object_id`, not loader ID. Embedded inherited Block copies are removed at construction; family operations borrow the canonical base.
- Tile block/floor/overlay and Building.block hold real ContentRefs. Tile remap changes only Tile.block; a Building continues to reference its original definition.
- TypeIO runtime `Object::Block/BlockTechNode` and Logic `LogicObject::Block` hold ContentRef. `WireObject` is a separate unbound ID representation; real loading boundaries bind once using the actual store. Wire tags/ID formats remain unchanged.
- `PatchTarget::{Block(ContentRef), Other(ContentKey)}` keeps original Block receivers and values without claiming that other Content bodies have migrated. Shared array-fix state belongs to the original DataManager session behind GameState.data, not registry membership or an isolated patcher flag.
- The retained graph includes Block/Definition shared allocations and their actual reference edges. Inactive unreachable bases and matching subtype configurations are removed together, rather than kept forever.

## Implemented and locally frozen slices

- **Store/API:** BlockStore, immutable BlockClass, Definition<T>, Content object_id/reference_count, World accessors. `next96-block-store-result.md`.
- **Tile/Building core:** original handles, real remove/remap callbacks, original grid/coordinate identity preserved, Building configuration caller values migrated. `next96-tile-block-identity-result.md`, `next96-building-block-identity-result.md`.
- **TypeIO core:** runtime/wire separation and local plan/net binding. External saved maps/teams/schematics remain an integration task. `next96-typeio-block-result.md`.
- **Logic content values:** Block equality, globals, execution/ValueIO and unit-logic consumers retain true handles. `next96-logic-content-block-result.md`.
- **Mod Block registration:** one moved base, same-identity subtype handle, PatchTarget through deferred construction and metadata; Legacy/transport replacement fields carry Block refs. `next96-mod-block-registration-result.md`.
- **Native DataManager host:** original session dirty handle; deferred content edits versus immediate full asset load; dialog-hidden array repair. `next96-native-block-adapters-result.md`.

These slices have source/syntax evidence, not an integrated compile. Their owners remain available for concrete cross-owner fixes.

## Active parallel implementation

| Exclusive owner | Current work |
|---|---|
| `registration` | Sole writer of content/blocks.rs and content/block_defenses.rs; unique construction/default ordering and current registry handle binding. Source class mapping complete, embedded-family integration continuing. |
| `logistics_family` + disjoint children | Distribution/liquid/power/storage/campaign/sandbox original config and callback dispatch; Block-valued replacements and launch fields; unified Definition handles. |
| `production_family` + disjoint children | Config-only crafter/drill/pump/heat families, actual callback short borrows, rendering/stats. |
| `defense_family` + disjoint children | Defense/turret original config, delayed callbacks, contexts; identity-bearing PayloadStack/PayloadSeq keys. |
| `payload_family` | Payload definitions/runtime/state/config and mixed content fields. |
| `tile_lifecycle` (reused after Tile completion) | Units/cargo production definitions; real dynamic consumer context replaces copied consumption Block. Repair subfamily stays with defense. |
| `environment_family` + leaf child | One EnvironmentRuntime config owner with Floor/StaticWall projections; removes parallel floor/wall copies. |
| `logic_blocks_family` | Logic-building original Definition/state/load/config/callback chain; distinct from top-level LogicObject owner. |
| `patch_callers` | Original Block targets/fields, short-lived reflected field callbacks, restored membership and real deferred repair timing. |
| `block_gc` | Trial-deletion Block/shared-definition/config/logic/plan reference edges and same-identity subtype sweep. |
| `native_editor_host` (reused after Store completion) | Graphics, environmental projection consumers, Block stats/UI and relevant MapAssets icon adapters. |
| `building_identity` (reused after Building completion) | Indexer/spawner/team keys, effects original Block references and core consumers. |
| `typeio_block` (reused after TypeIO completion) | Loadouts/base registry/schematic-library and native schematic consumers. |
| `/root/core_lifecycle` | BuildPlan/Construct, source non-null AIR refs, placement validation and associated construction/RPC fields. |
| `/root/transfer_refs` | Map/save/network/building/schematic IO and explicit wire-to-runtime installation; not CommandTarget controller code or Objective SaveMeta bridge. |
| `/root/native_ui_actions` | Native host/session and selected desktop caller adapters; source load(false)/load(true) distinction preserved. |

The completed implementation threads are reused for adjacent missing consumer work. Agents do not repeat their previous implementation or create extra acceptance runs. The shared registration file has one writer. Command-selection/CommandTarget and Objective owners retain their methods; our adapters only touch coordinated Block-reference boundaries.

## Remaining work before a check window

1. Finish every family constructor/runtime/config and its registration integration; eliminate remaining competing inherited base values and config-body callback clones.
2. Finish save/wire/plan/schematic installation and all active runtime callers with genuine Block references, including placement validation and previews.
3. Complete Block-valued inherited collections and mixed payload/consumer/effect fields; keep non-Block semantics instead of shrinking existing supported types.
4. Complete all retained edges for actual definition/config/stat/plan values and confirm inactive configurations are swept with their original bases.
5. Join Patcher reflected mutation guards, deferred reload and visible UI/host callers. No ID conversion may be inserted as a bridge to a retained body's current lookup.
6. Freeze coherent family/caller APIs, perform one coordinated source-level integration pass, then request root's integrated compilation. There is no current claim that the live half-migration is ready to compile.

No percentage is assigned: a file's local syntax completion does not measure semantic closure of the original-object lifecycle.
