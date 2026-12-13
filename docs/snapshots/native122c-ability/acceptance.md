# 122c native acceptance: repaired shield composition and Join regression

The frozen desktop binary SHA256 ffb50027caf10b0e8f7d78deb31652fc4b967766873719b26a5f43d52e326b03 was used with source manifest 95f080a90a6d3860540919685c38bcc8ffa72193e0f05d506823c6203e656589. Two narrowly scoped native runs completed; no extra builds or test suite ran here, and no production files or delivered EXE were changed.

## Shield repair

PID 8632 ran the previously successful real Menu -> Maze -> Sandbox -> PayloadSource -> localized Quasar search route for620 frames and exited0. The current user settings were copied byte-for-byte into an isolated profile. Its enabled process statistics overlay was moved to the lower left by actual title drag before the route; no preferences were preseeded to hide rendering or input behavior. Native trace confirms source tile(111,89), type7 Quasar units, and real world updates: one Quasar atframe450, four at510, seven at600.

Directly viewed first-quasar.png and hover-795.png show the repaired result. Ground textures, ore, source, core and Quasar bodies remain visible through the translucent shield. Its gold perimeter and animated stripes remain visible; the previous fully opaque gold fill is gone. The live hover panel still shows the Quasar name, health bar and shield-capacity bar. The OCR record corroborates those labels.

This accepts the actual demonstrated Quasar animated-shield composition and live AbilityRef hover. It does not extend to damage absorption/break/recharge/death, every shield type, or save/load.

## Join regression

PID41020 used a separately copied current user profile and the existing115t successful Play -> Join input route, for220 frames, exiting0. The native join-later.png shows the actual Join page with local, remote and community-server sections. Community servers were not disabled or preseeded. The remote HTTP request was closed by the remote host(os error10054) and displayed in the community area; the application remained running and completed naturally. Therefore the main-menu immediate-click crash regression passes, while successful community-list retrieval and server connection are not claimed.

Original user settings SHA256 stayed586b871f37fa1d1d2b996c6588764c0d4b2530aba5225e264d3f0e1c60613851 in both runs. Both native processes have exited; the window owner is released. The previous122b partial/failure records were not changed.
