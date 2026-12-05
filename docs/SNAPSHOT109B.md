# Snapshot109b fixed-source checkpoint

## Exact source and build boundary

- Parent: published snapshot105, `0a6430576897bb6a5148391b75676f5fac619a7a`.
- Frozen [109b source manifest](snapshots/snapshot109b-src.json): SHA256 `c4afb422f97a6c03cf8f6e9274241ed722ebdbc823dea858e8093a12c8d6f7a4`; exactly1,742 source/Cargo/vendor paths.
- Parent source delta:19 added /541 modified /0 deleted. These are source-path counts, not approved functionality counts.
- Fixed106 passed its offline/locked workspace check.109a and109b each passed their own offline/locked desktop builds. No separate109b workspace check is claimed. Later moving-source checks/builds are excluded.
-109a differs from106 only in five startup/render files and from107 only in two Application-owner files.109b differs from109a only in the eight UI files listed in the [source audit](snapshots/snapshot109b-source-audit.json).
- Installed Windows artifact: `Mindustry.exe`, SHA256 `9e6fa0e6ec963cabf1cfcfb20a70cf736227dc38b671ad5edabe296fe5c2cbed`; [current-build.json](../current-build.json) and [root artifact record](snapshots/root-artifact-109b.json) describe the installed file. EXEs, DLLs, generated assets, profiles and captured PNGs are excluded from this source tree.

## Source implementation versus behavior

The [fixed109a source-scope review](snapshots/snapshot109a-source-scope.md) records canonical BlockStore bases, shared subtype Definition handles, Tile/Building Block ContentRefs, runtime-object versus wire-ID IO boundaries, save/configuration callers, actual SetTile dispatch, patch membership/retained-object ownership, requirement arrays and consumption-display providers. Already-frozen106 game-in-editor and GPU helper source is present, without claiming those routes were exercised.

The broad source integration is not a per-family native acceptance. Later moving target, Consumer, effect, logic-building, unit-group, campaign and build-turret batches are outside the manifest. The eight109b UI restorations preserve the newer Block/reference changes instead of copying entire105 files backwards. The [overlay record](snapshots/next109b-ui-overlay-manifest.json) and [result](snapshots/next109b-ui-result.md) identify13 centered-font sites and one none-selector glyph-fit site.

## Actual native results

| Exact executable | Actual route | Result |
|---|---|---|
|107|Startup|Failed with stack overflow, exit0xc00000fd, before menu/save. Original failure is retained.|
|109a|Real staged startup|11 naturally rendered loading captures; completed31/31 tasks with0 remaining; final menu; natural exit0.|
|109a|Maze construction/save/demolish/reset/load/demolish|Copper165 and Duo250HP saved; demolition183; reset empty; actual load restores165/Duo250; post-load demolition183. Natural exit0.|
|109b|EditorMaps -> NewMap -> MapInfo -> six empty Assets tabs -> return -> Save|Native109bEditor / Native109bDescription / Native109bAuthor and200x200 persisted in actual MSAV v13;15 captured frames; natural exit0.|

109a startup/save are not repeated or relabelled109b. Their source is unchanged by109b's eight UI-only files. Independent109a [native review](snapshots/snapshot109a-native-evidence-review.md) and [hash/trace data](snapshots/snapshot109a-native-evidence-review.json) verify the actual logs, loading metadata, PNG hashes/CRCs, profile files, saved MSAV and original107 failure. [109a acceptance](snapshots/native109a-acceptance.json) and [result](snapshots/native109a-result.md) retain executable `6c45b14d08813ee0e83278211356f1b251e9fd588340ddba35267ce068d4a12e`.

109b's [actual run](snapshots/native109b-editor-run.json), [acceptance](snapshots/native109b-acceptance.json), [result](snapshots/native109b-result.md), [saved metadata](snapshots/native109b-editor-metadata.json) and [publication readback](snapshots/snapshot109b-native-evidence-review.md) are separate. Its input preserves105's actions/timing, changing only output prefixes and typed names. The actual5483-byte saved map hashes to `df4e2b438cd283562558a98315c8e7b2766fc581819014a5b23383cba1a6345a`.

## Startup correction, not a larger-stack workaround

The real startup executes31 queued operations and renders with its50ms budget. Captures are actual default-framebuffer reads before surface swap, not generated scene images. Captured stage numbering skips intermediate stages when no render is due; the final metadata still records all31 completed tasks.

The107 and109a PE headers both retain1,048,576-byte stack reserve and4,096-byte commit. The [compiled heap-owner readback](snapshots/native109a-stack-owner-readback.md) attributes the four nested frame total shrinking from908,576 to187,408 bytes to `Box<Application>` ownership through construction, future output, error and retained-launcher paths. No stack-size increase was used. The original [107 failure](snapshots/native107-result.md) remains a failure, not retrospective acceptance.

## UI and editor scope

Root visually accepted109b's actual MapInfo and Assets Content corrections. The lower MapInfo pane remains clipped; that partial row is not full-layout approval. The accepted105 numerical evidence remains separately dated in [SNAPSHOT105](SNAPSHOT105.md); no new109b pixel-measurement claim is inferred from copying a drawing-site correction or a process exit.

Actual empty tab order is Patch, Content, Bundle, Image, Sound, Music. The reused historical capture filenames keep the Bundle/Image inversion: `assets-image.png` depicts Bundle; `assets-bundle.png` depicts Image. Created and returned109b captures are not byte-identical. Metadata persistence and viewed frames establish this route; generic UiTrace does not expose every child dialog.

No asset import/edit/audio preview, objective progression, multiplayer exchange, Mod lifecycle, every Block/Consumer family, loading resize/cancellation, full original UI or full gameplay approval is implied.

## Publication inventory

All554 vendor entries and the five previously audited license records retain parent bytes. Other non-source files inherit the parent except explicit checkpoint documentation, inventory and evidence updates. No full upstream/vendor audit was repeated. Mindustry source associations:774 partial /97 unported; Arc94 partial /503 unported; current individually approved source files0. These are source associations, not functionality-completion percentages.

Only frozen109b enters the dedicated Git index and final tree. Moving workspace source and later builds remain outside this publication. Historical107/109a/105 and earlier records retain their original scope, timestamps and executable identities.
