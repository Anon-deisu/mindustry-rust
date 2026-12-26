# Rust port architecture

## Workspace

- `crates/mindustry` contains the Mindustry packages and the Arc primitives they use.
- `crates/desktop` owns the native window, OpenGL submission, font rasterization,
  image decoding, device audio, clipboard, and operating-system integration.
- `Cargo.toml` pins the upstream Mindustry and Arc revisions. `Cargo.lock` pins
  Rust dependencies. The port does not consume the previous Rust repository's code.

Java packages retain their directory structure. Rust keyword names map as follows:
`async` → `asyncs`, `mod` → `modding`, and `type` → `type_`.
Implementation files identify their Java source with `// Source: ...` comments.
These comments establish traceability, not completion of the source class.

## Shared data

The crate root defines the wire/storage-sized identifiers:

| Rust alias | Representation | Meaning |
| --- | --- | --- |
| `ContentId` | `i16` | Content ID within a content type |
| `TeamId` | `u8` | Team ID |
| `EntityId` | `i32` | Entity instance ID |
| `TilePosition` | `i32` | Packed signed 16-bit x/y tile coordinates |

`ctype::ContentType` retains upstream ordinals, including obsolete entries.
`content::ContentRegistry` owns the content-name/ID correspondence. Content JSON
codecs receive this registry where the upstream format stores names rather than
numeric IDs. Arc/Jval asset JSON and game-content JSON are separate formats.

Java `float`, `double`, and `long` map to `f32`, `f64`, and `i64`. Shared geometry,
colors, random generators, and noise are implemented once under `arc`, rather
than independently inside each gameplay module.

## Runtime ownership

`core::World` is the authoritative tile grid and building store. It also holds
block definitions, floors, and the logistics, production, defense, and processor
runtimes. Simulation, editor, map IO, pathfinding, and rendering use this same
world. A building is referenced by entity ID or packed tile position; adapters
do not maintain a second copy of the building's inventory or health.

`core::Logic` owns the game-loop state. The desktop application uses that state
for map loading, play/pause input, simulation updates, and rendering. Runtime
traits isolate access to this state; a trait declaration alone is not a working
integration. Their concrete adapters live with the corresponding gameplay module.

Canonical item inventories can be shared by cores and linked storage, matching
upstream object-reference semantics. An explicit deep copy is distinct from
sharing an inventory.

`Logic.players` owns the single `PlayerWorld`. The desktop retains only its
local player's identity; `Groups.player` order comes from `EntityIdGroup`, not
the backing map's key order. Player updates occur after unit/bullet physics and
before effects and the miscellaneous entity group.

`BuildPlanRef` shares a plan's identity across a builder queue and its assisting
units. Its explicit `copy()` creates a new plan, whereas `clone()` retains the
same plan. Unit allocation identity is separately represented by `UnitRef`:
network IDs may change during payload transitions. Consumers are being migrated
to this provider; ID-based weapon targets and other unmigrated references remain
tracked work, not equivalent object references.

## Integration checks

One coordinator runs Cargo commands for the shared worktree. Module authors
receive diagnostics for their own files rather than launching competing builds.

```text
cargo check --workspace --locked
cargo build --workspace --locked
```

Build logs belong under `target/verification`. Compilation establishes type and
link consistency only. Game-feature, file-format, and UI equivalence still
require their own concrete runtime evidence and remain tracked separately.

For a runtime verification, briefly stop source writes, copy both manifests,
the lockfile and all crate files, verify their SHA256 values, then release the
worktree. Build the immutable copy with a separate target directory. Runtime
logs record that executable's hash, input script and captured frames. Corrections
produce a new named snapshot; they never silently alter a previously verified
snapshot. Files present in a snapshot but not exported by a module are not
counted as compiled implementations.
