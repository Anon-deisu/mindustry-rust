# UI image alignment: snapshot89a candidate

## Confirmed causes

1. Standalone white images incorrectly use a text baseline. Frozen menu_fragment.rs lines 426, 448 and 499 submit Icon strings as Text. Upstream MenuFragment uses Icon drawables. Fonts.java::getGlyph centers the actual glyph bitmap in its Image box, then truncates the lower-left position. Font cap height and glyph bearing are not bitmap centers. In ui-offset89a.png, the six menu icons are approximately 15.5-18 pixels above neighboring labels.
2. ContentInfo header children are top-aligned despite different heights. The frozen 48-UI-unit image is centered at rowTop minus 24 times scale; its label uses rowTop with TOP alignment. Upstream ContentInfoDialog.java lines 46-47 use Table default vertical centering. The observed 25-pixel difference matches the child-height difference, not UV or GPU translation.

Independent evidence: ui-offset-atlas-audit.md and ui-offset-transform-audit.md. Actual assets are loose PNGs; relevant original and packed dimensions match, with zero trim offsets. UI uses a physical viewport and one UI scale. World camera projection precedes UI command submission.

## Changes

- New ui/icon_draw.rs::centered submits the existing canonical GlyphDrawable primitive. That path already implements bitmap centering, integer truncation and parent transforms. No renderer changes.
- 58 standalone image calls use the helper: menu, settings, database, back, search and tool buttons. Layout centers and hitboxes are unchanged. Inline text glyphs and font baselines are untouched.
- ContentInfo measures the header image and label height and draws both at one vertical center. Body text and statistic rows are unchanged.
- Checkboxes already use NinePatch. The audited PNGs and splits have no corresponding offset bug and remain unchanged.

## Delivery

- ui-offset89a-overlay/: 36 changed/new source files, based only on snapshot89a plus this fix. No live Block-identity changes included.
- ui-offset89a.patch: exact unified diff against snapshot89a.
- ui-offset89a-overlay-manifest.json: base and overlay SHA256 per file.
- ui-offset89a-icon-changes.json: call counts and original line numbers.

The same narrow edits are present in live source. The original snapshot89a directory is unchanged. No Cargo, tests, game or Git commands were run. Root owns build and visual acceptance.

## Outside this candidate

Six special scaled icon sites (ContentInfo region/small images, Research zoom and Logic headers), plus Loadout's mixed plus/minus/pencil branch, retain previous behavior. They require their specific upstream drawable/region contracts, not a global text offset. Nested statistic-table row centering is unchanged. None affect the confirmed menu/settings/database-header acceptance scope.
