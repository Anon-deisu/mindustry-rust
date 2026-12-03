# Actual Liquid palette icon loss and canonical drawer load

Actual edits are limited to two files: world/blocks/production/render.rs and production/plan_render.rs. Both pass rustfmt parse-only with skip_children. No Cargo, tests, native game, Git or executable operation. Exact SHA256 and source comparison scope: next83-liquid-icon-evidence.json.

## Proven cause

Renderer.prepare_blocks loads icons on every canonical World.blocks entry, then invokes ProductionRuntime.load. The old production loader ran drawer.load against each subtype's separately embedded old Block and assigned world.blocks[id] = block.clone(). Those embedded definitions still have ui_icon/full_icon None. This deterministically overwrites the just-loaded canonical icons, and also replaces other current canonical base fields. The same code exists in snapshot77a and diagnostic81; the newer Mod Block pipeline had not fixed it.

The first visible Liquid-category entry in the ordinary Sandbox Serpulo source order is mechanical-pump (283), followed by rotary-pump (284) and impulse-pump (285). All three use ProductionBlock::Pump and therefore undergo this overwrite. The native panic did not log the exact block ID; the first affected visible entry is established from canonical registration/selection order, not invented runtime tracing. Other drawer-based production families have the same defect.

Pinned ContentLoader.load executes Content.loadIcon before Content.load. Pump.load and GenericCrafter.load invoke drawer.load(this) on that SAME definition. The original drawer operations modify fields such as emitLight/lightClipSize and load part regions; they do not replace the content definition or clear its icons.

## Correction

ProductionRuntime.load now borrows the actual World.blocks[id] alongside the original subtype Drawer and calls drawer.load directly. No Block clone is copied back into the canonical owner. Source drawer side effects remain on the canonical Block, and its already-loaded icon/resource metadata survives.

The actual live/carried rendering DrawContext and production PlanContext now borrow that same canonical Block as well. This closes the adjacent stale full_icon path in DrawDefault.draw_plan and keeps drawer lighting/name/geometry reads bound to the real content owner. Subtype-specific configuration/state remains in its existing actual runtime definition. Definition-only generated-icons/outline APIs were not broadly redesigned.

No palette unwrap was weakened, no missing icon was skipped, no arbitrary/error glyph substituted, and no second icon-loading pass masks the overwrite. Root should freeze diagnostic81 plus these exact two files and rerun the recorded Liquid-category entry and real source/conduit/void path. Native success remains unclaimed until that run. Broader embedded-base identity in production update/stats/definition-only icon generation remains existing architecture work outside this narrowly proven overwrite repair.

Independent read-only lifecycle review confirms the original prepatch duplicate-call/overwrite chain and first affected mechanical-pump283: next83-liquid-icon-lifecycle-audit.md. Its observation of current load being unchanged predates this owner's two-file patch; this result and evidence hashes describe the actual repaired source.
