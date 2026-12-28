package mindustry.android;

import android.app.Activity;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.net.Uri;
import android.opengl.GLSurfaceView;
import android.os.Bundle;
import android.telephony.TelephonyManager;
import android.text.InputType;
import android.util.Log;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import dalvik.system.DexClassLoader;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.HashMap;
import javax.microedition.khronos.egl.EGL10;
import javax.microedition.khronos.egl.EGLConfig;
import javax.microedition.khronos.egl.EGLContext;
import javax.microedition.khronos.egl.EGLDisplay;
import javax.microedition.khronos.opengles.GL10;

/** The Android UI thread owns the Activity; all game callbacks run on its GL thread. */
public final class AndroidLauncher extends Activity
        implements GLSurfaceView.Renderer, View.OnTouchListener, View.OnKeyListener {
    static {
        System.loadLibrary("mindustry_android");
    }

    private native int nativeConfiguration();
    private native boolean nativeCatchKey(int code, boolean alt);
    private native void nativeCreate(Uri launch, int width, int height, boolean gl30);
    private native void nativeRestoreGl(boolean gl30);
    private native void nativeResize(int width, int height);
    private native void nativeFrame(long nowNs);
    private native void nativeFocus(boolean focused, long nowNs);
    private native void nativePause(long nowNs);
    private native void nativeResume();
    private native void nativeDestroy(long nowNs);
    private native void nativeTouch(int action, int id, float x, float y, long nowNs);
    private native void nativeKey(int code, boolean down, boolean alt);
    private native void nativeText(String text);
    private native void nativeIntent(Uri uri);
    private native void nativeDocuments(int request, boolean ok, Uri data, Uri[] clip);
    private native void nativePermissions(int request, int[] grants);

    private GLSurfaceView surface;
    private int configuration;
    private int nextRequest = 43;
    // Only the GL thread reads or writes these once the renderer is attached.
    private boolean created, running, gl30;
    private Uri launchUri;
    private final HashMap<String, ClassLoader> loaders = new HashMap<>();

    @Override
    protected void onCreate(Bundle state) {
        Thread.UncaughtExceptionHandler handler = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            Log.e("Mindustry", "Uncaught client exception", error);
            if (handler != null) handler.uncaughtException(thread, error);
            else System.exit(1);
        });
        super.onCreate(state);
        launchUri = takeIntentData(getIntent());
        configuration = nativeConfiguration();
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        if ((configuration & 2) != 0) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        }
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
        surface.setEGLContextClientVersion(2);
        surface.setEGLConfigChooser(AndroidLauncher::chooseEglConfig);
        if ((configuration & 4) != 0) {
            surface.setEGLContextFactory(new GLSurfaceView.EGLContextFactory() {
                @Override
                public EGLContext createContext(EGL10 egl, EGLDisplay display, EGLConfig config) {
                    int[] attributes = {0x3098, 3, EGL10.EGL_NONE};
                    EGLContext context = egl.eglCreateContext(
                        display, config, EGL10.EGL_NO_CONTEXT, attributes);
                    int result = egl.eglGetError();
                    if (result == EGL10.EGL_SUCCESS && context != null && context != EGL10.EGL_NO_CONTEXT) {
                        return context;
                    }
                    attributes[1] = 2;
                    return egl.eglCreateContext(
                        display, config, EGL10.EGL_NO_CONTEXT, attributes);
                }

                @Override
                public void destroyContext(EGL10 egl, EGLDisplay display, EGLContext context) {
                    egl.eglDestroyContext(display, context);
                }
            });
        }
        surface.setPreserveEGLContextOnPause(true);
        surface.setRenderer(this);
        surface.setOnTouchListener(this);
        surface.setOnKeyListener(this);
        surface.setFocusableInTouchMode(true);
        setContentView(surface);
        surface.requestFocus();
    }

    private static EGLConfig chooseEglConfig(EGL10 egl, EGLDisplay display) {
        int[] required = {
            EGL10.EGL_RED_SIZE, 4, EGL10.EGL_GREEN_SIZE, 4, EGL10.EGL_BLUE_SIZE, 4,
            EGL10.EGL_RENDERABLE_TYPE, 4, EGL10.EGL_NONE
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
        if ((configuration & 1) != 0) {
            getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                | View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        }
    }

    @Override
    public void onSurfaceCreated(GL10 gl, EGLConfig config) {
        // AndroidGraphics.setupGL selects the backend from the context that
        // EGL actually created, even when GL30 was requested at startup.
        gl30 = (configuration & 4) != 0 && gl.glGetString(GL10.GL_VERSION).startsWith("OpenGL ES 3.");
        if (created) nativeRestoreGl(gl30);
    }

    @Override
    public void onSurfaceChanged(GL10 gl, int width, int height) {
        gl.glViewport(0, 0, width, height);
        if (!created) {
            nativeCreate(launchUri, width, height, gl30);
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
        nativeTouch(event.getActionMasked(), event.getPointerId(index),
                    event.getX(index), event.getY(index), time);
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
        int unicode = code == KeyEvent.KEYCODE_DEL ? '\b' : event.getUnicodeChar();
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

    private byte[] readDocument(String uri) throws IOException {
        try (InputStream input = getContentResolver().openInputStream(Uri.parse(uri));
             ByteArrayOutputStream bytes = new ByteArrayOutputStream()) {
            byte[] buffer = new byte[8192];
            int count;
            while ((count = input.read(buffer)) != -1) bytes.write(buffer, 0, count);
            return bytes.toByteArray();
        }
    }

    private void writeDocument(String uri, String mode, byte[] bytes) throws IOException {
        try (OutputStream output = getContentResolver().openOutputStream(Uri.parse(uri), mode)) {
            output.write(bytes);
        }
    }

    private void loadJar(String jar, String optimized) {
        ClassLoader parent = getClassLoader();
        loaders.put(jar, new DexClassLoader(jar, optimized, null, parent) {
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
        });
    }

    public ClassLoader modClassLoader(String jar) {
        return loaders.get(jar);
    }
}
