# 124b Console API read-only preparation

Source: fixed `diagnostic124b-src`. No game, Cargo, tests or source mutation performed by this reader.

## Rules shared collections

`console_rule_children.rs` exposes actual Rules fields `bannedBlocks`, `bannedUnits`, `revealedBlocks`, `researched`, `objectiveFlags`, `blockLimits`, `tags`. Set methods include `add`, `remove`, `contains`, `get`, `first`, `copy`, `equals`; `size` is read-only. `equals` compares **members**, not allocation identity. To verify the shared allocation, mutate an old receiver then read through newly fetched `Vars.state.rules.bannedBlocks`. A set copy must remain unchanged. All operations can be completed and restored synchronously:

```js
(()=>{const r=Vars.state.rules,s=r.bannedBlocks,c=s.copy(),b=Blocks.duo,old=s.contains(b);if(old)s.remove(b);else s.add(b);const shared=Vars.state.rules.bannedBlocks.contains(b)!==old,copy=c.contains(b)===old;if(old)s.add(b);else s.remove(b);return "set shared="+shared+" copy="+copy+" restored="+(s.contains(b)===old);})()
```

Expected `set shared=true copy=true restored=true`. No Events.fire or simulation advance occurs inside the command. Existing set membership is restored, including when Duo was already banned.

Rules scalar `buildSpeedMultiplier` is declared in `RULES_FIELDS` and get/set maps the actual `RulesRef` borrowed body in `console_event_objects.rs`.

```js
(()=>{const r=Vars.state.rules,old=r.buildSpeedMultiplier;r.buildSpeedMultiplier=1.25;const got=Vars.state.rules.buildSpeedMultiplier;r.buildSpeedMultiplier=old;return "rule="+got+" restored="+(r.buildSpeedMultiplier===old);})()
```

## Object::Unit round-trip

`console_event_objects.rs::config_arg` maps a native Unit receiver to `Object::Unit(UnitRef)`, and `config_value` maps that same reference back. `ConfigEvent` constructor accepts exactly `(Building, Player-or-null, Object)` and exposes `.value`. EventType proxy dynamically resolves `ConfigEvent` even though its short declared field list only names older event classes. Constructing a ConfigEvent does not fire it or change a building's actual config. `Unit.flag` get/set is present and updates the same UnitRef.

```js
(()=>{const u=Vars.player.unit(),e=new EventType.ConfigEvent(Vars.player.core(),Vars.player,u),v=e.value,old=u.flag;v.flag=12.5;const same=v===u,live=Vars.player.unit().flag;v.flag=old;return "unit same="+same+" live="+live+" restored="+(u.flag===old);})()
```

Expected `unit same=true live=12.5 restored=true`. This exercises the actual Object boundary without dispatching a fabricated gameplay event. Do not change Unit.id or remove the unit for this minimal check.

## Public Content.id

`console_content_host.rs::content_get` reads canonical content `.id()`. `content_set` accepts id and calls `.set_id(id)`. Builtin Items.copper retrieval keeps the declared identity handle; it does not relookup by the temporary public ID. A synchronous read/change/read/restore avoids allowing world systems to consume the changed index:

```js
(()=>{const c=Items.copper,old=c.id;c.id=old+1000;const live=Items.copper.id,same=Items.copper===c;c.id=old;return "content same="+same+" delta="+(live-old)+" restored="+(Items.copper.id===old);})()
```

Expected `content same=true delta=1000 restored=true`. While the temporary id is installed, call only the id getter/identity access; do not call module.get, itemSeq indexing, world serialization or simulation APIs. This verifies mutable public metadata while restoring before simulation resumes.

## Console child APIs

Actual unit child stack is exposed at `Vars.player.unit().stack`. Unit methods `item`, `itemCapacity`, `hasItem`, `acceptsItem`, `maxAccepted`, `addItem`, `clearItem` are bound in `console_unit_items.rs`; stack amount/item are read/write on retained ItemStackRef. A minimal read-only call is:

```js
(()=>{const u=Vars.player.unit();return "stack="+u.stack.amount+" capacity="+u.itemCapacity()+" accepts="+u.acceptsItem(Items.copper)+" max="+u.maxAccepted(Items.copper);})()
```

For ItemSeq constructor/copy/index round-trip without any game-world mutation:

```js
(()=>{const s=new ItemSeq();s.add(Items.copper,3);const t=s.copy();s.remove(Items.copper,1);return "seq="+s.get(Items.copper)+" copy="+t.get(Items.copper)+" total="+s.total;})()
```

Expected `seq=2 copy=3 total=2`. This is the actual native ItemSeq class, not a JavaScript object substitute.

Every suggested expression remains source-confirmed only until the parent observes the actual native Console output. Missing fields, errors or absent Console are failures for that expression, not successful coverage.
