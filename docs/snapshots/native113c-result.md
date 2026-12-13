# Native113c campaign verification: FAILED at unported spawnwave

The exact113b Campaign route was replayed once after the real single-file Rules ObjectSet correction. Only output prefixes/profile changed; all actions and frame timings remained unchanged.

- Immutable source: `diagnostic113c-src`; manifest SHA256 `d5c9d11ca5d580c1fb4f120b272dd3b9c449fe1353387a69892d06a8c554467b`.
- Fixed EXE SHA256 `6c237972d9948a7be77e7ac1103e23c3504d088d64acce3e25c77630048da8ed`.
- Check/build0,1766 source files verified; only `game/rules_json.rs` differs from113b.
- Actual PID **47840**, fresh profile, natural **exit1**.
- Start `2026-12-05T04:43:40.492124+00:00`, end `2026-12-05T04:43:50.649926+00:00`; requested580-frame limit was not reached.

## Actual progress past the prior defect

All three produced screenshots were viewed:

1. Frame55 `native113c-campaign-choice.png`: actual Serpulo/Erekir campaign selection; the previous Rules.bannedBlocks error is gone.
2. Frame95 `-sector-selected.png`: actual Serpulo and GroundZero sector panel with Launch.
3. Frame130 `-research.png`: actual Serpulo research tree and planet-items header.

This demonstrates the Rules correction and Research UI entry, not a successful playable campaign.

## New actual blocker

After the original Launch clicks at170-172, the process exited before the first campaign-landing trace at230. Original stderr ends:

```text
Error: "Instruction not yet ported: spawnwave"
```

No landed/final PNG and no sector MSAV were produced. No progressing campaign or Universe frame was accepted. The original failure and all partial outputs are preserved, and the new blocker was sent directly to root, campaign owner and build owner for the original logic implementation fix.

## Evidence and retained usable artifact

`native113c-campaign-run.json` records exactargv, fixed source/EXE/build hashes, PID, natural exit and all log/capture/profile hashes. `native113c-campaign-profile-state.json` records decoded actual settings and the empty save list. `native113c-acceptance.json` separates observed partial progress from unreached runtime scope.

Root EXE remains verified112, SHA `2fd61ce60784c0d183456e0d21ae2f0909319b0fe040f0eb95c339033623f72f`, checked before/after.113b failure evidence was not changed. No retry, state injection, source edit, Cargo/tests, Git or root replacement. Native slot released pending the actual correction.
