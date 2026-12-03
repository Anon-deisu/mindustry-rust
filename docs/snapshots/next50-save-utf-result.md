# Save overwrite Java UTF overflow

Actual implementation edit: `crates/mindustry/src/game/rules.rs` only. No Cargo, tests, game, Git, or EXE replacement. Rustfmt parse-only succeeds.

## Concrete root cause

The actual initial `native49-build-data/saves/0.msav` and restored initial `native49-save-data/saves/0.msav` were decompressed read-only. Their metadata rules values are 5,640 bytes; no initial metadata value approaches 65,535. Initial save occurs before the first simulation update.

`Logic::sync_runtime_rules` reads `state.rules.teams.get(team).cheat` for every team 0..255. TeamRules.get initializes the original lazy TeamRule entry, so after simulation all 256 entries exist. The former derived TeamRule Serialize writes every field. Reconstructing this from the actual initial rules yields a 152,414-byte rules string. Save metadata writes the rules JSON via Java modified UTF with the correct u16 length limit; this explains why normal later saving fails while the initial automatic save succeeds. The byte reconstruction is source-derived evidence, not a new runtime pass.

Original `Rules.java:419-439` serializes every non-null team entry through `json.writeValue(..., TeamRule.class)`. Arc `Json.java:34,280-310` defaults usePrototypes=true and skips fields equal to its no-argument TeamRule prototype. Current Rust had not implemented this behavior.

## Actual correction

TeamRule retains derived Deserialize with its original defaults. Its new Serialize emits only fields different from `TeamRule::default()` in original field order. TeamRules still emits every initialized entry, including empty objects; no team or nondefault data is dropped. Derelict protectCores=false/checkPlacement=false remain serialized because prototype is the no-argument constructor, NOT TeamRule::new(derelict). Float comparison uses bits so Java Float.equals signed-zero semantics are preserved; prototype floats are all finite.

The same read-only size reconstruction using prototype omissions yields 7,303 bytes. The Java UTF limit, metadata format, actual game state and save error propagation are unchanged. No truncation, increased limit, fallback save or caught-and-ignored error was added.

Parent can build an immutable snapshot49 plus this exact rules.rs and repeat the physical save/reset/load route. Normal overwrite/roundtrip is not accepted until that runtime evidence exists. Broader Rules JSON default omission and the existing eager all-team runtime scan remain separately scoped; this patch corrects TeamRule canonical serialization rather than claiming all JsonIO fidelity.
