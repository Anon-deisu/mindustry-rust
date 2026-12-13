# Liquid flow source and observed-value interpretation

Read-only review of immutable snapshot81c source and parent-run evidence. No source edits, Cargo, tests, native runs or Git by this reader.

LiquidVoid.handle_liquid delegates to the same Building.liquids.handle_flow and does not add stored liquid. Canonical liquid/transfer_refs invokes it on the original resolved destination. handle_flow only records while the real module flow is attached; positive received amounts enter the class shared sums. Inventory zero alone is not receipt proof.

PlacementFlow is registered on actual Trigger.Update and samples before Time update. Hovering another original Building stops the old module, then attaches/updates the new one; nonbuilding hover does not clear next. The script625 mouse move to Void followed by650/800 traces leaves the same target until900. Real hover gates must succeed, and the reported attached status demonstrates they did.

Liquid poll interval10 simulation ticks, six-sample window, visual refresh15ticks. get_flow_rate returns units per second. No flow gives -1; attached but not ready stores -1 in display, returned as -60. Both negative values mean pending/unavailable, not zero throughput. has_flow_liquid becomes true after an actual positive receive sum is sampled.

Actual parent-run native81c-liquid.stderr.log: frame650 same LiquidVoid object4/id386/tile116,84 has Water=true and rate-60, inventory0. Frame800 has Water=true and rate620.00006u/s, inventory0. No hover switch occurs between625 and800; this is meaningful measured receiving flow on the real sink, not a synthetic counter or inventory inference. It establishes approximately620u/s for this run/window, not all settings or theoretical exact steady-state throughput. At900 the pointer returns to source, so later Void values need not preserve the old attached window.

Source matches pinned LiquidModule.java static six-window/10poll/15refresh and LiquidVoid.java handleFlow. No framebuffer/visual or arbitrary-liquid acceptance follows from this measurement.
