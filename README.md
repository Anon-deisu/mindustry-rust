# Mindustry Rust port

**Unfinished full-port project: snapshot105 Windows source checkpoint.**

**Source implementation:** this fixed checkpoint adds editor/library/metadata/assets/objective tools, Mod browsing/reload, selected power and repair blocks, command/network paths, and mixed-entity/environment rendering. The diagnostic102 workspace check and snapshot105 desktop build passed; [fixed-source scope](docs/snapshots/snapshot105-source-scope.md) separates each implementation from its runtime coverage.

**Actual native acceptance:** the unchanged diagnostic102 gameplay base passed construction/save/reset/load. Snapshot105 passed EditorMaps -> NewMap -> MapInfo -> six empty Assets tabs -> Save with real 200 x 200 map metadata persistence. Root visually accepted the new icon corrections; six complete MapInfo buttons measure within 0.5 px and the two library footers at 0 px. The clipped seventh MapInfo button is not a full-layout acceptance. Full gameplay and original-UI fidelity remain unfinished.

See [exact checkpoint and evidence](docs/SNAPSHOT105.md), [source inventory](docs/PORT_STATUS.md), [asset staging](docs/ASSETS.md), and [licenses](NOTICE). Earlier runtime evidence keeps its original executable and date. File associations are not completion percentages. Executables and generated assets remain separate local deliverables.
