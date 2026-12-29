package mindustry.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.opengl.GLSurfaceView;
import android.os.Build;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.telephony.TelephonyManager;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.util.Log;
import android.view.DisplayCutout;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import dalvik.system.DexClassLoader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.Locale;
import javax.microedition.khronos.egl.EGL10;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.egl.EGLContext;
import javax.microedition.khronos.egl.EGLDisplay;
import javax.microedition.khronos.opengles.GL10;

/** The Android UI thread owns the Activity; all game callbacks run on its GL thread. */
public final class AndroidLauncher extends Activity
        implements GLSurfaceView.Renderer, View.OnTouchListener, View.OnGenericMotionListener, View.OnKeyListener,
                   mindustry.rust.Bridge.JarFactory {
    static {
        System.loadLibrary("mindustry_android");
        Thread.UncaughtExceptionHandler handler = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            StringWriter trace = new StringWriter();
            error.printStackTrace(new PrintWriter(trace));
            nativeCrash(error.toString(), trace.toString());
            if (handler != null) {
                handler.uncaughtException(thread, error);
            } else {
                Log.e("Mindustry", "Uncaught client exception", error);
                System.exit(1);
            }
        });
    }

    private static native void nativeCrash(String message, String trace);
    private native boolean nativeCatchKey(int code, boolean alt);
    private native void nativeCreate(Uri launch, int width, int height);
    private native void nativeRestoreGl();
    private native void nativeResize(int width, int height);
    private native void nativeFrame(long nowNs);
    private native void nativeFocus(boolean focused, long nowNs);
    private native void nativePause(long nowNs);
    private native void nativeResume();
    private native void nativeDestroy(long nowNs);
    private native void nativeTouch(int action, int id, int buttons, float x, float y, long nowNs);
    private native void nativeHover(int x, int y);
    private native void nativeScroll(float horizontal, float vertical);
    private native void nativeKey(int code, boolean down, boolean alt);
    private native void nativeText(String text);
    private native void nativeTextInputResult(String text);
    private native void nativeIntent(Uri uri);
    private native void nativeDocuments(int request, boolean ok, Uri data, Uri[] clip);
    private native void nativePermissions(int request, int[] grants);

    private GLSurfaceView surface;
    private volatile int[] cutoutInsets = new int[4];
    private int nextRequest = 43;
    // Only the GL thread reads or writes these once the renderer is attached.
    private boolean created, running;
    private Uri launchUri;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        AndroidRhinoContext.bind(this);
        launchUri = takeIntentData(getIntent());
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        applyImmersiveMode();
        surface = new GLSurfaceView(this) {
            @Override
            public InputConnection onCreateInputConnection(EditorInfo out) {
                out.imeOptions |= EditorInfo.IME_FLAG_NO_EXTRACT_UI;
                out.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE;
                return new BaseInputConnection(this, false) {
                    @Override
                    public boolean commitText(CharSequence value, int newCursorPosition) {
                        String text = value.toString();
                        surface.queueEvent(() -> {
                            if (running) nativeText(text);
                        });
                        return true;
                    }

                    @Override
                    public boolean deleteSurroundingText(int before, int after) {
                        if (before != 1 || after != 0) return super.deleteSurroundingText(before, after);
                        sendKeyEvent(new KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_DEL));
                        sendKeyEvent(new KeyEvent(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_DEL));
                        return true;
                    }
                };
            }
        };
        surface.setEGLContextFactory(new GameContextFactory());
        surface.setEGLConfigChooser(AndroidLauncher::chooseEglConfig);
        if (Build.VERSION.SDK_INT >= 28) {
            surface.setOnApplyWindowInsetsListener((view, insets) -> {
                DisplayCutout cutout = insets.getDisplayCutout();
                cutoutInsets = cutout == null ? new int[4] : new int[] {
                    cutout.getSafeInsetLeft(), cutout.getSafeInsetRight(),
                    cutout.getSafeInsetTop(), cutout.getSafeInsetBottom()
                };
                int width = view.getWidth(), height = view.getHeight();
                surface.queueEvent(() -> {
                    if (created && running && width > 0 && height > 0) nativeResize(width, height);
                });
                return view.onApplyWindowInsets(insets);
            });
        }
        surface.setPreserveEGLContextOnPause(true);
        surface.setRenderer(this);
        surface.setOnTouchListener(this);
        surface.setOnGenericMotionListener(this);
        surface.setOnKeyListener(this);
        surface.setFocusableInTouchMode(true);
        setContentView(surface);
        surface.requestFocus();
    }

    // Source: Arc/backends/backend-android/.../surfaceview/GLSurfaceView20.java
    private static final class GameContextFactory implements GLSurfaceView.EGLContextFactory {
        private static final int EGL_CONTEXT_CLIENT_VERSION = 0x3098;
        private int version = 3;

        @Override
        public EGLContext createContext(EGL10 egl, EGLDisplay display, EGLConfig config) {
            int[] attributes = { EGL_CONTEXT_CLIENT_VERSION, version, EGL10.EGL_NONE };
            EGLContext context = egl.eglCreateContext(display, config, EGL10.EGL_NO_CONTEXT, attributes);
            if (version == 3 && (context == null || context == EGL10.EGL_NO_CONTEXT)) {
                Log.w("Mindustry", "EGL error " + egl.eglGetError() + " creating GLES 3; using GLES 2");
                version = 2;
                return createContext(egl, display, config);
            }
            return context;
        }

        @Override
        public void destroyContext(EGL10 egl, EGLDisplay display, EGLContext context) {
            egl.eglDestroyContext(display, context);
        }
    }

    private static EGLConfig chooseEglConfig(EGL10 egl, EGLDisplay display) {
        int[] required = {
            EGL10.EGL_RED_SIZE, 4, EGL10.EGL_GREEN_SIZE, 4, EGL10.EGL_BLUE_SIZE, 4,
            EGL10.EGL_RENDERABLE_TYPE, 4, EGL10.EGL_NONE // EGL_OPENGL_ES2_BIT
        };
        int[] count = new int[1];
        egl.eglChooseConfig(display, required, null, 0, count);
        if (count[0] == 0) {
            throw new IllegalArgumentException("No GLES2 EGL configurations");
        }
        EGLConfig[] configs = new EGLConfig[count[0]];
        egl.eglChooseConfig(display, required, configs, configs.length, count);
        int[] value = new int[1];
        EGLConfig rgb565 = null;
        for (EGLConfig config : configs) {
            egl.eglGetConfigAttrib(display, config, EGL10.EGL_DEPTH_SIZE, value);
            if (value[0] < 16) continue;
            egl.eglGetConfigAttrib(display, config, EGL10.EGL_RED_SIZE, value);
            int red = value[0];
            egl.eglGetConfigAttrib(display, config, EGL10.EGL_GREEN_SIZE, value);
            int green = value[0];
            egl.eglGetConfigAttrib(display, config, EGL10.EGL_BLUE_SIZE, value);
            int blue = value[0];
            egl.eglGetConfigAttrib(display, config, EGL10.EGL_ALPHA_SIZE, value);
            int alpha = value[0];
            if (red == 8 && green == 8 && blue == 8 && alpha == 0) return config;
            if (rgb565 == null && red == 5 && green == 6 && blue == 5 && alpha == 0) {
                rgb565 = config;
            }
        }
        if (rgb565 != null) return rgb565;
        throw new IllegalArgumentException("No RGB888 or RGB565 framebuffer with a 16-bit depth buffer");
    }

    private void applyImmersiveMode() {
        getWindow().getDecorView().setSystemUiVisibility(
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
            | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }

    @Override
    public void onSurfaceCreated(GL10 gl, EGLConfig config) {
        if (created) nativeRestoreGl();
    }

    @Override
    public void onSurfaceChanged(GL10 gl, int width, int height) {
        gl.glViewport(0, 0, width, height);
        if (!created) {
            nativeCreate(launchUri, width, height);
            launchUri = null;
            created = true;
            running = true;
        } else {
            nativeResize(width, height);
        }
    }

    @Override
    public void onDrawFrame(GL10 gl) {
        if (running) nativeFrame(System.nanoTime());
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) applyImmersiveMode();
        long time = System.nanoTime();
        surface.queueEvent(() -> {
            if (running) nativeFocus(focused, time);
        });
    }

    @Override
    protected void onPause() {
        long time = System.nanoTime();
        boolean finishing = isFinishing() || isChangingConfigurations();
        surface.queueEvent(() -> {
            if (running) {
                running = false;
                if (finishing) disposeClient(time);
                else nativePause(time);
            }
        });
        surface.onPause();
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        surface.onResume();
        surface.queueEvent(() -> {
            if (created && !running) {
                nativeResume();
                running = true;
            }
        });
    }

    @Override
    protected void onDestroy() {
        // A stopped Activity can be destroyed without another onPause. Check
        // creation on the same queue as the preceding pause/finish operation.
        surface.queueEvent(() -> disposeClient(System.nanoTime()));
        super.onDestroy();
    }

    private void disposeClient(long time) {
        if (!created) return;
        nativeDestroy(time);
        created = false;
        running = false;
    }

    @Override
    public boolean onTouch(View view, MotionEvent source) {
        long time = System.nanoTime();
        // The original MotionEvent is recycled as soon as this listener returns.
        // Copy once, preserving a single timestamp for every pointer in a move.
        MotionEvent event = MotionEvent.obtainNoHistory(source);
        surface.queueEvent(() -> {
            try {
                if (!running) return;
                int action = event.getActionMasked();
                if (action == MotionEvent.ACTION_MOVE) {
                    for (int index = 0; index < event.getPointerCount(); index++) {
                        sendPointer(event, index, time);
                    }
                } else {
                    sendPointer(event, event.getActionIndex(), time);
                }
            } finally {
                event.recycle();
            }
        });
        surface.requestRender();
        return true;
    }

    private void sendPointer(MotionEvent event, int index, long time) {
        nativeTouch(event.getActionMasked(), event.getPointerId(index), event.getButtonState(),
                    event.getX(index), event.getY(index), time);
    }

    @Override
    public boolean onGenericMotion(View view, MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_HOVER_MOVE -> {
                int x = (int)event.getX(), y = (int)event.getY();
                surface.queueEvent(() -> {
                    if (running) nativeHover(x, y);
                });
            }
            case MotionEvent.ACTION_SCROLL -> {
                float x = event.getAxisValue(MotionEvent.AXIS_HSCROLL);
                float y = event.getAxisValue(MotionEvent.AXIS_VSCROLL);
                surface.queueEvent(() -> {
                    if (running) nativeScroll(x, y);
                });
            }
        }
        surface.requestRender();
        return true;
    }

    @SuppressWarnings("deprecation") // Pre-API 29 IMEs use ACTION_MULTIPLE.
    @Override
    public boolean onKey(View view, int code, KeyEvent event) {
        int action = event.getAction();
        if (action == KeyEvent.ACTION_MULTIPLE && code == KeyEvent.KEYCODE_UNKNOWN) {
            String text = event.getCharacters();
            surface.queueEvent(() -> {
                if (running) nativeText(text);
            });
            return false;
        }
        boolean alt = event.isAltPressed();
        if (action == KeyEvent.ACTION_DOWN && event.getRepeatCount() > 0) {
            return nativeCatchKey(code, alt);
        }
        if (action != KeyEvent.ACTION_DOWN && action != KeyEvent.ACTION_UP) return false;
        int unicode = switch (code) {
            case KeyEvent.KEYCODE_DEL -> '\b';
            case KeyEvent.KEYCODE_FORWARD_DEL -> 0x7f;
            case KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> '\r';
            case KeyEvent.KEYCODE_TAB -> '\t';
            default -> event.getUnicodeChar();
        };
        surface.queueEvent(() -> {
            if (!running) return;
            nativeKey(code, action == KeyEvent.ACTION_DOWN, alt);
            if (action == KeyEvent.ACTION_UP && unicode != 0) {
                nativeText(String.valueOf((char)unicode));
            }
        });
        return code == 255 || (code == KeyEvent.KEYCODE_BACK && alt) || nativeCatchKey(code, alt);
    }

    @Override
    public void onBackPressed() {
        if (nativeCatchKey(KeyEvent.KEYCODE_BACK, false)) {
            surface.queueEvent(() -> {
                if (!running) return;
                nativeKey(KeyEvent.KEYCODE_BACK, true, false);
                nativeKey(KeyEvent.KEYCODE_BACK, false, false);
            });
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        Uri uri = takeIntentData(intent);
        if (uri != null) {
            surface.queueEvent(() -> {
                if (created) nativeIntent(uri);
                else launchUri = uri;
            });
        }
    }

    // Consume the same Intent that supplied the URI on the Activity thread.
    // A later intent must not be cleared when the client finally loads.
    private Uri takeIntentData(Intent intent) {
        Uri uri = intent.getData();
        if (uri != null) {
            intent.setAction(Intent.ACTION_MAIN).setData(null);
            setIntent(intent);
        }
        return uri;
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        boolean ok = result == RESULT_OK;
        Uri uri = ok && data != null ? data.getData() : null;
        ClipData clip = uri == null ? null : data.getClipData();
        Uri[] files = clip == null ? null : new Uri[clip.getItemCount()];
        if (clip != null) {
            for (int i = 0; i < files.length; i++) files[i] = clip.getItemAt(i).getUri();
        }
        surface.queueEvent(() -> {
            if (created) nativeDocuments(request, ok, uri, files);
        });
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        surface.queueEvent(() -> {
            if (created) nativePermissions(request, results);
        });
    }

    // Called by JniAndroidHost on the GL thread.
    @SuppressWarnings("deprecation")
    private long installedAt() throws PackageManager.NameNotFoundException {
        return getPackageManager().getPackageInfo(getPackageName(), 0).lastUpdateTime;
    }

    private String locale() {
        Locale locale = Locale.getDefault();
        String language = locale.getLanguage();
        String country = locale.getCountry();
        return country.isEmpty() ? language : language + "_" + country;
    }

    private float density() {
        return getResources().getDisplayMetrics().density;
    }

    private int[] safeInsets() {
        return cutoutInsets;
    }

    private void openUrl(String url) {
        runOnUiThread(() -> startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))));
    }

    private void exit() {
        runOnUiThread(this::finish);
    }

    private String readClipboard() {
        ClipboardManager manager = (ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
        ClipData clip = manager.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) return null;
        CharSequence text = clip.getItemAt(0).getText();
        return text == null ? null : text.toString();
    }

    private void writeClipboard(String text) {
        ClipboardManager manager = (ClipboardManager)getSystemService(CLIPBOARD_SERVICE);
        manager.setPrimaryClip(ClipData.newPlainText(null, text));
    }

    private int phoneType() {
        TelephonyManager manager = (TelephonyManager)getSystemService(Context.TELEPHONY_SERVICE);
        return manager == null ? -1 : manager.getPhoneType();
    }

    private void hide(boolean nonRoot) {
        runOnUiThread(() -> moveTaskToBack(nonRoot));
    }

    private void showKeyboard(boolean visible) {
        runOnUiThread(() -> {
            InputMethodManager manager = (InputMethodManager)getSystemService(INPUT_METHOD_SERVICE);
            if (visible) {
                surface.requestFocus();
                manager.showSoftInput(surface, 0);
            } else {
                manager.hideSoftInputFromWindow(surface.getWindowToken(), 0);
            }
        });
    }

    // Source: Arc/backends/backend-android/src/arc/backend/android/AndroidInput.java
    private void textInput(String title, String message, String text, boolean multiline,
                           boolean allowEmpty, boolean numeric, int maxLength) {
        runOnUiThread(() -> {
            AlertDialog.Builder alert = new AlertDialog.Builder(this);
            if (!title.isEmpty()) alert.setTitle(title);
            if (!message.isEmpty()) alert.setMessage(message);
            EditText input = new EditText(this);
            input.setImeOptions(EditorInfo.IME_FLAG_NO_FULLSCREEN);
            input.setText(text);
            if (numeric) input.setInputType(InputType.TYPE_CLASS_NUMBER);
            if (maxLength != -1) input.setFilters(new InputFilter[] { new InputFilter.LengthFilter(maxLength) });
            if (!multiline) input.setSingleLine();
            input.setSelection(input.length());
            alert.setView(input);
            alert.setPositiveButton(android.R.string.ok, (d, which) -> postTextInput(input.getText().toString()));
            alert.setNegativeButton(android.R.string.cancel, (d, which) -> postTextInput(null));
            alert.setOnCancelListener(d -> postTextInput(null));
            AlertDialog dialog = alert.show();
            if (!allowEmpty) {
                TextWatcher watcher = new TextWatcher() {
                    @Override public void beforeTextChanged(CharSequence text, int start, int count, int after) {}
                    @Override public void onTextChanged(CharSequence text, int start, int before, int count) {}
                    @Override public void afterTextChanged(Editable value) {
                        dialog.getButton(AlertDialog.BUTTON_POSITIVE).setEnabled(!value.toString().trim().isEmpty());
                    }
                };
                input.addTextChangedListener(watcher);
                watcher.afterTextChanged(input.getText());
            }
            input.requestFocus();
            dialog.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE
                | WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM);
            dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        });
    }

    private void postTextInput(String result) {
        surface.queueEvent(() -> {
            if (created) nativeTextInputResult(result);
        });
    }

    private void forceLandscape(boolean force) {
        runOnUiThread(() -> setRequestedOrientation(force
            ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            : ActivityInfo.SCREEN_ORIENTATION_USER));
    }

    private void requestStorage(String[] permissions, int code) {
        runOnUiThread(() -> requestPermissions(permissions, code));
    }

    private int startDocument(String action, String category, String type, String title, boolean multi) {
        int request = ++nextRequest;
        Intent intent = new Intent(action).addCategory(category).setType(type)
            .putExtra(Intent.EXTRA_TITLE, title);
        if (multi) intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        runOnUiThread(() -> startActivityForResult(intent, request));
        return request;
    }

    private String documentName(String uri) throws IOException {
        String[] columns = { OpenableColumns.DISPLAY_NAME };
        try (Cursor cursor = getContentResolver().query(Uri.parse(uri), columns, null, null, null)) {
            if (cursor == null || !cursor.moveToFirst()) throw new IOException("Document unavailable: " + uri);
            return cursor.getString(0);
        }
    }

    private static void copyDocument(InputStream input, OutputStream output) throws IOException {
        byte[] buffer = new byte[8192];
        int count;
        while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
    }

    private void readDocument(String uri, String path) throws IOException {
        try (InputStream input = getContentResolver().openInputStream(Uri.parse(uri));
             OutputStream output = new FileOutputStream(path)) {
            copyDocument(input, output);
        }
    }

    private void writeDocument(String uri, String path) throws IOException {
        try (InputStream input = new FileInputStream(path);
             OutputStream output = getContentResolver().openOutputStream(Uri.parse(uri), "rwt")) {
            copyDocument(input, output);
        }
    }

    @Override
    public native ClassLoader loadJar(String jar, ClassLoader parent) throws IOException;

    private ClassLoader createLoader(String jar, ClassLoader parent) {
        new File(jar).setReadOnly();
        return new DexClassLoader(jar, getFilesDir().getPath(), null, parent) {
            @Override
            protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
                Class<?> type = findLoadedClass(name);
                if (type == null) {
                    try {
                        type = findClass(name);
                    } catch (ClassNotFoundException | NoClassDefFoundError missing) {
                        return parent.loadClass(name);
                    }
                }
                if (resolve) resolveClass(type);
                return type;
            }
        };
    }
}
