# 115r visible foreground acceptance

**Accepted scope:** actual Settings frame caps and VSync, on-screen FPS, original Wasteland world sprite rendering, and normal UI exit. This is not full-game completion.

- One process: PID 24992 / HWND 789768; natural exit code 0.
- Observer, game, and foreground were in Session 1 on the Default desktop. All 16 observations reported the game as foreground and GUI focus, with DWM cloaked=0. The temporary TOPMOST activation was removed before measurement.
- No `--hidden`, frame limit, inspection script, `--map`, or prewritten preferences. Real Win32 mouse/keyboard input and actual screen-client captures were used.
- Each of the six FPS captures followed a measured stable wait exceeding 2.2 seconds.

| Actual setting | Observed FPS |
|---|---:|
| Unlimited, VSync off | 80.2 |
| Cap 30 | 29.8 |
| Cap 60 | 59.0 |
| Cap 120 | 78.5 |
| Unlimited, VSync on | 30.0 |
| Unlimited, VSync off again | 78.6 |

The 120 setting did not produce 120 FPS under the current rendering workload. Earlier unfocused runs are not used to calculate a foreground speedup ratio.

## Actual world: Wasteland, not Maze

`native115r-visible-world-observed-wasteland.png` shows the real Core, terrain, and HUD. The runtime-generated v13 save also records `mapname=Wasteland`, width 300, and height 300.

Preserved filename corrections:

- `maze-search` and `maze-world`: actually the main menu. The performance panel correctly consumed clicks on the covered Play button.
- `maze-search-confirmed`: actually the map selection page with an empty search and Wasteland as the first card. The Unicode SendInput packet did not populate the search.
- `maze-world-confirmed`: actually the initial Wasteland world, not Maze.

None of these filenames establishes a Maze pass. The panel was disabled through the real Developer checkbox before entering the world. Final preferences are `fpscap=245`, `vsync=false`, and `process-performance-stats=false`.

## Evidence and scope

The fixed source's 1,791 files matched their recorded hashes. The native owner did not modify the root executable, dist, or user profile. Historical 115p performance drag/scale/persistence and 115c acceptance remain their original versions, not relabeled 115r runs.

The authoritative acceptance is `native115r-visible-acceptance.json`:

`61899ea86f176370698b5f2ae8a5e3ec19d4ce78ec13c10e07632b1532e43bc6`

The immutable run record is `native115r-visible-run.json`:

`f6d766ef11bda6dfa6b68ac3adf9774f35147c9dbbbcd46b5ce44a546944979b`
