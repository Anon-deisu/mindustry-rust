# Wave 114 controlled merge — frozen candidate

Candidate: `target/verification/wave114-candidate-src`.

- Full source set: **1775 files**.
- Relative to original frozen 113: **155 changed files — 146 modified, 9 added, 0 removed**.
- Accepted inputs: all **10 lane parent packages**, plus **4 mandatory 113 repair layers**. No wave115 input was accepted.
- Source inventory and per-file hashes: `wave114-candidate-src.json`, SHA256 `9dd2f3f234fc11880b9de44fde30cae108a4ee1f445be0c991c6f77c581b7665`.
- Combined patch against original 113: `wave114-merged.patch`, SHA256 `e6e8ac1476884d3334c31020ac324e76d09abdbb35e8af5b8aea4a157e4a4413`.

## Baseline chain

The original 1766-file `diagnostic113-src` manifest is pinned at `08c9ba09c171ab51819efb682c45f88725a6b36c4fdfff4d4fce812ea4967477`.

Four separately pinned repairs reproduce `diagnostic113c-src` exactly: research listener generic arguments, Logic PayloadContent::Other mapping, payload_renderer module export, and Rules ObjectSet JSON shape. The complete 113c manifest is `d5c9d11ca5d580c1fb4f120b272dd3b9c449fe1353387a69892d06a8c554467b`. Its workspace check and desktop build passed under the startup owner; 114 candidate acceptance is a separate stage.

## Exact merge verification

- Each accepted lane's original base bytes and output bytes match its pinned manifest. Each original patch reproduces the intended source using LF-normalized patch comparison, including explicit EOF handling.
- The actual 113 source was copied, then only accepted edit spans and new files were applied. Unchanged existing lines retain their original bytes; inserted lines retain the current file's newline convention. Whole-file EOL conversions in donor overlays were not imported. New files retain their accepted raw bytes.
- **196 file-layer applications / 1084 edit spans** were recorded. Reversing every applied span reproduces that application's input bytes exactly.
- The explicit battle→audio dependency checks the successful prior application, accepted battle output SHA, and audio donor base SHA. All three observed hashes for the shared CombatContext are `37e307c1482adb18d3f292d36023648636380ba6e5cd57ec0a970552b376e465`.
- Final candidate path set and all hashes match its manifest. Original 113 and every accepted lane input were rechecked after copying and remained unchanged.
- **30 shared Rust files** passed read-only rustfmt parsing, exit 0; all 1775 candidate source hashes remained unchanged afterward.

## Resolved overlap

The sole overlap was tile_lifecycle's older `game/team_cleanup.rs` terrain-call adaptation versus campaign's completed cleanup implementation. Both original owners confirmed campaign already includes the required access/frame/Result changes and preserves the original TileRef and Floor conversion. The tile owner removed the fully superseded file from its accepted parent package and regenerated the final 23-file manifest/patch; historical child evidence remains separate. The coordinator did not choose a different gameplay implementation. Final unresolved conflicts: **0**.

## Evidence and handoff

- `wave114-merge-audit.json`: SHA256 `05e1b351dd70a66786b67c21facf6070723e5d6b13bbf1f969de12937f96d3d0`.
- `wave114-merge-syntax.json`: SHA256 `167c1da2644e5fa928a0a2669445fe001a8a7dc9dec43f5ad72acf60d27fa2b4`.
- `wave114-merge-status.json`: lane readiness, pinned inputs, dependency order, baseline repairs and resolved overlap.
- `wave114_merge_core.py` / `wave114_merge.py`: patch replay and controlled three-way preparation.

An independent read-only helper checked source pins, edit coverage, unchanged-line preservation, dependency assertions and copy gates. This coordinator wrote no live or 113 source and ran no Cargo, native process or Git operation. The frozen candidate has been handed to `startup_capture_resume` under root's authorization for the sole 114 workspace check followed by a successful desktop build. Any resulting source fix is a new owner-scoped overlay and a new frozen revision, not an edit of this candidate. Root owns runtime and final acceptance.
