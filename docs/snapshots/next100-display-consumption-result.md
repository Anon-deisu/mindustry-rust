# next100 Building.displayConsumption: implementation handoff

Source: pinned `BuildingComp.display/displayConsumption`, `Consume*.build`,
`ReqImage`, `MultiReqImage`, and `StatValues.stack`. This is the live implementation
window, not a declaration that a fixed EXE contains these changes. No Cargo,
test suite, game process, Git, snapshot edit, or EXE replacement was performed by
this branch. Root owns combined compilation and native acceptance.

## Real HUD integration

- New `ui/fragments/building_consumption.rs` owns only persistent requirement
  actors and original reference handles. PlacementFragment constructs/prepares
  it for the original hovered BuildingRef and current player team. The existing
  building-flow panel measures and draws it immediately after bars, before item
  and liquid flow rows, matching Building.display's source order.
- The source `optional && booster` condition is the only general skip. Power's
  inherited empty build adds no visual actor. Consumers retain their declared
  order; each Items/Liquids group has its own four-column Table with padRight 8,
  and groups sit beside one another rather than sharing one invented grid.
- Items use the actual item module and each original stack's current required
  amount. Liquid icons use amount > 0; LandingPad's anonymous liquid consumer
  instead uses current consumer liquid/amount with >=. Neither UI predicate is
  replaced with consumption efficiency, enabled state, cheating, or triggerValid.
- Item-filter candidates are selected at original table construction using the
  actual filter, unlockedNow, and !hidden. Their valid predicate is actual
  inventory membership. Liquid-filter candidates use filter and !isHidden;
  the original getConsumed current-liquid-first result determines validity.
- Every amount label is captured at actor construction, while its predicate
  reads the captured original stack. Required amount computation reuses the
  exact fixed-consumer Java Math.round helper. Stack preferred width includes
  the real Outline-font amount width, so long labels are not forced into 32px.
- ReqImage reuses its real image and red slash renderer. StatValues stack amount
  is submitted before the slash, preserving Stack child order. Image fit uses
  local integer centering; explicit new Image(region) turret variants use the
  original stretch contract rather than the TextureRegion constructor's fit.
- MultiReqImage retains its actor clock, increments by Time.delta / 60, selects
  the first valid candidate or the original integer-time cyclic candidate. Its
  old visible children act before the hide-all/select step; the slash Element's
  cached visibility is separate from the live valid predicate.
- An absent hover hides the panel and clears only hit bounds, preserving the
  original actors/clock when the same display target returns. Selecting a
  different displayed block, changing target/player team, or loading a world
  follows the actual rebuild boundary. Enemy/team eligibility is captured when
  Building.display constructs its table; changing the building's team alone
  cannot call an unconstructed dynamic actor or invent a table rebuild.
- Stack content hit rectangles route through the existing ShowContentInfo
  action and check the actual current hidden predicate. Captured Block links
  retain ContentRef, not reused loader IDs.

## Actual dynamic/subclass consumers

`building_consumption/dynamic.rs` implements the currently registered family
representations, not a duplicate simulation:

- UnitFactory's constructor dynamic items and BlockProducer's constructor
  dynamic requirements precede the base declared consumers.
- UnitAssembler appends payload/items/liquids after declared consumers. Its
  three source build methods replace the same outer Table update callback:
  only the final liquid updater survives. Initial payload/item actor arrays
  remain captured after a tier change, preserving this source behavior.
- Reconstructor/Factory/Assembler use the actual unit-cost multiplier for fixed
  and dynamic consumer requirements.
- ItemTurret's anonymous image selector reads the original ammo tail, not the
  Building.items module; PayloadAmmoTurret uses original current ammo and actual
  payload inventory. Candidate order and unlocked filtering match each source
  override, including blocks before units and no added hidden filter.
- PayloadContent::Other resolves the same registered UnlockableContent through
  runtime_context::unlockable_content. The real Planets and SectorPresets owners
  are passed down from Application; no placeholder icon or incomplete list of
  accepted Other content kinds was inserted.

## Required object-lifetime implementation

The original dynamic callbacks compare array/Seq identity and capture stack and
inventory objects. This branch implemented those real producers as separate
coordinated leaves rather than replacing the rule with value equality or an
every-frame UI rebuild:

- `RequirementArray<T>` owns one mutable sequence of `RequirementRef<T>` stack
  objects. Both have real shared allocation identity. UI, simulation, metadata,
  and reflective fixed-consumer fields read the same objects. Shallow copies
  clone handles rather than stack bodies.
- Factory and Assembler plans use these arrays. BlockProducer retains the
  original definition-level recipe/cache map and updates the same cached stack
  objects according to the original recipe/length rule.
- Fixed ConsumeItems/ConsumeLiquids use the same arrays; callbacks capture
  original stack handles even if an array member is later replaced. Their
  original metadata/patch restore paths retain array identity.
- PayloadSeq now owns one shared inventory body. ConsumePayloadDynamic captures
  that original inventory when rebuilding and retains it if the building's
  inventory field is later replaced; it no longer clones inventory contents or
  follows a replacement field every frame.
- The retained graph has allocation-keyed array/stack/cache/inventory nodes, so
  configuration and Stats aliases do not count the same internal Block edge
  twice. Newly added fixed StatValue and Separator shared-array roots are handed
  to the current ConsumerRef GC owner for final combined integration.

Companion evidence:

- `next100-consumption-source-contract.md`
- `next100-dynamic-consumption-result.md`
- `next100-dynamic-consumption-review.md`
- `next100-consumption-array-identity-result.md`
- `next100-array-metadata-result.md`
- `next100-payload-inventory-identity-result.md`
- `next100-static-consumer-array-result.md`
- `next102-consumption-shared-gc-result.md`
- `next100-static-consumption-review.md`

## Root-controlled compilation handoff

Root's fixed check103 found two actual library errors from the new family APIs.
The Factory array iterator and legal Other-content resolver were corrected. A
strict five-file patch based on diagnostic103 is preserved separately:
`check104-consumption-overlay/`, `check104-consumption-overlay-manifest.json`,
and `check104-consumption.patch`. It excludes subsequent ConsumerRef and static
array migration changes, so root can continue that existing fixed checkpoint.

The live HUD now captures `ConsumerRef` instead of an index into Block.consumers,
and borrows that same original consumer for current multiplier/filter/liquid
fields. **Its producer is the separate `/root/consumer_object_identity` migration.**
At this handoff the HUD side is present but that migration is still writing the
ConsumerRef definition, Block memberships, and runtime/patch callers. Do not
freeze only this HUD-side change and claim the whole live tree is type-complete.

Eight direct provider/integration files passed parse-only rustfmt. Their hashes
are recorded in `next100-display-consumption-files.json`; shared-file hashes also
include other owners' changes. Array/static/reflection/GC leaves have their own
precise source lists and parse records. Syntax parsing is not a workspace check.

## Remaining independent UI/runtime scope

- Requirement tooltip text and its hit target are available, but the common
  Arc Tooltips timing/container service and native HandCursor listener are not
  implemented here. No immediate fake popup was substituted. Click actions are
  wired; tooltip/hand behavior is not claimed visually or operationally complete.
- ConsumerRef's producer/runtime/reflection/GC migration must finish together
  before claiming arbitrary same-hover consumer removal/reordering equivalence.
- The broader engine's arbitrary script callbacks, nullable content fields and
  non-Block content identities retain their separately recorded boundaries.
- Native requirement icon positions, disabled slashes, candidate cycling, item
  delivery, plan switching and captured-reference behavior await root's targeted
  acceptance of a successful fixed build. No full-game/UI approval follows from
  this implementation report.
