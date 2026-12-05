# Mindustry Rust port

**Unfinished full-port project: snapshot112 Windows source checkpoint.**

**Source implementation:** this fixed checkpoint integrates original-reference UnitGroup membership, shared ConsumerRef ownership, target/logic/weapon/payload references, actual-frame effect dispatch, transport initialization and placement/builder-plan/build-turret paths. Its full offline/locked workspace check and desktop build passed. [Fixed-source scope](docs/snapshots/snapshot112-source-scope.md) separates compiled implementation from actual behavioral coverage.

**Actual native acceptance:** one necessary 840-frame run passed the existing construction/save/demolish/reset/load/post-load-demolish route on112. Root inspected the restored Duo and subsequent demolition frames. The eight accepted109b UI files are byte-identical; earlier109b editor and109a staged-startup acceptance remain separately dated, not repeated or relabelled112. Specialized new-family behavior, full gameplay and original-UI fidelity remain unfinished.

See [exact checkpoint and evidence](docs/SNAPSHOT112.md), [source inventory](docs/PORT_STATUS.md), [asset staging](docs/ASSETS.md), and [licenses](NOTICE). File associations are not completion percentages. Executables and generated assets remain separate local deliverables.
