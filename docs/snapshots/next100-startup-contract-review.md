# Startup loading contract review

Read-only review of the new main-thread startup loader, Application loading functions, GPU API and shared GL ownership. No source edits, Cargo, tests, game runs or Git operations.

## Concrete findings sent to the implementation owner

1. **Current-size handoff:** `Application::create_window` captures `window.inner_size()` before its first await and later passes this stored size to `Ui::resize`. During an await, `ClientLauncher::window_event(Resized)` already resizes the real GL surface. A resize while loading therefore leaves UI bounds at the earlier size unless handoff reads the current physical size. Original ClientLauncher.java completion calls `super.resize(graphics.getWidth(), graphics.getHeight())` using current values.
2. **DPI handoff:** the loading event branch has no `ScaleFactorChanged` handling. `LoadInput.ui_scale` reads the new real window scale every render, while the tech glyph rasterization remains at its old scale. The regular Renderer font-loading stage can likewise precede a later loading-time DPI change. Preserve the real font/geometry scale together and refresh current size/scale at handoff.
3. **Graceful close during loading:** CloseRequested exits the event loop, but ClientLauncher.exiting forwards only when a complete Application has been installed. Once Application::new has written launchid.dat but is still suspended at a loading checkpoint, a normal user close leaves the launch marker behind. Original ClientLauncher.exit calls Vars.finishLaunch without a finished check. This needs the same true settings/launch ownership during cancellation, not a second Settings object or fabricated successful launch state.
4. **Live settings metric:** settings_keys is assigned only at preferences() (or resumed initialization) and is subsequently a copied count. Mods/content initialization/unlocks can mutate the actual Settings while loading. The source LoadRenderer bar evaluates settings.keySize() at each draw. The displayed count should be refreshed from the actual owner rather than described as fully live.

These are source findings, not native reproductions. The parent owns fixes and final acceptance.

## API and ownership checks that matched

- Exactly 31 initial task names in the immutable queue match the main function checkpoints in order. The renderer-only resume queue starts at index15 (`renderer`) and matches the native-only function checkpoints. Completion advances only after a real operation returned successfully; no random/time-simulated progress is used.
- LoadRendererGpu real methods exist for new(&gl, assets), load_tech, tech_metrics, render_stencil, render and consuming dispose(self,&gl). Core scene exposes draw(&LoadInput)->LoadFrame.
- Ui::new now takes Bundle, version, canonical stone ContentRef and the actual loaded SettingsMenuDialog. The main call obtains `world.block_ref(Blocks::STONE)` after base content creation. No placeholder Block identity is created.
- Saves::load_slots accepts the final BlockStore argument used at the new call site.
- Renderer has a single Rc<glow::Context> field, and its only new() call passes the same existing loader GL handle. Existing GPU helpers take &glow::Context and receive &Rc via deref coercion. No GL context is cloned.
- NativeWindow contains Renderer first and an Rc<NativeDisplay> second. Its Deref projection exposes the same context/surface/window. Loader owns the same display handle during loading. Renderer is disposed while the context owner remains alive.
- `LoadFuture` deliberately has no Send bound. Winit polls it only on the current event-loop thread. Keeping World, Rc, RefCell, GL and Application values across async awaits does not require unsafe Send or worker transfer.
- Current awaited operation is only YieldFrame, whose first poll returns Pending and next poll Ready. The event-loop driver explicitly requests redraws/advances hidden windows and does not depend on a future worker waking Waker::noop.
- CPU core count is real available_parallelism; GL version is the actual glow context version; heap is queried rather than substituted with OS RAM/working-set values.

## Windows heap FFI

Compared with installed Windows SDK 10.0.26100.0 `um/heapapi.h` and cached windows-sys 0.61.2 `Windows/Win32/System/Memory/mod.rs`.

- The SDK declares BOOL WINAPI HeapSummary(HANDLE,DWORD,LPHEAP_SUMMARY).
- The struct is DWORD cb followed by four SIZE_T fields: allocated, committed, reserved, maxReserve. Rust repr(C), u32 then four usize fields matches native padding and width; cb is populated with size_of.
- windows-sys binds the function to kernel32.dll with the system ABI, confirming the library used here.
- The native return value is BOOL/i32; the implementation propagates an actual failure using last_os_error.
- GetProcessHeap returns a real HANDLE and Rust's Windows System allocator uses the process heap. This statistic is native process-heap allocated bytes, not Java managed-heap equivalence, total process memory or GPU memory. Other platform branches remain explicitly unavailable instead of inventing a number.

No concrete new compiler type/signature failure was proven by this read-only pass. This is not a substitute for the root's fixed workspace build.

## Final readback of owner corrections

Read-only follow-up, restricted to the four reported hunks and the NativeWindow ownership replacement.

- **Tech DPI:** fixed in StartupLoader.render. The real current window scale is compared to the loaded tech scale; a change calls the actual load_tech path, which clears the old glyph GPU textures and loads the same original tech font at the new scale. No fake size or alternate font was introduced. Ordinary gameplay-font DPI behavior remains separately scoped by the owner.
- **Settings metric:** fixed by stage_settings(name, &mut original Settings). The real key_size is copied immediately before each actual loader stage render; the same mutable Settings borrow remains in the main-thread future across YieldFrame, so no other stage can mutate it during that displayed checkpoint. The final render receives one more current count after the launch operations.
- **Graceful close:** the window handler now marks the shared cancellation signal and advances the pending future. Initial settings-stage cancellation precedes creation of a launch marker. Later early-Application stages call finish_launch and force_save on the same Settings instance before propagating the explicit cancellation. After Application exists, application_ready skips that early cleanup, returns the actual Application, and allows the original Application.exiting path to do its one normal cleanup. Non-cancellation errors keep their error status and do not report successful launch.
- **Native ownership:** NativeDisplay and NativeWindow now directly hold clones of the same Rc<Context>, Rc<Surface> and Rc<Window>; the former whole-NativeWindow Deref projection is gone. This permits independent renderer/window field borrows. glutin 0.32.3 surface operations take &Self::Context, so normal Rc deref coercion applies; there is no generic trait bound requiring Rc itself to implement the context trait.
- **Current-size handoff:** the stored pre-await size was removed, but the newly read size still precedes the final map-previews and launch awaits. A resize at either remaining checkpoint can still precede handoff. The implementation owner was sent one final precise fix: resize the actual application's UI from its current native window after create_window.await and loader.finish, immediately before returning it, with no later await. No other broad re-audit was performed.

This follow-up found no additional concrete borrow/signature mismatch. The final handoff-size point above must be confirmed separately before marking all four corrections closed. No compilation or native execution was performed.

### Final handoff-size correction confirmed

The final current-size point is now closed. The actual startup future reads `app.native.window.inner_size()` and `window.scale_factor()` after `app.create_window(...).await` and `loader.finish()`, calls `app.ui.resize` on the same application, and has no later await before returning it. The earlier stale-size window is therefore removed. All four narrow findings in this report are now addressed within their stated scope; ordinary gameplay-font DPI handling is not included. This is a readback conclusion, not a compiled or native acceptance.
