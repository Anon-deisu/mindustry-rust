# Native107 startup stack: binary evidence and heap-owner correction

## Observed failure and earliest boundary

`native107-startup-run.json` records the one native run, PID 28264, natural exit `0xC00000FD`. stderr reports the main-thread stack overflow. It produced only the naturally rendered settings and tech loading captures.

The actual profile contains `launchid.dat`, `assetCache/`, and `mods/`, but not `saves/`. The launch marker is written after `load_tech` returns. Execution therefore passed the tech task and entered the asset-cache/mod loading chain; the next startup interval contains base-content and UI construction. The 50 ms rendering budget explains the absence of intermediate task images.

## Actual 107 PE/PDB layout

The existing executable SHA256 is `e38404b99b696166018acb692438ce899a138dbb1261420e6054861df0969d34`. Its RSDS GUID and the existing PDB GUID match: `2ada33af-9d8a-4180-9afc-79990da0084f`, age 1. The PE reserves 1,048,576 bytes for the main stack.

| Compiled type | Bytes |
| --- | ---: |
| Application | 80,888 |
| Ui | 44,568 |
| Logic | 22,800 |
| World | 14,320 |
| ClientLauncher | 81,208 |
| LoadFailure | 80,904 |
| Application::new future | 88,240 |
| ClientLauncher::start future | 170,360 |

The actual machine-code prolog stack allocations are:

| Function | Bytes |
| --- | ---: |
| main | 81,880 |
| ClientLauncher::advance | 162,008 |
| ClientLauncher::start async poll | 404,776 |
| Application::new async poll | 259,912 |
| ContentLoader::create_base_content | 30,472 |
| Blocks::load | 11,608 |
| Blocks::into_world | 14,488 |
| Ui::new | 44,672 |

The first four allocations alone total 908,576 bytes before winit frames and the synchronous content-construction callees. Disassembly records the outer poll's direct call to the new poll, and the new poll's direct calls to ContentLoader and Ui. This identifies the startup ownership/async-return amplification: the large Application value is simultaneously represented in the launcher, the successful poll output, failure output, and outer async locals/temporaries. The existing outer future is boxed, but its by-value result still creates the large poll stack slots.

The 14,500-line Blocks::load body has only an 11,608-byte stack allocation in this build. Its existing canonical Box<Block> owners and content registration sequence remain unchanged.

Evidence: `native107-stack-symbols.json`, `native107-stack-calls.json`, `native107-type-layout.json`, and `native107-future-layout-review.md`. The two `inspect-native107-*.py` scripts only read the existing PE/PDB.

## Exact correction

`next-startup-heap-owner-overlay/` and `next-startup-heap-owner-manifest.json` contain two files against immutable `snapshot107-src`, with six replacements:

1. The actual Application producer returns `Result<Box<Self>, _>`.
2. Its final Application aggregate is placed in `Box::new(Self { ... })` before campaign initialization and before returning from the producer.
3. `LoadFuture` outputs `Result<Box<Application>, LoadFailure>`.
4. Both `LoadFailure.application` and `ClientLauncher.application` own `Option<Box<Application>>`.

There is one Application allocation. The same pointer moves through initial completion, native-window creation, failed loading, normal handoff, suspension/resume, and exit. World, Ui, Settings and their Rc references are neither cloned nor rebuilt. The runtime receives the original completed objects. The async output and failure channels now carry pointers instead of repeated 80,888-byte Application aggregates.

The same six exact replacements were applied separately to live, preserving its concurrent effects/campaign changes. The controlled overlay contains none of those other changes. Queue order, task operations, rendering/capture timing, close/save/error control flow, thread settings, and stack reservation are unchanged.

## Verification and freeze

- Two exact overlay files passed syntax-only rustfmt parsing, exit 0: `next-startup-heap-owner-parse.json`.
- Independent read-only review verified the six replacements, all owner/result types, success/failure/close/resume paths, unchanged 107 hashes, and live hunk preservation.
- Final overlay manifest SHA256: `46cde4d93dc5171b4660a060b1efd4eb151559663a4a09868a57d11553e14127`.
- No Cargo, tests, native game, or Git command was run by this task. The root builds and executes 109a from these frozen outputs.
