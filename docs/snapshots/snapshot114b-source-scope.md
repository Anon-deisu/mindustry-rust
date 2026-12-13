# Snapshot114b source-only publication scope

This is a **source progress checkpoint**, not an executable release or complete-game acceptance.

## Exact frozen scope

- Source: `diagnostic114b-src`; manifest SHA256 `a5e7332c6dd44699ba6f863925d881c253616d48e981393c75be1a524902910d`.
- **1775 source/Cargo/vendor paths**, including **1209 Rust files**. The complete physical path set and every file SHA256 match the fixed manifest.
- Parent: published112 commit `b8d2b27bde7351db123da55ae6df44966b6d7af0`, source `diagnostic112-src` (1752 paths).
- Relative to112: **23 added, 236 modified, 0 removed, 1516 unchanged**. Exact per-path lists are in `snapshot114b-source-scope.json`.
- The ten-lane114 merge and its two narrow compile-repair layers are fixed in this source. The 113c Rules ObjectSet correction is included. Moving live changes, 113d repairs and all wave115/116/117 work are excluded.

## What passed

`cargo check --workspace --offline --locked --message-format=json --manifest-path <diagnostic114b-src>/Cargo.toml` completed with **exit0, errors0**. `check114b-evidence.json` records unchanged source hashes afterward. The check command, exit, empty error list and complete source hashes were independently read for this report.

There is **no114b desktop build or native run**. The desktop build was deliberately deferred until the actual campaign-script blockers are implemented. Historical initial114 and114a check failures remain recorded in `integration114-check-result.json`; only114b is the clean check.

## Actual runtime history stays versioned

- **112:** the840-frame real build/save/demolish/reset/load/post-load-demolish route passed. Copper165 and Duo250HP were saved/restored; demolition returned copper183. This is the installed gameplay baseline, not a full campaign/all-family proof.
- **113b:** Campaign opened a real `Rules.bannedBlocks must be an array` dialog. The process naturally exited0, but no campaign/Research/sector was reached; this run is a failure.
- **113c:** after the one-file Rules ObjectSet correction, the same route genuinely reached campaign choice, GroundZero selection and Research. Launch then exited1 with `Instruction not yet ported: spawnwave`, before landing or sector-save creation. No progressing Universe/campaign frame was accepted.
- **Original GroundZero map readback:** five actual world-processor code blocks require `spawnwave`, `setrule` and `cutscene`. These three opcodes remain absent from the114b assembler. The original map and extracted-code SHA values were checked; this is a read-only diagnosis, not another runtime test.

## Retained playable artifacts

Root `Mindustry.exe` remains **112**, SHA256 `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`. The embedded-assets `dist/Mindustry-Bundled.exe` remains **Bundled112**, SHA256 `f9470e0983af978b4725521f8f14bb0e0b3b2668569e975ef67e48f1fd2ffd71`. Its one isolated startup rendered the real menu with the original112 child and embedded assets; it is not a114b artifact. Neither artifact was changed by this review or this source checkpoint.

## Evidence

- `diagnostic114b-src.json`; `check114b-{command,evidence,errors}.json`; `check114b-exit.txt`.
- `integration114-check-result.json`; `wave114-merge-result.md`.
- `native112-result.md`, `root-artifact-112.json`.
- `native113b-result.md` / `native113b-acceptance.json`.
- `native113c-result.md` / `native113c-acceptance.json`.
- `native113c-groundzero-mlog/evidence.json` and its five original `.mlog` extracts.
- `bundled112-native-result.md` / `bundled112-native-acceptance.json`.

The accompanying JSON binds these records to SHA256 values. This review read source/evidence and wrote only the two scope reports; it ran no Git, Cargo, game or tests, and changed no source/candidate/docs.
