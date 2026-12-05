# native107 startup: concrete future and owner layout

Read-only source and existing PE/PDB inspection. No Cargo, test, game, or Git invocation. No source edits.

## Binary identity

`inspect-native107-types.py` reads the existing PDB MSF stream directory and CodeView TPI records directly with Python. It confirms the PDB RSDS GUID and age against `snapshot107-bin/Mindustry.exe` before reporting type sizes.

- EXE SHA256: `e38404b99b696166018acb692438ce899a138dbb1261420e6054861df0969d34`
- GUID: `2ada33af-9d8a-4180-9afc-79990da0084f`, age `1`
- Evidence: `native107-type-layout.json`

## Actual compiled type sizes

| Type | Bytes |
| --- | ---: |
| `Application` | 80,888 |
| `Ui` | 44,568 |
| `Logic` | 22,800 |
| `World` | 14,320 |
| `ClientLauncher` | 81,208 |
| `LoadFailure` | 80,904 |
| `ClientLauncher::start` async block | 170,360 |
| `Application::new` future | 88,240 |
| `Application::create_window` future | 3,552 |
| `StartupLoader::stage` future | 56 |
| `StartupLoader::stage_settings` future | 112 |

The outer future owns `existing: Option<Application>`, later owns `app: Application`, and embeds the awaited `Application::new` future. `LoadFuture` returns `Result<Application, LoadFailure>` by value, and `LoadFailure` also contains `Option<Application>`. `ClientLauncher::advance` receives and routes those large values; the launcher retains an inline `Option<Application>`.

## Earliest-stage evidence

The last captured image is task 2, `tech`. Capture uses the real existing 50 ms budget, so skipped stage images do not identify the currently executing task. The run manifest records `launchid.dat`; `Application::new` writes this only after `load_tech` returns and task 3 (`assetCache`) begins. Initial future construction therefore completed and the same future resumed past the tech checkpoint.

The first following content-construction chain is:

```text
Application::new
  ContentLoader::create_base_content
    Blocks::load
    Blocks::into_world
      World::new
  Ui::new
  Logic::new
```

`World` is returned by value through `World::new`, `Blocks::into_world`, `BaseContent`, and then moved into `Logic`. The authoritative instance is not cloned in this chain. Most dynamic collections already store elements on the heap. One concrete inline contribution is `BlockIndexer::damaged: RefCell<[Vec<EntityId>; 256]>`, plus its optional array of 256 team-index Rc handles.

## Narrow owner correction design

Keep the actual Application in one `Box<Application>` through every success, error, resume, and handoff path:

- `Application::new` returns `Result<Box<Self>, Box<dyn Error>>`.
- `ClientLauncher.application` and `LoadFailure.application` become `Option<Box<Application>>`.
- `LoadFuture::Output` becomes `Result<Box<Application>, LoadFailure>`.
- The final constructor owns a boxed Application; no full Application is returned through async poll or moved into the launcher by value.

For the producer future itself, store the desktop-owned Ui and Logic in boxes from their first creation if the emitted poll-frame evidence requires further reduction. The corresponding `Application.ui` / `.logic` fields retain those same boxes. This removes the 44,568-byte Ui and 22,800-byte Logic payloads from the future's inline state while leaving the public `Logic.world`, `ContentLoader`, and game-core APIs unchanged. No clone of Application, World, Ui, or Logic is needed; only ownership of the existing boxes transfers.

`create_window`'s 3,552-byte state and the 56/112-byte checkpoint futures are not the large-state source. The parent task owns PE stack-frame attribution and the final minimal overlay choice.
