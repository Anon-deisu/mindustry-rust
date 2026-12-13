# next96 BlockStore / exact class implementation result

## Actual source changes

- Added `crates/mindustry/src/world/block_store.rs`.
- Added `crates/mindustry/src/world/block_class.rs` through delegated exact-class owner.
- Added `Content::reference_count()` to `ctype/content.rs` using the existing identity Arc; no new identity was introduced.
- Exported BlockStore and BlockClass from `world/mod.rs`.
- Narrow `core/world.rs` edits only: `blocks` field becomes BlockStore, `World::new` accepts that owner, new Tiles construction receives the same active AIR ContentRef, current/original block accessors.
- `world/block.rs` was not edited: exact class lives in the private store entry, and the existing `Block.legacy` field moves unchanged as part of the original body.

## Frozen, implemented owner API

```rust
BlockStore::new() -> BlockStore                 // also Default
store.declare(Block, BlockClass) -> ContentRef  // moves base once
store.current_ref(ContentId) -> ContentRef
store.current(ContentId) -> &Block
store.current_mut(ContentId) -> &mut Block
store.resolve(&ContentRef) -> &Block
store.resolve_mut(&ContentRef) -> &mut Block
store.class(&ContentRef) -> BlockClass
store.snapshot_membership() -> Vec<ContentRef>
store.restore_membership(Vec<ContentRef>)
store.active()/iter() -> impl DoubleEndedIterator<Item=&Block> + ExactSizeIterator
store.for_each_active_mut(impl FnMut(&mut Block))
store.len()/is_empty()
store.get(usize) -> Option<&Block>
store.get_mut(usize) -> Option<&mut Block>
store[usize]                                   // active current body only
store.objects() -> impl DoubleEndedIterator<Item=&Block> + ExactSizeIterator
store.sweep_retired(&BTreeSet<u64>) -> Vec<u64>
```

World convenience boundary:

```rust
World::new(BlockStore, item_count, liquid_count)
world.block(ContentId) -> &Block               // current loader lookup
world.block_ref(ContentId) -> ContentRef
world.resolve_block(&ContentRef) -> &Block     // original active or retired body
world.resolve_block_mut(&ContentRef) -> &mut Block
```

The owner contains `active: Vec<ContentRef>` and private `objects: BTreeMap<u64, BlockObject>`, where the private entry holds `Box<Block>` and immutable BlockClass. Original identity resolution uses only object_id. There is no numeric ID fallback, body clone, Arc::make_mut or copied registry. Declaring an already-owned identity rejects a duplicate instead of replacing its original allocation. Membership restoration copies/moves only handles and never destroys retired bodies.

`sweep_retired` removes inactive bodies absent from the supplied graph's reachable identities, returning the identities whose subclass configurations must be removed in the same collector pass. It does not treat retirement as permanent retention. The retained graph owner is responsible for roots/edges and coordinated invocation; this store task does not rewrite that separate owner.

## Exact class

BlockClass includes all 155 fixed named Java Block classes (base Block plus 154 descendants), including four legacy classes omitted by the existing ClassMap. `Anonymous(&'static str)` stores the exact source declaration site: one site is one Java class, not one content instance. Different anonymous sites never compare equal to each other or to the named parent.

- `java_name() -> Option<&'static str>` gives named classes only.
- `declaration_site() -> Option<&'static str>` gives anonymous site only.
- `from_java_name(&str) -> Option<BlockClass>` accepts only exact qualified named classes.

Registration supplies the FINAL concrete class at the initial declare. Later two-phase subtype initialization borrows the same Block body and cannot change its class. No mutable subclass string is used to decide identity/class.

Class records: `next96-block-class-result.md`, `next96-block-class-coverage-review.md`.

## Parallel ownership / integration

API was sent to the lead, registration, Patcher and Tile lifecycle owners before implementation. Registration owns `Blocks.all`, constructor moves, and giant `content/blocks.rs`; families own their embedded-base removal and subtype object-ID dispatch. This task did not edit those files.

The store cannot turn existing competing body clones into one object by indexing them. All family whole-Block clone/write-back paths must be removed by their owners. In particular IndexMut/resolve_mut return the canonical mutable body for field mutation, not permission to replace it with another cloned Block. No global migration completion is claimed by this result.

When GC counts Content identity Arcs, call `block.reference_count()` without first retaining a temporary reference in the same expression. The API counts the original Arc directly; handle clones are only used when the caller actually needs an original-content reference.

## Verification

- New store/class files formatted and parsed successfully with rustfmt, edition 2024.
- Shared `ctype/content.rs`, `world/mod.rs`, `core/world.rs` parsed successfully with `--emit stdout --config skip_children=true`; not rewritten by rustfmt.
- Independent store review confirmed the Box/coercion, field borrowing, iterator traits and map retain signatures; no original-body fallback or clone found. The confirmed findings are recorded in `next96-block-store-review.md`; a service interruption was resumed only to write the existing result, without a duplicate audit.
- No Cargo, tests, game execution, Git or snapshot edits performed. Compile/runtime integration belongs to the coordinated acceptance pass.

## Follow-on: canonical subclass handles (implemented)

Added `world/block_definition.rs`, exported as `world::Definition<T>`. This uses a private `Rc<DefinitionObject<T>>` containing one original `ContentRef` and one `RefCell<T>` configuration body.

```rust
Definition::new(content: ContentRef, value: T) -> Definition<T>
Definition::clone() -> Definition<T> // manual implementation; no T: Clone
borrow() -> Ref<'_, T>
borrow_mut() -> RefMut<'_, T>
content_ref() -> &ContentRef
object_id() -> u64                   // original base content identity
allocation_id() -> usize             // shared configuration allocation identity
reference_count() -> usize          // Rc handle count, not Content Arc count
ptr_eq(&Self) -> bool
```

Debug is available when T: Debug. Ref::map / RefMut::map can project typed floor or subclass fields from the same borrowed body. No take-body, clone-T, unsafe, self-referential field guard or cross-callback lock API is provided. Callers release guards before World callbacks and reborrow the original body via a retained handle afterward. Patcher fields returned from a local RefMut must instead be consumed within a short-borrow callback.

Added `Content::object_id() -> u64` so the collector can read original identity and reference_count without creating a temporary handle.

GC contract agreed directly with the block_gc owner:

- `Node::Shared(8, allocation_id)` is the definition allocation node.
- Every original Block's subtype map handle contributes Block -> Shared (one counted Rc edge).
- Only the first shared-allocation scan contributes Shared -> Block from content_ref (the inner stores exactly one ContentRef regardless of handle clones).
- External Definition handles root Shared through its real Rc count and retain the original base.
- With no external references, the Block/config cycle is collectible. Subtype maps are not unconditional roots.

The new source and narrow Content/export edits passed rustfmt parse. The original store review already completed; restarting its reviewer for this new delta was rejected by the tool's thread limit, so this delta has only local source/parse verification in this result. No live work was interrupted and no repeated audit launched.
