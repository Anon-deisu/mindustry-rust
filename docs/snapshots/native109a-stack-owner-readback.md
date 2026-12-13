# Heap-owner fix: actual 109a readback

Read-only inspection of the root's completed 109a build/run and its matching PE/PDB confirms the correction. No new game process, build, test, or Git command was started by this inspection.

| Actual machine-code frame allocation | 107 | 109a |
| --- | ---: | ---: |
| main | 81,880 B | 1,000 B |
| ClientLauncher::advance | 162,008 B | 280 B |
| ClientLauncher::start async poll | 404,776 B | 7,064 B |
| Application::new async poll | 259,912 B | 179,064 B |
| **Nested total, excluding winit/callees** | **908,576 B** | **187,408 B** |

These four nested frames lose 721,168 bytes. The executable's main-stack reservation remains **1,048,576 bytes**. No stack-size increase was used.

The actual PDB owner types also contract as intended: ClientLauncher 81,208 → 328 bytes; LoadFailure 80,904 → 24 bytes; outer startup future 170,360 → 89,480 bytes. Application remains the same original object layout; its pointer is now transferred through the async output and long-lived owner paths.

The root's `native109a-startup-run.json` records PID 48948, natural exit **0**, the original hidden five-Application-frame scene, successful stage 31 `complete` capture with 31/31 real tasks, and `native109a-startup-menu.png`. stderr records the normal first frame and no stack overflow.

Machine-readable evidence: `native109a-stack-owner-readback.json`, `native109a-stack-symbols.json`, and `native109a-type-layout.json`. The exact two-file overlay remains unchanged at manifest SHA256 `46cde4d93dc5171b4660a060b1efd4eb151559663a4a09868a57d11553e14127`.
