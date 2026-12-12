// UIKit glue for ios/src/mindustry/ios/IOSLauncher.java.
// Compile with ARC. Rust owns the opaque service and all application policy.
#import "MIPlatformDocuments.h"
#import <UIKit/UIKit.h>
#include <stdlib.h>
#include <string.h>

@interface MIScopedDocument : NSObject
@property(nonatomic, strong) NSURL *url;
@property(nonatomic) BOOL active;
@property(nonatomic) BOOL started;
@end
@implementation MIScopedDocument
@end

@interface MIDocumentService : NSObject <UIDocumentBrowserViewControllerDelegate>
@property(nonatomic, weak) UIViewController *root;
@property(nonatomic) void *context;
@property(nonatomic) MIDocumentCallbacks callbacks;
@property(nonatomic, copy) NSString *lastError;
@property(nonatomic, strong) NSMutableDictionary<NSString *, MIScopedDocument *> *documents;
@property(nonatomic, strong) UIDocumentBrowserViewController *browser;
@property(nonatomic, strong) UIAlertController *exportAlert;
@property(nonatomic, strong) UIActivityViewController *activity;
@property(nonatomic, strong) UIView *landscapeOverlay;
@property(nonatomic, strong) UILabel *landscapeLabel;
@property(nonatomic) BOOL valid;
- (void)reportError:(NSString *)message;
- (void)cancelBrowser:(id)sender;
- (void)invalidate;
@end

static MIDocumentService *Service(void *opaque) {
    NSCAssert([NSThread isMainThread], @"UIKit services require the main thread");
    return (__bridge MIDocumentService *)opaque;
}

static int32_t Fail(MIDocumentService *service, NSString *message) {
    service.lastError = message;
    return -1;
}

static BOOL CanPresent(MIDocumentService *service) {
    if (service.root.presentedViewController != nil) {
        Fail(service, @"The root view controller already presents a modal controller");
        return NO;
    }
    if (service.root.view.window == nil) {
        Fail(service, @"The root view controller is not attached to a window");
        return NO;
    }
    return YES;
}

static NSURL *DocumentsDirectory(NSError **error) {
    return [NSFileManager.defaultManager URLForDirectory:NSDocumentDirectory
                                               inDomain:NSUserDomainMask
                                      appropriateForURL:nil
                                                 create:YES
                                                  error:error];
}

@implementation MIDocumentService
- (void)reportError:(NSString *)message {
    self.lastError = message;
    self.callbacks.service_error(self.context, message.UTF8String);
}

- (void)cancelBrowser:(id)sender {
    self.callbacks.chooser_cancelled(self.context);
}

- (void)documentBrowser:(UIDocumentBrowserViewController *)controller
 didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    // Retain the original NSURLs, including the provider's security scope,
    // until Rust consumes its queued selection and calls end_scope.
    if (urls.count == 0) return;
    NSMutableArray<NSArray<NSString *> *> *strings = [NSMutableArray arrayWithCapacity:urls.count];
    for (NSURL *url in urls) {
        MIScopedDocument *document = [MIScopedDocument new];
        document.url = url;
        self.documents[url.absoluteString] = document;
        [strings addObject:@[url.absoluteString, url.path, url.lastPathComponent]];
    }
    MIDocumentUrl *values = calloc(urls.count, sizeof(MIDocumentUrl));
    for (NSUInteger i = 0; i < urls.count; ++i) {
        values[i].url = strings[i][0].UTF8String;
        values[i].path = strings[i][1].UTF8String;
        values[i].last_path_component = strings[i][2].UTF8String;
    }
    self.callbacks.documents_picked(self.context, values, urls.count);
    free(values);
}

- (void)documentBrowser:(UIDocumentBrowserViewController *)controller
failedToImportDocumentAtURL:(NSURL *)documentURL error:(NSError *)error {
    [self reportError:error.localizedDescription];
}

- (void)invalidate {
    self.valid = NO;
    self.browser.delegate = nil;
    [self.browser dismissViewControllerAnimated:NO completion:nil];
    [self.exportAlert dismissViewControllerAnimated:NO completion:nil];
    [self.activity dismissViewControllerAnimated:NO completion:nil];
    [self.landscapeOverlay removeFromSuperview];
    for (MIScopedDocument *document in self.documents.allValues) {
        if (document.started) [document.url stopAccessingSecurityScopedResource];
    }
    [self.documents removeAllObjects];
}
@end

void *mi_ios_documents_create(void *root_controller, void *context, MIDocumentCallbacks callbacks) {
    NSCAssert([NSThread isMainThread], @"UIKit services require the main thread");
    MIDocumentService *service = [MIDocumentService new];
    service.root = (__bridge UIViewController *)root_controller;
    service.context = context;
    service.callbacks = callbacks;
    service.documents = [NSMutableDictionary new];
    service.lastError = @"";
    service.valid = YES;
    return (__bridge_retained void *)service;
}

void mi_ios_documents_destroy(void *opaque) {
    NSCAssert([NSThread isMainThread], @"UIKit services require the main thread");
    MIDocumentService *service = (__bridge_transfer MIDocumentService *)opaque;
    [service invalidate];
}

const char *mi_ios_documents_last_error(void *opaque) {
    return Service(opaque).lastError.UTF8String;
}

void mi_ios_documents_free_string(char *value) {
    free(value);
}

int32_t mi_ios_documents_present_browser(void *opaque, bool allows_creation,
                                        bool allow_multiple, const char *cancel_title) {
    MIDocumentService *service = Service(opaque);
    if (allows_creation) return Fail(service, @"This chooser imports existing documents; creation is handled by the export-name dialog");
    if (!CanPresent(service)) return -1;
    UIDocumentBrowserViewController *browser = [[UIDocumentBrowserViewController alloc]
                                               initForOpeningContentTypes:nil];
    browser.allowsDocumentCreation = NO;
    browser.allowsPickingMultipleItems = allow_multiple;
    browser.delegate = service;
    browser.modalPresentationStyle = UIModalPresentationFullScreen;
    UIBarButtonItem *cancel = [[UIBarButtonItem alloc] initWithTitle:@(cancel_title)
                                                             style:UIBarButtonItemStylePlain
                                                            target:service
                                                            action:@selector(cancelBrowser:)];
    browser.additionalLeadingNavigationBarButtonItems = @[cancel];
    service.browser = browser;
    [service.root presentViewController:browser animated:YES completion:nil];
    return 0;
}

int32_t mi_ios_documents_dismiss_browser(void *opaque) {
    MIDocumentService *service = Service(opaque);
    if (service.browser == nil) return Fail(service, @"There is no active document browser");
    service.browser.delegate = nil;
    [service.browser dismissViewControllerAnimated:YES completion:nil];
    service.browser = nil;
    for (NSString *key in service.documents.allKeys) {
        if (!service.documents[key].active) [service.documents removeObjectForKey:key];
    }
    return 0;
}

int32_t mi_ios_documents_ask_export(void *opaque, const char *title,
                                   const char *cancel_title, const char *accept_title) {
    MIDocumentService *service = Service(opaque);
    if (!CanPresent(service)) return -1;
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:@(title)
                                                                 message:nil
                                                          preferredStyle:UIAlertControllerStyleAlert];
    [alert addTextFieldWithConfigurationHandler:^(UITextField *field) {
        field.autocapitalizationType = UITextAutocapitalizationTypeNone;
        field.autocorrectionType = UITextAutocorrectionTypeNo;
    }];
    __weak MIDocumentService *weakService = service;
    [alert addAction:[UIAlertAction actionWithTitle:@(cancel_title) style:UIAlertActionStyleCancel
                                            handler:^(UIAlertAction *action) {
        MIDocumentService *owner = weakService;
        if (owner.valid) {
            UIAlertController *dialog = owner.exportAlert;
            owner.exportAlert = nil;
            [dialog dismissViewControllerAnimated:YES completion:^{
                MIDocumentService *current = weakService;
                if (current.valid) current.callbacks.chooser_cancelled(current.context);
            }];
        }
    }]];
    [alert addAction:[UIAlertAction actionWithTitle:@(accept_title) style:UIAlertActionStyleDefault
                                            handler:^(UIAlertAction *action) {
        MIDocumentService *owner = weakService;
        if (owner.valid) {
            UIAlertController *dialog = owner.exportAlert;
            NSString *name = dialog.textFields.firstObject.text;
            owner.exportAlert = nil;
            // The Rust consumer immediately presents the share sheet. Deliver
            // only after UIKit has removed this modal presentation.
            [dialog dismissViewControllerAnimated:YES completion:^{
                MIDocumentService *current = weakService;
                if (current.valid) current.callbacks.export_name(current.context, name.UTF8String);
            }];
        }
    }]];
    service.exportAlert = alert;
    [service.root presentViewController:alert animated:YES completion:nil];
    return 0;
}

int32_t mi_ios_documents_begin_scope(void *opaque, const char *url_string) {
    MIDocumentService *service = Service(opaque);
    NSString *key = @(url_string);
    MIScopedDocument *document = service.documents[key];
    if (document == nil) {
        NSURL *url = [NSURL URLWithString:key];
        if (!url.isFileURL) return Fail(service, @"Document access requires a file URL");
        document = [MIScopedDocument new];
        document.url = url;
        service.documents[key] = document;
    }
    if (document.active) return Fail(service, @"Security-scoped access is already active for this document");
    document.started = [document.url startAccessingSecurityScopedResource];
    // A sandbox-owned URL needs no security scope and returns NO here. The
    // coordinator/file manager operation supplies the actual access error.
    document.active = YES;
    return 0;
}

int32_t mi_ios_documents_coordinate_copy(void *opaque, const char *url_string, char **copied_path) {
    MIDocumentService *service = Service(opaque);
    *copied_path = NULL;
    MIScopedDocument *document = service.documents[@(url_string)];
    if (!document.active) return Fail(service, @"Begin document access before coordinating its read");
    NSError *directoryError = nil;
    NSURL *directory = DocumentsDirectory(&directoryError);
    if (directory == nil) return Fail(service, directoryError.localizedDescription);
    NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
    NSError *coordinationError = nil;
    __block NSError *copyError = nil;
    __block NSURL *destination = nil;
    [coordinator coordinateReadingItemAtURL:document.url
                                   options:NSFileCoordinatorReadingForUploading
                                     error:&coordinationError
                                byAccessor:^(NSURL *uploadURL) {
        NSFileManager *files = NSFileManager.defaultManager;
        NSURL *target = [directory URLByAppendingPathComponent:uploadURL.lastPathComponent];
        // NSFileCoordinator may hand out a temporary archive. Copy it while
        // its accessor is alive, then atomically replace an existing import.
        NSURL *staging = [directory URLByAppendingPathComponent:
                         [NSString stringWithFormat:@".mindustry-import-%@", NSUUID.UUID.UUIDString]];
        if (![files copyItemAtURL:uploadURL toURL:staging error:&copyError]) return;
        BOOL installed;
        if ([files fileExistsAtPath:target.path]) {
            installed = [files replaceItemAtURL:target withItemAtURL:staging
                                 backupItemName:nil options:0 resultingItemURL:nil error:&copyError];
        } else {
            installed = [files moveItemAtURL:staging toURL:target error:&copyError];
        }
        if (installed) {
            destination = target;
        } else {
            NSError *cleanupError = nil;
            if (![files removeItemAtURL:staging error:&cleanupError]) {
                copyError = [NSError errorWithDomain:@"MindustryDocumentImport" code:1
                                           userInfo:@{NSLocalizedDescriptionKey:
                    [NSString stringWithFormat:@"%@; temporary import cleanup failed: %@",
                     copyError.localizedDescription, cleanupError.localizedDescription]}];
            }
        }
    }];
    if (coordinationError != nil) return Fail(service, coordinationError.localizedDescription);
    if (copyError != nil) return Fail(service, copyError.localizedDescription);
    if (destination == nil) return Fail(service, @"The document coordinator did not produce an imported file");
    *copied_path = strdup(destination.path.UTF8String);
    return 0;
}

int32_t mi_ios_documents_end_scope(void *opaque, const char *url_string) {
    MIDocumentService *service = Service(opaque);
    NSString *key = @(url_string);
    MIScopedDocument *document = service.documents[key];
    if (!document.active) return Fail(service, @"Security-scoped access is not active for this document");
    if (document.started) [document.url stopAccessingSecurityScopedResource];
    [service.documents removeObjectForKey:key];
    return 0;
}

int32_t mi_ios_documents_share(void *opaque, const char *path, bool has_anchor,
                              MIRect anchor, bool arrows) {
    MIDocumentService *service = Service(opaque);
    if (!CanPresent(service)) return -1;
    NSURL *url = [NSURL fileURLWithPath:@(path)];
    NSError *error = nil;
    if (![url checkResourceIsReachableAndReturnError:&error]) return Fail(service, error.localizedDescription);
    UIActivityViewController *activity = [[UIActivityViewController alloc]
                                         initWithActivityItems:@[url] applicationActivities:nil];
    if (has_anchor) {
        UIPopoverPresentationController *popover = activity.popoverPresentationController;
        popover.sourceView = service.root.view;
        popover.sourceRect = CGRectMake(anchor.x, anchor.y, anchor.width, anchor.height);
        popover.permittedArrowDirections = arrows ? UIPopoverArrowDirectionAny : 0;
    }
    __weak MIDocumentService *weakService = service;
    activity.completionWithItemsHandler = ^(UIActivityType type, BOOL completed,
                                            NSArray *returnedItems, NSError *activityError) {
        MIDocumentService *owner = weakService;
        if (owner.valid) {
            owner.activity = nil;
            if (activityError != nil) [owner reportError:activityError.localizedDescription];
        }
    };
    service.activity = activity;
    [service.root presentViewController:activity animated:YES completion:nil];
    return 0;
}

int32_t mi_ios_documents_directory(void *opaque, char **path) {
    MIDocumentService *service = Service(opaque);
    *path = NULL;
    NSError *error = nil;
    NSURL *directory = DocumentsDirectory(&error);
    if (directory == nil) return Fail(service, error.localizedDescription);
    *path = strdup(directory.path.UTF8String);
    return 0;
}

int32_t mi_ios_documents_temporary_directory(void *opaque, char **path) {
    Service(opaque);
    *path = strdup(NSTemporaryDirectory().UTF8String);
    return 0;
}

int32_t mi_ios_documents_device_idiom(void *opaque) {
    Service(opaque);
    return UIDevice.currentDevice.userInterfaceIdiom == UIUserInterfaceIdiomPad ? 1 : 0;
}

MIRect mi_ios_documents_root_bounds(void *opaque) {
    CGRect bounds = Service(opaque).root.view.bounds;
    return (MIRect){bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height};
}

int32_t mi_ios_documents_orientation(void *opaque) {
    MIDocumentService *service = Service(opaque);
    return (int32_t)service.root.view.window.windowScene.interfaceOrientation;
}

int32_t mi_ios_documents_attempt_rotation(void *opaque) {
    MIDocumentService *service = Service(opaque);
    if (@available(iOS 16.0, *)) [service.root setNeedsUpdateOfSupportedInterfaceOrientations];
    [UIViewController attemptRotationToDeviceOrientation];
    return 0;
}

int32_t mi_ios_documents_landscape_overlay(void *opaque, bool visible, const char *message) {
    MIDocumentService *service = Service(opaque);
    if (service.landscapeOverlay == nil) {
        UIView *overlay = [[UIView alloc] initWithFrame:service.root.view.bounds];
        overlay.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
        overlay.backgroundColor = [UIColor colorWithWhite:0 alpha:0.9];
        UILabel *label = [UILabel new];
        label.translatesAutoresizingMaskIntoConstraints = NO;
        label.textColor = UIColor.whiteColor;
        label.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
        label.textAlignment = NSTextAlignmentCenter;
        label.numberOfLines = 0;
        [overlay addSubview:label];
        [NSLayoutConstraint activateConstraints:@[
            [label.leadingAnchor constraintEqualToAnchor:overlay.leadingAnchor constant:24],
            [label.trailingAnchor constraintEqualToAnchor:overlay.trailingAnchor constant:-24],
            [label.centerYAnchor constraintEqualToAnchor:overlay.centerYAnchor]
        ]];
        [service.root.view addSubview:overlay];
        service.landscapeOverlay = overlay;
        service.landscapeLabel = label;
    }
    service.landscapeLabel.text = @(message);
    service.landscapeOverlay.hidden = !visible;
    if (visible) [service.root.view bringSubviewToFront:service.landscapeOverlay];
    return 0;
}

int32_t mi_ios_documents_username(void *opaque, char **text) {
    MIDocumentService *service = Service(opaque);
    NSString *name = NSUserName();
    if (name == nil) return Fail(service, @"Foundation NSUserName returned no account name");
    *text = strdup(name.UTF8String);
    return 0;
}

int32_t mi_ios_documents_clipboard_get(void *opaque, char **text) {
    Service(opaque);
    NSString *value = UIPasteboard.generalPasteboard.string;
    *text = value == nil ? NULL : strdup(value.UTF8String);
    return 0;
}

int32_t mi_ios_documents_clipboard_set(void *opaque, const char *text) {
    Service(opaque);
    UIPasteboard.generalPasteboard.string = @(text);
    return 0;
}

int32_t mi_ios_documents_open_url(void *opaque, const char *url_string) {
    MIDocumentService *service = Service(opaque);
    NSURL *url = [NSURL URLWithString:@(url_string)];
    if (url.scheme.length == 0) return Fail(service, @"Open URL requires an absolute URL with a scheme");
    __weak MIDocumentService *weakService = service;
    [UIApplication.sharedApplication openURL:url options:@{} completionHandler:^(BOOL success) {
        MIDocumentService *owner = weakService;
        if (owner.valid && !success) {
            [owner reportError:[NSString stringWithFormat:@"iOS could not open %@", url.absoluteString]];
        }
    }];
    return 0;
}
