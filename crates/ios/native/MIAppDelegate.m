// Source: ios/src/mindustry/ios/IOSLauncher.java
// UIKit/EAGL ownership only; game state and launcher policy remain in Rust.
#import "MIAppDelegate.h"
#import <QuartzCore/QuartzCore.h>
#import <OpenGLES/EAGL.h>
#import <OpenGLES/ES3/gl.h>
#include <dlfcn.h>
#include <math.h>

@class MINativeRuntime;
@class MITextInputView;

@interface MIRootViewController : UIViewController
@property(nonatomic, weak) MINativeRuntime *runtime;
@end

@interface MINativeRuntime : NSObject
@property(nonatomic, strong) MIRootViewController *controller;
@property(nonatomic, strong) EAGLContext *context;
@property(nonatomic, strong) CADisplayLink *displayLink;
@property(nonatomic, copy) NSString *lastError;
@property(nonatomic, copy) NSString *assetsDirectory;
@property(nonatomic, assign) void *rustOwner;
@property(nonatomic, assign) GLuint framebuffer;
@property(nonatomic, assign) GLuint colorBuffer;
@property(nonatomic, assign) GLuint depthStencilBuffer;
@property(nonatomic, assign) GLint width;
@property(nonatomic, assign) GLint height;
@property(nonatomic, assign) BOOL drawableSizeChanged;
@property(nonatomic, assign) BOOL backgrounded;
@property(nonatomic, assign) BOOL failed;
@property(nonatomic, assign) CFTimeInterval previousFrameTimestamp;
- (BOOL)resizeDrawable;
- (void)displayFrame:(CADisplayLink *)sender;
- (void)failWithMessage:(NSString *)message;
- (void)checkInputStatus:(int32_t)status;
- (void)destroy;
@end

@interface MIAppDelegate ()
@property(nonatomic, strong) MINativeRuntime *runtime;
@end

@interface MIEAGLView () <UIPointerInteractionDelegate>
@property(nonatomic, strong) UIPointerInteraction *pointerInteraction;
@property(nonatomic, assign) uint32_t pointerCursor;
@property(nonatomic, weak) MINativeRuntime *runtime;
@property(nonatomic, strong) NSMapTable<UITouch *, NSNumber *> *touchIdentities;
@property(nonatomic, assign) uint64_t nextTouchIdentity;
@property(nonatomic, strong) MITextInputView *textInputView;
- (void)cancelActiveTouches;
- (void)setIMEAllowed:(BOOL)allowed;
@end

@interface MITextInputView : UITextView <UITextViewDelegate>
@property(nonatomic, weak) MINativeRuntime *runtime;
@property(nonatomic, assign) BOOL hadMarkedText;
- (void)cancelPreedit;
@end

@implementation MIEAGLView
+ (Class)layerClass { return CAEAGLLayer.class; }
- (instancetype)initWithFrame:(CGRect)frame {
    self = [super initWithFrame:frame];
    if (self) {
        self.opaque = YES;
        self.contentScaleFactor = UIScreen.mainScreen.scale;
        self.multipleTouchEnabled = YES;
        self.touchIdentities = [NSMapTable strongToStrongObjectsMapTable];
        CAEAGLLayer *layer = (CAEAGLLayer *)self.layer;
        layer.opaque = YES;
        layer.drawableProperties = @{
            kEAGLDrawablePropertyRetainedBacking: @NO,
            kEAGLDrawablePropertyColorFormat: kEAGLColorFormatRGBA8
        };
        self.pointerInteraction = [[UIPointerInteraction alloc] initWithDelegate:self];
        [self addInteraction:self.pointerInteraction];
    }
    return self;
}
- (void)sendTouches:(NSSet<UITouch *> *)touches phase:(uint32_t)phase {
    for (UITouch *touch in touches) {
        NSNumber *identity;
        if (phase == 0) {
            identity = @(++self.nextTouchIdentity);
            [self.touchIdentities setObject:identity forKey:touch];
        } else {
            identity = [self.touchIdentities objectForKey:touch];
        }
        CGPoint position = [touch locationInView:self];
        [self.runtime checkInputStatus:mindustry_ios_touch(self.runtime.rustOwner,
            identity.unsignedLongLongValue, position.x * self.contentScaleFactor,
            position.y * self.contentScaleFactor, phase)];
        if (phase >= 2) [self.touchIdentities removeObjectForKey:touch];
    }
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:0];
}
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:1];
}
- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:2];
}
- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:3];
}
- (void)cancelActiveTouches {
    [self sendTouches:[NSSet setWithArray:self.touchIdentities.keyEnumerator.allObjects] phase:3];
}
- (void)setIMEAllowed:(BOOL)allowed {
    if (allowed) {
        if (!self.textInputView) {
            MITextInputView *input = [[MITextInputView alloc] initWithFrame:CGRectMake(0, 0, 1, 1)];
            input.runtime = self.runtime;
            input.delegate = input;
            input.backgroundColor = UIColor.clearColor;
            input.textColor = UIColor.clearColor;
            input.tintColor = UIColor.clearColor;
            input.accessibilityElementsHidden = YES;
            input.autocorrectionType = UITextAutocorrectionTypeNo;
            input.spellCheckingType = UITextSpellCheckingTypeNo;
            input.autocapitalizationType = UITextAutocapitalizationTypeNone;
            input.smartQuotesType = UITextSmartQuotesTypeNo;
            input.smartDashesType = UITextSmartDashesTypeNo;
            input.smartInsertDeleteType = UITextSmartInsertDeleteTypeNo;
            input.inputAssistantItem.leadingBarButtonGroups = @[];
            input.inputAssistantItem.trailingBarButtonGroups = @[];
            self.textInputView = input;
            [self addSubview:input];
        }
        if (![self.textInputView becomeFirstResponder]) {
            [self.runtime failWithMessage:@"UIKit could not activate the text input responder."];
        }
    } else {
        [self.textInputView cancelPreedit];
        [self.textInputView resignFirstResponder];
        self.textInputView.text = @"";
    }
}
- (UIPointerRegion *)pointerInteraction:(UIPointerInteraction *)interaction
    regionForRequest:(UIPointerRegionRequest *)request defaultRegion:(UIPointerRegion *)defaultRegion {
    return self.pointerCursor == 1 ? defaultRegion : nil;
}
- (UIPointerStyle *)pointerInteraction:(UIPointerInteraction *)interaction
    styleForRegion:(UIPointerRegion *)region {
    // UIKit uses a touch-point pointer rather than the desktop hand cursor.
    return [UIPointerStyle styleWithShape:[UIPointerShape shapeWithRoundedRect:CGRectMake(0, 0, 24, 24)
        cornerRadius:12] constrainedAxes:UIPointerAxisNone];
}
@end

@implementation MITextInputView
- (void)deleteBackward {
    if (self.text.length == 0 && !self.markedTextRange) {
        [self.runtime checkInputStatus:mindustry_ios_delete_backward(self.runtime.rustOwner)];
    } else {
        [super deleteBackward];
    }
}
- (void)cancelPreedit {
    if (self.hadMarkedText) {
        self.hadMarkedText = NO;
        [self.runtime checkInputStatus:mindustry_ios_preedit(self.runtime.rustOwner, "", -1, -1)];
    }
}
- (void)textViewDidChange:(UITextView *)textView {
    UITextRange *marked = self.markedTextRange;
    if (marked) {
        self.hadMarkedText = YES;
        NSString *preedit = [self textInRange:marked];
        UITextRange *selection = self.selectedTextRange;
        int32_t start = selection ? (int32_t)[self offsetFromPosition:marked.start toPosition:selection.start] : -1;
        int32_t end = selection ? (int32_t)[self offsetFromPosition:marked.start toPosition:selection.end] : -1;
        [self.runtime checkInputStatus:mindustry_ios_preedit(self.runtime.rustOwner,
            preedit.UTF8String, start, end)];
    } else {
        [self cancelPreedit];
        NSString *committed = self.text;
        if (committed.length != 0) {
            [self.runtime checkInputStatus:mindustry_ios_text(self.runtime.rustOwner, committed.UTF8String)];
            self.text = @"";
        }
    }
}
@end

@implementation MIRootViewController
- (void)loadView {
    MIEAGLView *view = [[MIEAGLView alloc] initWithFrame:UIScreen.mainScreen.bounds];
    view.runtime = self.runtime;
    self.view = view;
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    if (![self.runtime resizeDrawable]) {
        [self.runtime failWithMessage:self.runtime.lastError];
    }
}
- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)shouldAutorotate { return YES; }
- (UIInterfaceOrientationMask)supportedInterfaceOrientations {
    if (self.runtime.rustOwner && mindustry_ios_orientation_mask(self.runtime.rustOwner) == 1) {
        return UIInterfaceOrientationMaskLandscape;
    }
    return UIInterfaceOrientationMaskAll;
}
@end

@implementation MINativeRuntime
- (void)deleteDrawable {
    glDeleteFramebuffers(1, &_framebuffer);
    glDeleteRenderbuffers(1, &_colorBuffer);
    glDeleteRenderbuffers(1, &_depthStencilBuffer);
    _framebuffer = 0;
    _colorBuffer = 0;
    _depthStencilBuffer = 0;
}
- (BOOL)resizeDrawable {
    UIView *view = self.controller.view;
    CGSize pixels = CGSizeMake(view.bounds.size.width * view.contentScaleFactor,
                               view.bounds.size.height * view.contentScaleFactor);
    if (self.width == (GLint)llround(pixels.width) &&
        self.height == (GLint)llround(pixels.height) && self.framebuffer) {
        return YES;
    }
    if (![EAGLContext setCurrentContext:self.context]) {
        self.lastError = @"Could not make the iOS OpenGL ES 3 context current.";
        return NO;
    }
    [self deleteDrawable];
    glGenFramebuffers(1, &_framebuffer);
    glBindFramebuffer(GL_FRAMEBUFFER, self.framebuffer);
    glGenRenderbuffers(1, &_colorBuffer);
    glBindRenderbuffer(GL_RENDERBUFFER, self.colorBuffer);
    if (![self.context renderbufferStorage:GL_RENDERBUFFER fromDrawable:(CAEAGLLayer *)view.layer]) {
        self.lastError = @"Could not allocate the iOS EAGL drawable.";
        return NO;
    }
    glGetRenderbufferParameteriv(GL_RENDERBUFFER, GL_RENDERBUFFER_WIDTH, &_width);
    glGetRenderbufferParameteriv(GL_RENDERBUFFER, GL_RENDERBUFFER_HEIGHT, &_height);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, self.colorBuffer);
    glGenRenderbuffers(1, &_depthStencilBuffer);
    glBindRenderbuffer(GL_RENDERBUFFER, self.depthStencilBuffer);
    glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH24_STENCIL8, self.width, self.height);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, self.depthStencilBuffer);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, self.depthStencilBuffer);
    GLenum status = glCheckFramebufferStatus(GL_FRAMEBUFFER);
    if (status != GL_FRAMEBUFFER_COMPLETE) {
        self.lastError = [NSString stringWithFormat:@"The iOS drawable framebuffer is incomplete (0x%x).", status];
        return NO;
    }
    glBindRenderbuffer(GL_RENDERBUFFER, self.colorBuffer);
    self.drawableSizeChanged = YES;
    return YES;
}
- (void)displayFrame:(CADisplayLink *)sender {
    if (self.backgrounded || self.failed) return;
    if (![EAGLContext setCurrentContext:self.context]) {
        [self failWithMessage:@"Could not make the iOS OpenGL ES 3 context current before rendering."];
        return;
    }
    if (self.drawableSizeChanged) {
        self.drawableSizeChanged = NO;
        if (mindustry_ios_resize(self.rustOwner, self.width, self.height) != 0) {
            [self failWithMessage:@(mindustry_ios_last_error(self.rustOwner))];
            return;
        }
    }
    CFTimeInterval delta = self.previousFrameTimestamp == 0
        ? sender.targetTimestamp - sender.timestamp
        : sender.timestamp - self.previousFrameTimestamp;
    self.previousFrameTimestamp = sender.timestamp;
    glBindFramebuffer(GL_FRAMEBUFFER, self.framebuffer);
    int32_t result = mindustry_ios_frame(self.rustOwner, (float)delta);
    if (result < 0) {
        [self failWithMessage:@(mindustry_ios_last_error(self.rustOwner))];
    } else if (result > 0) {
        // Client requested exit; UIKit owns process lifetime.
        self.displayLink.paused = YES;
    }
}
- (void)failWithMessage:(NSString *)message {
    self.lastError = message;
    self.failed = YES;
    self.displayLink.paused = YES;
    NSLog(@"Mindustry iOS error: %@", message);
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:@"Mindustry"
        message:message preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    UIViewController *presenter = self.controller;
    while (presenter.presentedViewController) presenter = presenter.presentedViewController;
    [presenter presentViewController:alert animated:YES completion:nil];
}
- (void)checkInputStatus:(int32_t)status {
    if (status != 0) [self failWithMessage:@(mindustry_ios_last_error(self.rustOwner))];
}
- (void)destroy {
    [self.displayLink invalidate];
    self.displayLink = nil;
    // The Rust owner drops the renderer while its context and drawable still exist.
    [EAGLContext setCurrentContext:self.context];
    if (self.rustOwner) {
        MIEAGLView *view = (MIEAGLView *)self.controller.view;
        [view cancelActiveTouches];
        [view setIMEAllowed:NO];
        view.textInputView.delegate = nil;
        mindustry_ios_destroy(self.rustOwner);
        self.rustOwner = NULL;
    }
    [self deleteDrawable];
    [EAGLContext setCurrentContext:nil];
    self.context = nil;
}
@end

@implementation MIAppDelegate
- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
    MINativeRuntime *runtime = [MINativeRuntime new];
    self.runtime = runtime;
    runtime.context = [[EAGLContext alloc] initWithAPI:kEAGLRenderingAPIOpenGLES3];
    if (!runtime.context) {
        NSLog(@"Mindustry requires an OpenGL ES 3 context.");
        return NO;
    }
    runtime.controller = [MIRootViewController new];
    runtime.controller.runtime = runtime;
    self.window = [[UIWindow alloc] initWithFrame:UIScreen.mainScreen.bounds];
    self.window.rootViewController = runtime.controller;
    [self.window makeKeyAndVisible];
    [runtime.controller.view layoutIfNeeded];
    if (runtime.failed || ![runtime resizeDrawable]) {
        NSLog(@"Mindustry iOS drawable creation failed: %@", runtime.lastError);
        [runtime destroy];
        return NO;
    }
    runtime.displayLink = [CADisplayLink displayLinkWithTarget:runtime selector:@selector(displayFrame:)];
    runtime.displayLink.preferredFramesPerSecond = UIScreen.mainScreen.maximumFramesPerSecond;
    runtime.rustOwner = mindustry_ios_create((__bridge void *)runtime);
    if (!runtime.rustOwner) {
        NSLog(@"Mindustry iOS initialization failed: %s", mindustry_ios_last_error(NULL));
        [runtime destroy];
        return NO;
    }
    if (mindustry_ios_did_finish_launching(runtime.rustOwner) != 0) {
        [runtime failWithMessage:@(mindustry_ios_last_error(runtime.rustOwner))];
        [runtime destroy];
        return NO;
    }
    [runtime.displayLink addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    return YES;
}
- (void)applicationDidEnterBackground:(UIApplication *)application {
    MINativeRuntime *runtime = self.runtime;
    runtime.backgrounded = YES;
    runtime.displayLink.paused = YES;
    runtime.previousFrameTimestamp = 0;
    if (runtime.rustOwner) [(MIEAGLView *)runtime.controller.view cancelActiveTouches];
    if (runtime.rustOwner && mindustry_ios_pause(runtime.rustOwner) != 0) {
        [runtime failWithMessage:@(mindustry_ios_last_error(runtime.rustOwner))];
    }
    // Complete outstanding GL work before UIKit suspends the process.
    [EAGLContext setCurrentContext:runtime.context];
    glFinish();
}
- (void)applicationWillEnterForeground:(UIApplication *)application {
    MINativeRuntime *runtime = self.runtime;
    if (!runtime.rustOwner || runtime.failed) return;
    [EAGLContext setCurrentContext:runtime.context];
    if (mindustry_ios_resume(runtime.rustOwner) != 0) {
        [runtime failWithMessage:@(mindustry_ios_last_error(runtime.rustOwner))];
        return;
    }
    [runtime.controller.view setNeedsLayout];
    [runtime.controller.view layoutIfNeeded];
    runtime.backgrounded = NO;
    runtime.displayLink.paused = NO;
}
- (void)applicationWillTerminate:(UIApplication *)application {
    [self.runtime destroy];
}
- (UIInterfaceOrientationMask)application:(UIApplication *)application
    supportedInterfaceOrientationsForWindow:(UIWindow *)window {
    return self.runtime.controller.supportedInterfaceOrientations;
}
- (BOOL)application:(UIApplication *)application openURL:(NSURL *)url
    options:(NSDictionary<UIApplicationOpenURLOptionsKey,id> *)options {
    // Copy while UIKit's original NSURL/security scope is still available.
    // Rust receives a persistent sandbox path and only queues its canonical import.
    BOOL scoped = [url startAccessingSecurityScopedResource];
    NSFileManager *files = NSFileManager.defaultManager;
    NSURL *documents = [files URLsForDirectory:NSDocumentDirectory inDomains:NSUserDomainMask].firstObject;
    NSURL *target = [documents URLByAppendingPathComponent:url.lastPathComponent];
    NSError *error = nil;
    if (![url.URLByStandardizingPath isEqual:target.URLByStandardizingPath]) {
        NSURL *staging = [documents URLByAppendingPathComponent:
            [NSString stringWithFormat:@".mindustry-open-%@", NSUUID.UUID.UUIDString]];
        if ([files copyItemAtURL:url toURL:staging error:&error]) {
            if ([files fileExistsAtPath:target.path]) {
                [files replaceItemAtURL:target withItemAtURL:staging backupItemName:nil
                    options:0 resultingItemURL:nil error:&error];
            } else {
                [files moveItemAtURL:staging toURL:target error:&error];
            }
        }
    }
    if (scoped) [url stopAccessingSecurityScopedResource];
    if (error) {
        NSLog(@"Mindustry iOS import failed: %@", error);
        return NO;
    }
    int32_t result = mindustry_ios_open_url(self.runtime.rustOwner,
        target.absoluteString.UTF8String, target.path.UTF8String, target.lastPathComponent.UTF8String);
    if (result < 0) [self.runtime failWithMessage:@(mindustry_ios_last_error(self.runtime.rustOwner))];
    return result > 0;
}
@end

static NSString *MICrashDirectory;
static NSUncaughtExceptionHandler *MIPreviousExceptionHandler;

static void MIWriteException(NSException *exception) {
    NSString *report = [NSString stringWithFormat:@"%@\n%@\n%@\n", exception.name,
        exception.reason, [exception.callStackSymbols componentsJoinedByString:@"\n"]];
    NSLog(@"%@", report);
    NSString *name = [NSString stringWithFormat:@"native-%.0f.log", NSDate.date.timeIntervalSince1970 * 1000];
    NSError *error;
    if (![report writeToFile:[MICrashDirectory stringByAppendingPathComponent:name]
        atomically:YES encoding:NSUTF8StringEncoding error:&error]) {
        NSLog(@"Could not write the native crash report: %@", error);
    }
}

static void MIUncaughtException(NSException *exception) {
    MIWriteException(exception);
    if (MIPreviousExceptionHandler) MIPreviousExceptionHandler(exception);
}

int32_t mi_ios_install_crash_logging(void *native) {
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    NSURL *documents = [NSFileManager.defaultManager URLsForDirectory:NSDocumentDirectory
        inDomains:NSUserDomainMask].firstObject;
    NSString *directory = [documents.path stringByAppendingPathComponent:@"crashes"];
    NSError *error;
    if (![NSFileManager.defaultManager createDirectoryAtPath:directory
        withIntermediateDirectories:YES attributes:nil error:&error]) {
        runtime.lastError = error.localizedDescription;
        return -1;
    }
    MICrashDirectory = directory;
    if (NSGetUncaughtExceptionHandler() != MIUncaughtException) {
        MIPreviousExceptionHandler = NSGetUncaughtExceptionHandler();
        NSSetUncaughtExceptionHandler(MIUncaughtException);
    }
    return 0;
}

int32_t mi_ios_run_application(int argc, char *const argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, (char **)argv, nil, NSStringFromClass(MIAppDelegate.class));
    }
}

void *mi_ios_root_controller(void *native) {
    return (__bridge void *)((__bridge MINativeRuntime *)native).controller;
}
const char *mi_ios_bundle_assets_directory(void *native) {
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    NSString *directory = [NSBundle.mainBundle.resourcePath stringByAppendingPathComponent:@"assets"];
    BOOL isDirectory;
    if (![NSFileManager.defaultManager fileExistsAtPath:directory isDirectory:&isDirectory] || !isDirectory) {
        runtime.lastError = [NSString stringWithFormat:@"The application bundle has no assets directory: %@", directory];
        return NULL;
    }
    runtime.assetsDirectory = directory;
    return runtime.assetsDirectory.UTF8String;
}
const char *mi_ios_native_last_error(void *native) {
    return ((__bridge MINativeRuntime *)native).lastError.UTF8String;
}
void mi_ios_surface_size(void *native, uint32_t *width, uint32_t *height) {
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    *width = (uint32_t)runtime.width;
    *height = (uint32_t)runtime.height;
}
double mi_ios_surface_scale(void *native) {
    return ((__bridge MINativeRuntime *)native).controller.view.contentScaleFactor;
}
int32_t mi_ios_surface_present(void *native) {
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    glBindRenderbuffer(GL_RENDERBUFFER, runtime.colorBuffer);
    if (![runtime.context presentRenderbuffer:GL_RENDERBUFFER]) {
        runtime.lastError = @"Could not present the iOS EAGL color renderbuffer.";
        return -1;
    }
    return 0;
}
int32_t mi_ios_surface_set_vsync(void *native, bool enabled) {
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    if (!enabled) {
        runtime.lastError = @"UIKit CADisplayLink does not support disabling display synchronization.";
        return -1;
    }
    runtime.displayLink.preferredFramesPerSecond = UIScreen.mainScreen.maximumFramesPerSecond;
    return 0;
}
void mi_ios_surface_resize(void *native, uint32_t width, uint32_t height) {
    // The view's physical dimensions come from UIKit, not from the renderer.
    // Layout has already allocated the FBO before forwarding the size to Rust.
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    [runtime.controller.view setNeedsLayout];
}
uint32_t mi_ios_surface_framebuffer(void *native) {
    return ((__bridge MINativeRuntime *)native).framebuffer;
}
void mi_ios_surface_set_cursor(void *native, uint32_t cursor) {
    MIEAGLView *view = (MIEAGLView *)((__bridge MINativeRuntime *)native).controller.view;
    view.pointerCursor = cursor;
    [view.pointerInteraction invalidate];
}
void mi_ios_surface_set_ime_allowed(void *native, bool allowed) {
    [(MIEAGLView *)((__bridge MINativeRuntime *)native).controller.view setIMEAllowed:allowed];
}
void *mi_ios_gl_get_proc_address(const char *name) {
    return dlsym(RTLD_DEFAULT, name);
}
void mi_ios_surface_request_redraw(void *native) {
    MINativeRuntime *runtime = (__bridge MINativeRuntime *)native;
    if (!runtime.backgrounded && !runtime.failed) runtime.displayLink.paused = NO;
}
