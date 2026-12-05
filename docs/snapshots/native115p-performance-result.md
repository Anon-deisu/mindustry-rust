# Native115p user performance UI: passed

Fixed1791-file source manifest `9a715c9d4f6dfe5588563574e8ff44acb6c95f77b29754d5f7e377d3f9293add`; EXE `d00f58593a9ab2406b045132e8ef97ae009c23126cff2223ca105e99ca767f98`. Workspace check/build0. Root personally viewed the seven key images and accepted the requested feature.

## Actual UI actions and paused FPS

Primary PID **34016**,260frames, natural exit0; `2026-12-05T07:48:15.576232+00:00` -> `2026-12-05T07:48:29.031715+00:00`. Fresh profile had no preseeded statistics setting. Actual input opened Pause -> Settings -> Developer and clicked the previously unchecked process-statistics checkbox.

At all five trace points25/65/110/160/240, the game remains Paused and tick is exactly **36.46864222432487**. The visible FPS row changes from sampling at65 to **29.9** at110, **30.0** at130, **30.1** at160; this demonstrates real presentation-clock statistics while simulation is stopped. Real PID/CPU/memory/thread/I/O rows are also present.

## Actual movement and resizing

The visible plus button grows the header from525 to577pixels wide; the real minus button returns it to525. Title dragging moves the whole panel by **(+300,+200)** pixels. Wheel+3 then-2 grows/reduces the whole panel and text; measured header widths are525 ->682 ->576. These are actual image changes, not merely input coordinates. Native PNG raster geometry and hashes are recorded in native115p-performance-geometry.json.

Normal exit writes actual settings:
- process-performance-stats=true
- x=0.37735849618911743
- y=0.319642037153244
- scale=1.0999999046325684

## Minimal persistence reopen

Same EXE, same actual profile, **no input script or settings edit**. PID **45748**,40frames, natural exit0; `2026-12-05T07:49:54.961515+00:00` -> `2026-12-05T07:50:00.135314+00:00`. Reopened menu shows FPS30.0 and exactly the prior reduced header raster bounds left296/top203/width576/height67. Settings.bin SHA stays `b773d35788bb18982c7956fcb5e3d9f36b41062aaee2a8049f15fd96ec58a7c5`. This proves restored persisted position/scale, not just successful writes.

Both runs have no logged panic/stack overflow/GL error and have ended. No network run, source modification, Cargo/tests/Git, state injection, extra retry or artifact installation was performed by this native owner. Root115c and dist remained unchanged during the actual runs; build/bundle owners handle separately authorized installation.

Evidence: native115p-performance-acceptance.json; both run/preparation records, original events/logs,10 actual PNGs, decoded settings and geometry measurements.
