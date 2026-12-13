# SetTile actual network receive and original lifecycle

## Implemented

- New `net/tile_calls.rs` implements the actual `Tile.setTile` body and deferred RPC reader. It reads all arguments in original order: packed tile i32, Block i16, Team unsigned byte, rotation i32. Resolution occurs at client packet delivery, not transport receipt, using current content membership exactly once and retaining the resulting original TileRef / ContentRef throughout the body.
- An absent tile returns only after all arguments were decoded, matching the source null-tile check. A non-null tile with null Block does not become AIR. Rotation is passed unchanged to the Tile/EditorTile implementation; normalization is not moved ahead of EditorTile's original comparison.
- The body dispatches through the actual receiver kind. Normal Tile uses its original World lifecycle. EditorTile uses the existing `MapEditor` instance and original reference setter, preserving undo, visibility and linked-render invalidation policy.
- Desktop `receive_client_rpc` now consumes `RpcId::SetTile`, through a narrow field-split `with_editor_services` adapter. The existing runtime-service construction is reused; no World, editor, settings or game state is cloned or reconstructed.
- Existing MapProcessors local Call.setTile now calls the same body, then emits the existing packet afterward. That narrow local call was applied by the coordinated stats/processor owner; it is not a second implementation.

## Direction, dispatch and loading

Pinned `Tile.java:847` is `@Remote(called = Loc.server)` with default server target. This means the server invokes/sends the packet to clients; it does NOT authorize client-to-server mutation. The existing schema (ID 130, priority 1, reliable, no forward) and Net endpoint gate already implement that direction. The server receive path rejects this packet before any application body, including the dedicated server. No accepting server branch was added.

The existing Net queue retains raw packets while the client is loading and delivers them through this same client dispatch after world loading. Consequently the reader binds to the delivered world's tiles/current Block membership, not an obsolete pre-load world. The receive body does not send or forward the packet.

## Verification and current scope

Only source comparison, independent narrow review, and syntax parsing were performed. Core and desktop edited files parse with rustfmt `--emit stdout --config skip_children=true`, exit 0. No Cargo, tests, game, Git, snapshot mutation or EXE operation was run.

Root's fixed check101 captured the first normal-Tile branch before the Result<Option<EntityId>> return was consumed. The actual live branch was then fixed to call that lifecycle with `?` and return `Ok(())`; it does not change World's API or suppress its error. Subsequent integrated typecheck and real networking acceptance remain root work.

Evidence: `next100-settile-source-review.md`, `next100-settile-files.json`, and the syntax outputs. No full multiplayer functionality claim follows from this single RPC implementation.

Independent final source/borrow review: `next100-settile-final-review.md/json` (four actual source hashes). No concrete new signature or borrow blocker found; this is not a substitute for the root integrated compile/network run.
