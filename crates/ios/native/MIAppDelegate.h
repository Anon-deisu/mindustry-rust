#ifndef MINDUSTRY_IOS_APP_DELEGATE_H
#define MINDUSTRY_IOS_APP_DELEGATE_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* All entry points run on UIKit's main thread. native is borrowed from the
 * AppDelegate and remains alive until mindustry_ios_destroy has returned.
 * UTF-8 result strings remain valid until the next call on that native owner. */
int32_t mi_ios_run_application(int argc, char *const argv[]);
void *mi_ios_root_controller(void *native);
const char *mi_ios_bundle_assets_directory(void *native);
int32_t mi_ios_install_crash_logging(void *native);
const char *mi_ios_native_last_error(void *native);

void mi_ios_surface_size(void *native, uint32_t *width, uint32_t *height);
double mi_ios_surface_scale(void *native);
int32_t mi_ios_surface_present(void *native);
int32_t mi_ios_surface_set_vsync(void *native, bool enabled);
void mi_ios_surface_resize(void *native, uint32_t width, uint32_t height);
uint32_t mi_ios_surface_framebuffer(void *native);
void mi_ios_surface_set_cursor(void *native, uint32_t cursor);
void mi_ios_surface_set_ime_allowed(void *native, bool allowed);
void *mi_ios_gl_get_proc_address(const char *name);
void mi_ios_surface_request_redraw(void *native);

/* Implemented by the Rust launcher. All calls are synchronous. A failed create
 * returns NULL; last_error(NULL) describes that failure. No Rust unwinding may
 * cross this ABI. Status callbacks return 0 on success and -1 on failure. Frame returns
 * 1 for a canonical client exit request. Rust panics abort rather than unwind. */
void *mindustry_ios_create(void *native);
int32_t mindustry_ios_did_finish_launching(void *owner);
int32_t mindustry_ios_pause(void *owner);
int32_t mindustry_ios_resume(void *owner);
int32_t mindustry_ios_resize(void *owner, int32_t width, int32_t height);
int32_t mindustry_ios_frame(void *owner, float delta_seconds);
void mindustry_ios_destroy(void *owner);
int32_t mindustry_ios_open_url(void *owner, const char *url,
                              const char *path, const char *last_component);
uint32_t mindustry_ios_orientation_mask(void *owner);
const char *mindustry_ios_last_error(void *owner);
/* Input callbacks copy their arguments into the Rust input queue. UIKit may
 * invoke these while a surface operation is still on the stack. Positions are
 * physical pixels, top-left origin; touch phases are began/moved/ended/cancelled
 * = 0/1/2/3. Preedit selection uses UTF-16 offsets (-1 means unavailable). */
int32_t mindustry_ios_touch(void *owner, uint64_t identity, float x, float y, uint32_t phase);
int32_t mindustry_ios_text(void *owner, const char *text);
int32_t mindustry_ios_preedit(void *owner, const char *text, int32_t start_utf16, int32_t end_utf16);
int32_t mindustry_ios_delete_backward(void *owner);

#ifdef __cplusplus
}
#endif

#ifdef __OBJC__
#import <UIKit/UIKit.h>

/* Native touch and UITextInput events are forwarded to the shared Rust client
 * input queue; CAEAGLLayer and drawable ownership stay with the AppDelegate. */
@interface MIEAGLView : UIView
@end

@interface MIAppDelegate : UIResponder <UIApplicationDelegate>
@property(nonatomic, strong) UIWindow *window;
@end
#endif

#endif
