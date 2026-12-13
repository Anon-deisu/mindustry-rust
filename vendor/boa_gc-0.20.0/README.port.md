# Local Boa0.20 GC correction

This directory retains the published boa_gc0.20.0 source and normalized Cargo manifest. The source commit and each original file hash are in source-lock.json. MIT and Unlicense notices from that exact source commit are included.

Only src/lib.rs behavior changes. Each of the three weak/ephemeron marking queue drains must mark an unmarked strong node before traversing its outgoing edges, just as the preliminary strong-root phase already does. The0.20 weak drains called trace_fn without marking, so a reachable JS realm cycle queued its own edges indefinitely. Native Console evaluation reproduced this as a VecDeque allocation request of8GiB in Collector::mark_heap at original lib.rs387. The correction retains weak reachability and collection; it does not cap allocations, disable weak maps, retain every JS receiver, or change the collector's thresholds.

Current upstream Boa uses the equivalent marked-node traversal in Tracer::trace_until_empty for all four phases. This package backports only that invariant without upgrading the engine or changing its API. weak-marking.patch records the exact change against the published source. Existing upstream test sources are retained but no test was added or run for this port correction; the necessary validation is the same native Console/UI reproduction after rebuilding.
