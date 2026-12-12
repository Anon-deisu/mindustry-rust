#ifndef MI_PLATFORM_DOCUMENTS_H
#define MI_PLATFORM_DOCUMENTS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* All calls and callbacks execute on the UIKit main thread. Callback strings
 * are borrowed for that callback only. Copy them when queuing Rust events.
 * Picked NSURL objects remain retained until end_scope or service destruction. */
typedef struct MIDocumentUrl {
    const char *url;
    const char *path;
    const char *last_path_component;
} MIDocumentUrl;

typedef struct MIDocumentCallbacks {
    void (*documents_picked)(void *context, const MIDocumentUrl *urls, size_t count);
    void (*chooser_cancelled)(void *context);
    void (*export_name)(void *context, const char *name);
    void (*service_error)(void *context, const char *message);
} MIDocumentCallbacks;

typedef struct MIRect {
    double x, y, width, height;
} MIRect;

/* root_controller is a borrowed UIViewController; its owner outlives this
 * service. The service retains presented controllers and native document URLs. */
void *mi_ios_documents_create(void *root_controller, void *context, MIDocumentCallbacks callbacks);
void mi_ios_documents_destroy(void *service);
const char *mi_ios_documents_last_error(void *service);
void mi_ios_documents_free_string(char *value);

/* Zero reports that the operation was accepted; -1 exposes last_error.
 * Presentation and open-URL completion failures call service_error. */
int32_t mi_ios_documents_present_browser(void *service, bool allows_creation,
                                        bool allow_multiple, const char *cancel_title);
int32_t mi_ios_documents_dismiss_browser(void *service);
int32_t mi_ios_documents_ask_export(void *service, const char *title,
                                   const char *cancel_title, const char *accept_title);
int32_t mi_ios_documents_begin_scope(void *service, const char *url);
/* Copy takes place INSIDE NSFileCoordinator's ForUploading accessor. The
 * returned owned path identifies a persistent copy, never its temporary URL. */
int32_t mi_ios_documents_coordinate_copy(void *service, const char *url, char **copied_path);
int32_t mi_ios_documents_end_scope(void *service, const char *url);
int32_t mi_ios_documents_share(void *service, const char *path, bool has_anchor,
                              MIRect anchor, bool arrows);

/* Owned UTF-8 output is released with mi_ios_documents_free_string. */
int32_t mi_ios_documents_directory(void *service, char **path);
int32_t mi_ios_documents_temporary_directory(void *service, char **path);
int32_t mi_ios_documents_device_idiom(void *service); /* 0 phone, 1 pad */
MIRect mi_ios_documents_root_bounds(void *service);
/* UIKit UIInterfaceOrientation values: 0 unknown, 1 portrait, 2 upside down,
 * 3 landscape left, 4 landscape right. */
int32_t mi_ios_documents_orientation(void *service);
int32_t mi_ios_documents_attempt_rotation(void *service);
int32_t mi_ios_documents_landscape_overlay(void *service, bool visible, const char *message);
/* Foundation current process account name, not device/Apple-ID/player name.
 * Native backend contract; no assertion of RoboVM user.name implementation identity. */
int32_t mi_ios_documents_username(void *service, char **text);
int32_t mi_ios_documents_clipboard_get(void *service, char **text); /* NULL: no text */
int32_t mi_ios_documents_clipboard_set(void *service, const char *text);
int32_t mi_ios_documents_open_url(void *service, const char *url);

#ifdef __cplusplus
}
#endif
#endif
