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
