# Database generated icon aliases

Actual edits: crates/mindustry/src/ui/fonts.rs; crates/mindustry/src/ui/dialogs/database_dialog.rs (icon imports/drawing only); crates/desktop/src/font.rs (icon_glyph only). No Cargo, tests, game, Git or executable replacement. All three files passed rustfmt parse-only with skip_children=true; unrelated shared formatting was not rewritten.

Native47 panic at database_dialog.rs:431 was icon_code("eyeSmall") returning None. Exact generator source annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java:77-84 generates Icon.name and Icon.nameSmall for each selected fontgen glyph. Both names use the same codepoint; normal uses Fonts.icon and Small uses Fonts.def. This is a generated alias, not an arbitrary substitute.

Canonical icon_code now accepts the generated Small suffix for existing glyph names. New icon_font selects the original font kind. Native font::icon_glyph now rasterizes that selected font rather than always the icon font. Database eyeSmall and fileSmall use the same selection. Planet icon resolution preserves the original explicit Icon.icons.get(p.icon, Icon.commandRally) semantics by choosing both glyph and font of the resulting drawable; unknown planet names do not choose a default-font commandRally merely because they end in Small.

Independent read-only audit checked all Database requested keys against core/assets-raw/fontgen/config.json and AssetsProcess: eye/eyeSmall U+E88E (59534); file/fileSmall U+F15B (61787). zoom, lock, cancel and commandRally already had correct mappings. Builtin Planet.icon defaults to planet; Erekir uses commandRally; both mappings are present.

This fixes name/font selection, not a claim of pixel-perfect drawable sizing or full icon-system fidelity. The shared icon_code table still has existing naming/schema coverage boundaries outside the Database requests; this task did not regenerate unrelated mappings. Parent must build a fixed patched snapshot and rerun the recorded actual Database opening input before replacing the root artifact.
