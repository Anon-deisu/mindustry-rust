// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSApplication.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSSceneDelegate.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSInput.java
#define GLES_SILENCE_DEPRECATION
#import <UIKit/UIKit.h>
#import <QuartzCore/QuartzCore.h>
#import <OpenGLES/ES3/gl.h>
#import <GLKit/GLKit.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdbool.h>
#include <pwd.h>
#include <unistd.h>
#include <sys/utsname.h>
#include <dlfcn.h>

typedef enum : int32_t { MIConnect, MIDraw, MIResignActive, MIBecomeActive, MITerminate } MITick;
typedef enum : int32_t { MIBegan, MIMoved, MIEnded, MICancelled } MIPhase;
typedef enum : int32_t {
    MIKeyDown, MIKeyUp, MIText, MIImport, MISelected, MICancel, MITextInputResult
} MIMessage;
typedef struct {
    uintptr_t identity;
    double x, y, timestamp, pixelsPerPoint;
    int32_t drawableHeight;
    MIPhase phase;
} MITouch;
typedef struct { int32_t width, height, safeInsets[4]; uint32_t framebuffer; } MIDrawable;
typedef struct {
    const void *context;
    bool (*tick)(const void *, MITick, double, MIDrawable);
    void (*touch)(const void *, MITouch);
    void (*message)(const void *, MIMessage, int32_t, const char *);
} MIDelegate;

static MIDelegate client;
static NSArray<NSString *> *directories;
static UIInterfaceOrientationMask orientations = UIInterfaceOrientationMaskAll;

@interface MIGameView : GLKView <UIKeyInput>
@end

@interface MIController : UIViewController
@end

@interface MIScene : UIResponder <UIWindowSceneDelegate, GLKViewDelegate, UIDocumentBrowserViewControllerDelegate>
@property(nonatomic, strong) UIWindow *window;
@property(nonatomic, strong) MIGameView *game;
@property(nonatomic, strong) CADisplayLink *displayLink;
@property(nonatomic, strong) UILabel *rotationPrompt;
@property(nonatomic) BOOL initialized;
- (void)terminate;
@end

static __weak MIScene *currentScene;

// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSInput.java
@interface MIMultilineInput : UIViewController <UIAdaptivePresentationControllerDelegate>
@property(nonatomic, strong) UILabel *titleLabel;
@property(nonatomic, strong) UILabel *messageLabel;
@property(nonatomic, strong) UITextView *input;
@property(nonatomic, strong) UIButton *cancelButton;
@property(nonatomic, strong) UIButton *okButton;
@property(nonatomic) CGFloat overlap;
@end

@implementation MIMultilineInput
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = UIColor.whiteColor;
    self.titleLabel.font = [UIFont boldSystemFontOfSize:16];
    [self.view addSubview:self.titleLabel];
    if (self.messageLabel) [self.view addSubview:self.messageLabel];
    self.input.layer.borderWidth = 1;
    self.input.layer.borderColor = UIColor.lightGrayColor.CGColor;
    [self.view addSubview:self.input];
    self.cancelButton = [UIButton buttonWithType:UIButtonTypeSystem];
    self.okButton = [UIButton buttonWithType:UIButtonTypeSystem];
    [self.cancelButton setTitle:@"Cancel" forState:UIControlStateNormal];
    [self.okButton setTitle:@"Ok" forState:UIControlStateNormal];
    for (UIButton *button in @[self.cancelButton, self.okButton]) {
        [button addTarget:self action:@selector(complete:) forControlEvents:UIControlEventTouchUpInside];
        [self.view addSubview:button];
    }
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(keyboard:)
        name:UIKeyboardWillChangeFrameNotification object:nil];
}
- (void)keyboard:(NSNotification *)change {
    CGRect frame = [change.userInfo[UIKeyboardFrameEndUserInfoKey] CGRectValue];
    CGRect local = [self.view convertRect:frame fromView:nil];
    self.overlap = MAX(0, self.view.bounds.size.height - local.origin.y);
    [self.view setNeedsLayout];
    [UIView animateWithDuration:[change.userInfo[UIKeyboardAnimationDurationUserInfoKey] doubleValue]
        animations:^{ [self.view layoutIfNeeded]; }];
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    CGSize size = self.view.bounds.size;
    CGFloat pad = 16, y = pad, height = 44;
    self.titleLabel.frame = CGRectMake(pad, y, size.width - pad * 2, 22);
    y += 26;
    if (self.messageLabel) {
        self.messageLabel.frame = CGRectMake(pad, y, size.width - pad * 2, 20);
        y += 24;
    }
    CGFloat buttonY = size.height - height - pad - MAX(self.overlap, self.view.safeAreaInsets.bottom);
    self.input.frame = CGRectMake(pad, y, size.width - pad * 2, MAX(buttonY - y - pad, 60));
    CGFloat width = (size.width - pad * 3) / 2;
    self.cancelButton.frame = CGRectMake(pad, buttonY, width, height);
    self.okButton.frame = CGRectMake(pad * 2 + width, buttonY, width, height);
}
- (void)viewDidDisappear:(BOOL)animated {
    [super viewDidDisappear:animated];
    [NSNotificationCenter.defaultCenter removeObserver:self];
}
- (void)complete:(UIButton *)button {
    NSString *text = button == self.okButton ? self.input.text : nil;
    [self dismissViewControllerAnimated:YES completion:nil];
    client.message(client.context, MITextInputResult, 0, text.UTF8String);
}
- (UIModalPresentationStyle)adaptivePresentationStyleForPresentationController:(UIPresentationController *)controller
    traitCollection:(UITraitCollection *)traits {
    return UIModalPresentationNone;
}
- (void)presentationControllerDidDismiss:(UIPresentationController *)controller {
    client.message(client.context, MITextInputResult, 0, NULL);
}
@end

@implementation MIGameView
- (void)sendTouches:(NSSet<UITouch *> *)touches phase:(MIPhase)phase {
    for (UITouch *touch in touches) {
        CGPoint point = [touch locationInView:self];
        client.touch(client.context, (MITouch){
            (uintptr_t)(__bridge void *)touch,
            point.x - self.bounds.origin.x, point.y - self.bounds.origin.y,
            touch.timestamp, self.contentScaleFactor, (int32_t)self.drawableHeight, phase
        });
    }
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:MIBegan];
}
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:MIMoved];
}
- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:MIEnded];
}
- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event {
    [self sendTouches:touches phase:MICancelled];
}
- (BOOL)canBecomeFirstResponder { return YES; }
- (BOOL)hasText { return YES; }
- (void)insertText:(NSString *)text {
    if ([text isEqualToString:@"\n"]) {
        [self resignFirstResponder];
        text = @"\r";
    }
    client.message(client.context, MIText, 0, text.UTF8String);
}
- (void)deleteBackward {
    client.message(client.context, MIText, 0, "\b");
}
@end

@implementation MIController
- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)prefersHomeIndicatorAutoHidden { return YES; }
- (UIInterfaceOrientationMask)supportedInterfaceOrientations {
    return UIDevice.currentDevice.userInterfaceIdiom == UIUserInterfaceIdiomPad
        ? orientations : orientations & UIInterfaceOrientationMaskAllButUpsideDown;
}
- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    self.view.contentScaleFactor = self.view.window.windowScene.screen.nativeScale;
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    UILabel *prompt = currentScene.rotationPrompt;
    if (prompt) {
        prompt.frame = self.view.bounds;
        prompt.font = [UIFont systemFontOfSize:MAX(18.0, self.view.bounds.size.width / 42.0)
            weight:UIFontWeightSemibold];
    }
}
- (void)pressesBegan:(NSSet<UIPress *> *)presses withEvent:(UIPressesEvent *)event {
    for (UIPress *press in presses) {
        if (press.key) client.message(client.context, MIKeyDown, (int32_t)press.key.keyCode, NULL);
    }
    [super pressesBegan:presses withEvent:event];
}
- (void)pressesEnded:(NSSet<UIPress *> *)presses withEvent:(UIPressesEvent *)event {
    for (UIPress *press in presses) {
        UIKey *key = press.key;
        if (!key) continue;
        client.message(client.context, MIKeyUp, (int32_t)key.keyCode, NULL);
        // UIKeyInput handles text, Return and Backspace while editing. These
        // controls have no UIKeyInput callback and still arrive as HID keys.
        if (!self.view.isFirstResponder || key.keyCode == UIKeyboardHIDUsageKeyboardDeleteForward
                || key.keyCode == UIKeyboardHIDUsageKeyboardTab) {
            NSString *text = key.characters;
            switch (key.keyCode) {
                case UIKeyboardHIDUsageKeyboardDeleteOrBackspace: text = @"\b"; break;
                case UIKeyboardHIDUsageKeyboardDeleteForward: text = @"\x7f"; break;
                case UIKeyboardHIDUsageKeyboardReturnOrEnter:
                case UIKeyboardHIDUsageKeypadEnter: text = @"\r"; break;
                case UIKeyboardHIDUsageKeyboardTab: text = @"\t"; break;
                default: break;
            }
            if (text.length == 1) client.message(client.context, MIText, 0, text.UTF8String);
        }
    }
    [super pressesEnded:presses withEvent:event];
}
- (void)pressesCancelled:(NSSet<UIPress *> *)presses withEvent:(UIPressesEvent *)event {
    for (UIPress *press in presses) {
        if (press.key) client.message(client.context, MIKeyUp, (int32_t)press.key.keyCode, NULL);
    }
    [super pressesCancelled:presses withEvent:event];
}
@end

static MIDrawable drawable(GLKView *view) {
    UIEdgeInsets insets = view.safeAreaInsets;
    CGFloat scale = view.contentScaleFactor;
    GLint framebuffer;
    glGetIntegerv(GL_FRAMEBUFFER_BINDING, &framebuffer);
    return (MIDrawable){
        (int32_t)view.drawableWidth, (int32_t)view.drawableHeight,
        {(int32_t)(insets.left * scale), (int32_t)(insets.right * scale),
         (int32_t)(insets.top * scale), (int32_t)(insets.bottom * scale)},
        (uint32_t)framebuffer
    };
}

static bool tick(MITick kind, GLKView *view) {
    // UITouch.timestamp and systemUptime are both measured since boot.
    return client.tick(client.context, kind, NSProcessInfo.processInfo.systemUptime, drawable(view));
}

static NSString *copyDocument(NSURL *url) {
    BOOL scoped = [url startAccessingSecurityScopedResource];
    __block NSString *result;
    __block NSError *copyError;
    NSError *coordinationError;
    @try {
        NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
        [coordinator coordinateReadingItemAtURL:url options:NSFileCoordinatorReadingForUploading
            error:&coordinationError byAccessor:^(NSURL *source) {
                NSString *path = [directories[1] stringByAppendingPathComponent:source.lastPathComponent];
                if (![source.path.stringByStandardizingPath isEqualToString:path.stringByStandardizingPath]) {
                    // The coordinated URL can be a temporary upload. Copy it
                    // inside this accessor, not after returning to the run loop.
                    NSData *data = [NSData dataWithContentsOfURL:source options:NSDataReadingMappedIfSafe error:&copyError];
                    if (![data writeToFile:path options:NSDataWritingAtomic error:&copyError]) return;
                }
                result = path;
            }];
    } @finally {
        if (scoped) [url stopAccessingSecurityScopedResource];
    }
    if (!result) {
        NSError *error = coordinationError ?: copyError;
        NSLog(@"Import %@: %@", url, error);
        UIAlertController *alert = [UIAlertController alertControllerWithTitle:url.lastPathComponent
            message:error.localizedDescription preferredStyle:UIAlertControllerStyleAlert];
        [alert addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
        UIViewController *root = currentScene.window.rootViewController;
        [root presentViewController:alert animated:YES completion:nil];
    }
    return result;
}

static void importDocument(NSURL *url) {
    NSString *path = copyDocument(url);
    if (path) client.message(client.context, MIImport, 0, path.UTF8String);
}

@implementation MIScene
- (void)scene:(UIScene *)scene willConnectToSession:(UISceneSession *)session
      options:(UISceneConnectionOptions *)options {
    UIWindowScene *windowScene = (UIWindowScene *)scene;
    currentScene = self;
    self.window = [[UIWindow alloc] initWithWindowScene:windowScene];
    EAGLContext *context = [[EAGLContext alloc] initWithAPI:kEAGLRenderingAPIOpenGLES3];
    if (!context) context = [[EAGLContext alloc] initWithAPI:kEAGLRenderingAPIOpenGLES2];
    [EAGLContext setCurrentContext:context];
    self.game = [[MIGameView alloc] initWithFrame:self.window.bounds context:context];
    self.game.delegate = self;
    self.game.multipleTouchEnabled = YES;
    self.game.enableSetNeedsDisplay = NO;
    self.game.drawableColorFormat = GLKViewDrawableColorFormatRGBA8888;
    self.game.drawableDepthFormat = GLKViewDrawableDepthFormat16;
    MIController *controller = [MIController new];
    controller.view = self.game;
    self.window.rootViewController = controller;
    [self.window makeKeyAndVisible];
    self.game.contentScaleFactor = windowScene.screen.nativeScale;
    [self.game bindDrawable];
    glViewport(0, 0, (GLsizei)self.game.drawableWidth, (GLsizei)self.game.drawableHeight);
    self.initialized = tick(MIConnect, self.game);
    if (!self.initialized) return;
    [self scene:scene openURLContexts:options.URLContexts];
    self.displayLink = [CADisplayLink displayLinkWithTarget:self selector:@selector(drawFrame:)];
    self.displayLink.preferredFramesPerSecond = 60;
    [self.game display];
    [self.displayLink addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
}
- (void)drawFrame:(CADisplayLink *)link {
    [self.game display];
}
- (void)glkView:(GLKView *)view drawInRect:(CGRect)rect {
    if (self.initialized && !tick(MIDraw, view)) {
        self.initialized = NO;
        [self.displayLink invalidate];
    }
}
- (void)sceneWillResignActive:(UIScene *)scene {
    if (!self.initialized) return;
    self.displayLink.paused = YES;
    [EAGLContext setCurrentContext:self.game.context];
    tick(MIResignActive, self.game);
    glFinish();
}
- (void)sceneDidBecomeActive:(UIScene *)scene {
    if (!self.initialized) return;
    [EAGLContext setCurrentContext:self.game.context];
    tick(MIBecomeActive, self.game);
    self.displayLink.paused = NO;
}
- (void)scene:(UIScene *)scene openURLContexts:(NSSet<UIOpenURLContext *> *)contexts {
    for (UIOpenURLContext *item in contexts) importDocument(item.URL);
}
- (void)terminate {
    [self.displayLink invalidate];
    [EAGLContext setCurrentContext:self.game.context];
    if (self.initialized) tick(MITerminate, self.game);
    self.initialized = NO;
    glFinish();
    [EAGLContext setCurrentContext:nil];
    currentScene = nil;
}
- (void)sceneDidDisconnect:(UIScene *)scene {
    [self terminate];
    exit(0);
}
- (void)cancelBrowser:(UIBarButtonItem *)button {
    [self.window.rootViewController dismissViewControllerAnimated:YES completion:nil];
    client.message(client.context, MICancel, 0, NULL);
}
- (void)documentBrowser:(UIDocumentBrowserViewController *)controller
    didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    [controller dismissViewControllerAnimated:YES completion:^{
        NSMutableArray<NSString *> *files = [NSMutableArray array];
        for (NSURL *url in urls) {
            NSString *path = copyDocument(url);
            if (path) [files addObject:path];
        }
        for (NSUInteger i = 0; i < files.count; ++i) {
            client.message(client.context, MISelected, i + 1 == files.count, files[i].UTF8String);
        }
        if (!files.count) client.message(client.context, MICancel, 0, NULL);
    }];
}
@end

@interface MIApplication : UIResponder <UIApplicationDelegate>
@end

@implementation MIApplication
- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)options {
    application.idleTimerDisabled = YES;
    NSString *library = NSSearchPathForDirectoriesInDomains(NSLibraryDirectory, NSUserDomainMask, YES).firstObject;
    directories = @[[NSBundle.mainBundle.resourcePath stringByAppendingPathComponent:@"assets"],
        NSSearchPathForDirectoriesInDomains(NSDocumentDirectory, NSUserDomainMask, YES).firstObject,
        [library stringByAppendingPathComponent:@"local"],
        NSSearchPathForDirectoriesInDomains(NSCachesDirectory, NSUserDomainMask, YES).firstObject];
    return YES;
}
- (UISceneConfiguration *)application:(UIApplication *)application
    configurationForConnectingSceneSession:(UISceneSession *)session options:(UISceneConnectionOptions *)options {
    if (![session.role isEqualToString:UIWindowSceneSessionRoleApplication]) return nil;
    UISceneConfiguration *config = [[UISceneConfiguration alloc] initWithName:nil sessionRole:session.role];
    config.delegateClass = MIScene.class;
    return config;
}
- (BOOL)application:(UIApplication *)application openURL:(NSURL *)url options:(NSDictionary *)options {
    importDocument(url);
    return NO;
}
- (UIInterfaceOrientationMask)application:(UIApplication *)application
    supportedInterfaceOrientationsForWindow:(UIWindow *)window {
    return orientations;
}
- (void)applicationWillTerminate:(UIApplication *)application {
    [currentScene terminate];
}
@end

extern void mindustry_ios_exception(const char *message, const char *trace);

static void uncaughtException(NSException *exception) {
    NSString *message = exception.description;
    NSString *trace = [NSString stringWithFormat:@"%@\n%@", message,
        [exception.callStackSymbols componentsJoinedByString:@"\n"]];
    mindustry_ios_exception(message.UTF8String, trace.UTF8String);
    NSLog(@"%@", trace);
}

int32_t mi_application_main(int32_t argc, char **argv, MIDelegate delegate) {
    NSCAssert(NSThread.isMainThread, @"UIKit and EAGL application must start on the main thread");
    @autoreleasepool {
        client = delegate;
        NSSetUncaughtExceptionHandler(&uncaughtException);
        int result = UIApplicationMain(argc, argv, nil, NSStringFromClass(MIApplication.class));
        client = (MIDelegate){0};
        return result;
    }
}

void mi_log_crash(const char *message) {
    NSLog(@"Rust: %s", message);
}

const void *mi_gl_proc(const char *name) {
    return dlsym(RTLD_DEFAULT, name);
}

const char *mi_pasteboard(void) {
    static NSString *value;
    value = UIPasteboard.generalPasteboard.string;
    return value.UTF8String;
}

void mi_copy(const char *text) {
    UIPasteboard.generalPasteboard.string = [NSString stringWithUTF8String:text];
}

void mi_open_url(const char *url) {
    [UIApplication.sharedApplication openURL:[NSURL URLWithString:[NSString stringWithUTF8String:url]]
        options:@{} completionHandler:nil];
}

void mi_exit(void) {
    dispatch_async(dispatch_get_main_queue(), ^{
        [currentScene terminate];
        [NSThread exit];
    });
}

bool mi_is_pad(void) {
    return UIDevice.currentDevice.userInterfaceIdiom == UIUserInterfaceIdiomPad;
}

const char *mi_machine(void) {
    static struct utsname device;
    uname(&device);
    return device.machine;
}

float mi_native_scale(void) {
    return (float)currentScene.game.contentScaleFactor;
}

const char *mi_username(void) {
    return getpwuid(getuid())->pw_name;
}

int32_t mi_ios_version(void) {
    return (int32_t)NSProcessInfo.processInfo.operatingSystemVersion.majorVersion;
}

const char *mi_system_locale(void) {
    static NSString *identifier;
    NSLocale *language = [NSLocale localeWithLocaleIdentifier:NSLocale.preferredLanguages.firstObject];
    if ([language.languageCode isEqualToString:@"zh"]) {
        identifier = [language.scriptCode isEqualToString:@"Hant"] ? @"zh_TW" : @"zh_CN";
    } else {
        NSString *country = language.countryCode;
        identifier = country ? [NSString stringWithFormat:@"%@_%@", language.languageCode, country]
                             : language.languageCode;
    }
    return identifier.UTF8String;
}

const char *mi_directory(int32_t index) {
    return directories[index].UTF8String;
}

void mi_text_input(const char *title, const char *message, const char *initial, bool multiline, bool numeric) {
    NSString *name = [NSString stringWithUTF8String:title];
    NSString *body = message[0] ? [NSString stringWithUTF8String:message] : nil;
    NSString *text = [NSString stringWithUTF8String:initial];
    UIViewController *root = currentScene.window.rootViewController;
    if (multiline) {
        MIMultilineInput *dialog = [MIMultilineInput new];
        dialog.titleLabel = [UILabel new];
        dialog.titleLabel.text = name;
        if (body) {
            dialog.messageLabel = [UILabel new];
            dialog.messageLabel.text = body;
            dialog.messageLabel.font = [UIFont systemFontOfSize:13];
            dialog.messageLabel.textColor = UIColor.darkGrayColor;
        }
        dialog.input = [UITextView new];
        dialog.input.text = text;
        if (numeric) dialog.input.keyboardType = UIKeyboardTypeNumberPad;
        dialog.modalPresentationStyle = UIModalPresentationPageSheet;
        dialog.preferredContentSize = CGSizeMake(340, 340);
        dialog.presentationController.delegate = dialog;
        [root presentViewController:dialog animated:YES completion:^{ [dialog.input becomeFirstResponder]; }];
        return;
    }
    UIAlertController *alert = [UIAlertController alertControllerWithTitle:name message:body
        preferredStyle:UIAlertControllerStyleAlert];
    [alert addTextFieldWithConfigurationHandler:^(UITextField *field) {
        field.text = text;
        if (numeric) field.keyboardType = UIKeyboardTypeNumberPad;
    }];
    UITextField *field = alert.textFields.firstObject;
    [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel
        handler:^(UIAlertAction *action) { client.message(client.context, MITextInputResult, 0, NULL); }]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Ok" style:UIAlertActionStyleDefault
        handler:^(UIAlertAction *action) { client.message(client.context, MITextInputResult, 0, field.text.UTF8String); }]];
    [root presentViewController:alert animated:YES completion:nil];
}

void mi_open_browser(bool multiple, const char *title) {
    UIDocumentBrowserViewController *browser =
        [[UIDocumentBrowserViewController alloc] initForOpeningContentTypes:nil];
    browser.delegate = currentScene;
    browser.allowsDocumentCreation = NO;
    browser.allowsPickingMultipleItems = multiple;
    browser.modalPresentationStyle = UIModalPresentationFullScreen;
    browser.additionalLeadingNavigationBarButtonItems = @[
        [[UIBarButtonItem alloc] initWithTitle:[NSString stringWithUTF8String:title] style:UIBarButtonItemStylePlain
            target:currentScene action:@selector(cancelBrowser:)]
    ];
    [currentScene.window.rootViewController presentViewController:browser animated:YES completion:nil];
}

void mi_share(const char *path) {
    NSURL *file = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
    UIActivityViewController *sheet = [[UIActivityViewController alloc] initWithActivityItems:@[file]
        applicationActivities:nil];
    UIViewController *root = currentScene.window.rootViewController;
    if (mi_is_pad()) {
        UIPopoverPresentationController *popover = sheet.popoverPresentationController;
        CGRect bounds = root.view.bounds;
        popover.sourceView = root.view;
        popover.sourceRect = CGRectMake(CGRectGetMidX(bounds), CGRectGetMidY(bounds), 0, 0);
        popover.permittedArrowDirections = 0;
    }
    [root presentViewController:sheet animated:YES completion:nil];
}

void mi_force_landscape(bool force) {
    orientations = force ? UIInterfaceOrientationMaskLandscape : UIInterfaceOrientationMaskAll;
    if (@available(iOS 16.0, *)) {
        [currentScene.window.rootViewController setNeedsUpdateOfSupportedInterfaceOrientations];
        UIWindowSceneGeometryPreferencesIOS *geometry =
            [[UIWindowSceneGeometryPreferencesIOS alloc] initWithInterfaceOrientations:orientations];
        [currentScene.window.windowScene requestGeometryUpdateWithPreferences:geometry errorHandler:nil];
    } else {
        [UIViewController attemptRotationToDeviceOrientation];
    }
}

bool mi_is_portrait(void) {
    return UIInterfaceOrientationIsPortrait(currentScene.window.windowScene.interfaceOrientation);
}

void mi_landscape_overlay(bool visible) {
    if (!visible) {
        [currentScene.rotationPrompt removeFromSuperview];
        currentScene.rotationPrompt = nil;
        return;
    }
    UIView *root = currentScene.game;
    UILabel *label = [[UILabel alloc] initWithFrame:root.bounds];
    label.backgroundColor = [UIColor colorWithWhite:0 alpha:0.9];
    label.textColor = UIColor.whiteColor;
    label.textAlignment = NSTextAlignmentCenter;
    label.numberOfLines = 0;
    label.userInteractionEnabled = YES;
    label.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    label.text = @"Rotate the device to landscape orientation to use the editor.";
    currentScene.rotationPrompt = label;
    [root addSubview:label];
    [root setNeedsLayout];
}

void mi_show_keyboard(bool visible) {
    if (visible) [currentScene.game becomeFirstResponder];
    else [currentScene.game resignFirstResponder];
}

void mi_error(const char *title, const char *message) {
    UIAlertController *alert = [UIAlertController
        alertControllerWithTitle:[NSString stringWithUTF8String:title]
        message:[NSString stringWithUTF8String:message]
        preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
    [currentScene.window.rootViewController presentViewController:alert animated:YES completion:nil];
}
