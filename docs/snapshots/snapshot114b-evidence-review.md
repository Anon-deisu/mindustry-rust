# Snapshot114b source-only evidence review

Status: **PASS for a source-only progress checkpoint**. This is not native approval or a new runnable release.

## Fixed source and compilation

- `diagnostic114b-src.json` SHA256 `a5e7332c6dd44699ba6f863925d881c253616d48e981393c75be1a524902910d`.
- All **1775** frozen paths and complete byte hashes match; no extra source files.
- Actual recorded command is workspace `cargo check --offline --locked --message-format=json`, bound to this fixed manifest. Exit **0**, errors **[]**, and the actual final compiler JSON is `build-finished/success=true`.
- The check evidence explicitly defers desktop build pending the real map-instruction repair. No build114b or native114b evidence exists. No tests were run for this review.

## Preserved real failures

- **113b**, PID4848, natural exit0: rejected for the real `Rules.bannedBlocks must be an array` dialog; it never reached sector gameplay. Its five captures, raw logs, input, run/profile records, fixed executable and manifest hashes match. Exit0 is not treated as success.
- **113c**, PID47840, natural exit1: the single Rules correction reached campaign choice, GroundZero selection and Research. Launch failed with the raw stderr line `Error: "Instruction not yet ported: spawnwave"`. Its three actual captures, raw logs, input, run/profile records, fixed executable and manifest hashes match. Landing/final captures are absent and no sector save exists.
- All **8** historical PNG files pass signature/chunk CRC/length validation. This review checked binary integrity, not a new visual playthrough; the partial visual scope comes from the original runner/root observation records.
- The113b/113c input actions and timing are byte-identical after output-prefix substitution.

## Real map boundary

The original GroundZero MSAV, official planet mapping and all **5** extracted processor byte hashes match their recorded evidence. The script intersection is **spawnwave, setrule, cutscene**. The fixed114b assembler still has no dispatch arm for any of these and retains its real `UnimplementedInstruction` error. Later113d/115/116/117 work is not included in this source snapshot. No successful campaign landing, Universe progression or save is inferred from the source check.

## Preserved runnable artifacts

- Root `Mindustry.exe` is still **112**, SHA256 `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`.
- `dist/Mindustry-Bundled.exe` is still bundled **112**, SHA256 `f9470e0983af978b4725521f8f14bb0e0b3b2668569e975ef67e48f1fd2ffd71`; its embedded game matches the same112 hash and its separately dated native acceptance record is intact.
- Neither artifact is relabelled114b.

Complete evidence hashes and PNG dimensions are in `snapshot114b-evidence-review.json`. The only writes were these two review files; no source/candidate edits, Cargo, native, tests or Git operations occurred.
