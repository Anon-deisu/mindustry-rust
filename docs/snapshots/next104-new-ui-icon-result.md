# next104: standalone image alignment in newly ported UI

## Result and exact scope

The older 89d alignment fix is retained unchanged. Diagnostic102 adds editor and Mod dialogs that still submitted independent Icon images as baseline-aligned Text. This patch applies the same original drawable contract to those new call sites.

Eight source files, fourteen actual draw calls (many are shared button helpers):
- `ui/dialogs/editor_maps_dialog.rs`: map-management buttons.
- `ui/dialogs/map_generate_dialog.rs`: new Edit-menu and options-menu buttons (two sites).
- `ui/dialogs/mod_browser_dialog.rs`: shared action button and search image.
- `editor/map_assets_dialog.rs`: search image, selected asset/type buttons, and content-category image.
- `editor/map_info_dialog.rs`: the shared image+label button path used by all seven original MapInfo buttons.
- `editor/map_objectives_canvas.rs`: node controls, including generated Small icons.
- `editor/map_objective_fields.rs`: editor buttons, the air-content image, and pencil button.
- `editor/sector_generate_dialog.rs`: action buttons.

Thirteen calls now use existing `ui::icon_draw::centered_font`, retaining the original center/color/hitbox while resolving generated normal or Small font through `icon_font(name)`. No font baseline, atlas, renderer, GPU geometry, shared helper or gameplay state was changed.

One call deliberately uses the existing region-fit path instead: the Objective content picker shows `Icon.none.getRegion()` for air in the original Java. It now submits `glyph_region_fit` into the existing 32-unit Image box. It is not a natural, unscaled Icon drawable. Independent source review identified and confirmed this distinction.

MapAssets category `.size(iconSmall)` is an Image cell with a normal Icon drawable, so the bitmap must not be scaled to 0.8 of the icon font. Its actual glyph is now centered naturally. Canvas buttons preserve the Default font for generated Small icons.

## No duplicate or broad replacement

The full diagnostic102 `ui/` and `editor/` scan distinguished actual image controls from rich text. MapObjectivesDialog and MapProcessorsDialog already use GlyphDrawable and were not changed. ModBrowser rating/star text and MapGenerate filter-title glyph prefixes are genuine inline text in the source and remain untouched. The 89d fixes, immutable snapshots and new business/identity logic remain intact.

## Controlled integration artifacts

- Base: `target/verification/diagnostic102-src/`.
- Overlay: `target/verification/next104-ui-icons-overlay/`.
- Exact base/overlay hashes: `next104-ui-icons-manifest.json`.
- Unified patch: `next104-ui-icons.patch`.
- Fourteen original locations/contracts: `next104-ui-icon-calls.json`.
- Syntax parsing: `next104-ui-icons-syntax.json` (all eight pass).
- Same narrow edits on the live worktree: `next104-ui-icons-live-sync.json` (all eight parse; before/after hashes and applied hunk counts). The Objective content-key branch has migrated in live; only its image draw block was replaced, preserving the new ContentValue/Block identity handling.

Overlay manifest SHA256: c25a4786d226b976f53801b6ae6796ddb80cf487ee371a3ba1986bd9a61a5c36.

## Original-source and actual-runtime evidence

`next104-new-ui-icon-source-review.md` independently records each Java drawable contract and the one getRegion/Scaling.fit exception. It reports no remaining concrete source-contract defect in this fourteen-call patch.

The actual pre-fix regression was observed by the root native runner in `native102-editor-metadata.png` (MapInfo buttons) and corresponding `native102-editor-assets-*` images. This implementation branch did not rerun them and does not relabel those baseline captures as fixed.

No Cargo, tests, native game, Git, or executable replacement was performed by this branch. Root owns the frozen candidate build and actual post-fix UI acceptance.
