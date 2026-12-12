package mindustry.rust;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.view.Choreographer;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.PointerIcon;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;


/** Android owns the window and event transport; the Rust client owns the game. */
public final class RustActivity extends Activity
        implements SurfaceHolder.Callback, AndroidStorage.LegacyChoiceListener {
    static { System.loadLibrary("mindustry_android"); }

    private Handler game;
    private GameView view;
    private Choreographer choreographer;
    // Accessed only on the owner Looper, including Choreographer callbacks.
    private boolean resumed;
    private boolean surfaceAvailable;
    private boolean framePending;
    private long previousFrame;

    private final Choreographer.FrameCallback frame = new Choreographer.FrameCallback() {
        @Override public void doFrame(long timeNanos) {
            framePending = false;
            if (!resumed || !surfaceAvailable) return;
            float delta = previousFrame == 0 ? 0f : (timeNanos - previousFrame) / 1_000_000_000f;
            previousFrame = timeNanos;
            nativeFrame(delta);
            scheduleFrame();
        }
    };

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        game = new Handler(Looper.getMainLooper());
        choreographer = Choreographer.getInstance();
        nativeCreate(this);
        view = new GameView();
        view.getHolder().addCallback(this);
        setContentView(view);
        view.requestFocus();
    }

    @Override protected void onResume() {
        super.onResume();
        nativeResume();
        resumed = true;
        previousFrame = 0;
        scheduleFrame();
    }

    @Override protected void onPause() {
        resumed = false;
        stopFrames();
        nativePause();
        super.onPause();
    }

    @Override protected void onDestroy() {
        view.getHolder().removeCallback(this);
        resumed = false;
        surfaceAvailable = false;
        stopFrames();
        game.removeCallbacksAndMessages(null);
        nativeDestroy();

        super.onDestroy();
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        Surface surface = holder.getSurface();
        nativeSurfaceCreated(surface);
        surfaceAvailable = true;
        previousFrame = 0;
        scheduleFrame();
    }

    @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        nativeSurfaceChanged(width, height);
    }

    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        // SurfaceHolder requires rendering and native-window use to stop before returning.
        surfaceAvailable = false;
        stopFrames();
        nativeSurfaceDestroyed();
    }

    private void scheduleFrame() {
        if (resumed && surfaceAvailable && !framePending) {
            framePending = true;
            choreographer.postFrameCallback(frame);
        }
    }

    private void stopFrames() {
        choreographer.removeFrameCallback(frame);
        framePending = false;
        previousFrame = 0;
    }

    public void confirmConnect(String host, int port) {
        game.post(() -> nativeConfirmConnect(host, port));
    }

    public void requestFrame() { game.post(this::scheduleFrame); }

    public void setImmersive(boolean enabled) {
        runOnUiThread(() -> getWindow().getDecorView().setSystemUiVisibility(enabled
                ? View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                    | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                : View.SYSTEM_UI_FLAG_LAYOUT_STABLE));
    }

    public void configureClient(boolean immersive, boolean hideStatusBar, boolean useGl30) {
        setImmersive(immersive);
        runOnUiThread(() -> {
            if (hideStatusBar) getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
            else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
        });
        // EGL context version is selected by the Rust Android surface, not by this View.
    }

    public void setImeAllowed(boolean allowed) { setKeyboardVisible(allowed); }

    public void setKeyboardVisible(boolean visible) {
        runOnUiThread(() -> {
            InputMethodManager input = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
            if (visible) {
                view.requestFocus();
                input.showSoftInput(view, InputMethodManager.SHOW_IMPLICIT);
            } else {
                input.hideSoftInputFromWindow(view.getWindowToken(), 0);
            }
        });
    }

    public void setPointerIcon(int type) {
        if (android.os.Build.VERSION.SDK_INT >= 24) {
            runOnUiThread(() -> view.setPointerIcon(PointerIcon.getSystemIcon(this, type)));
        }
    }

    @Override protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        Uri data = intent.getData();
        if (data != null) {
            String uri = data.toString();
            String path = data.getPath() == null ? "" : data.getPath();
            String scheme = data.getScheme();
            String host = data.getHost();
            int port = data.getPort();
            game.post(() -> nativeNewIntent(uri, path, scheme, host, port));
        }
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result != RESULT_OK) {
            game.post(() -> nativeDocumentResult(request, false, new String[0], new String[0]));
            return;
        }
        ClipData clip = data.getClipData();
        int count = clip == null ? 1 : clip.getItemCount();
        String[] uris = new String[count];
        String[] paths = new String[count];
        for (int index = 0; index < count; index++) {
            Uri uri = clip == null ? data.getData() : clip.getItemAt(index).getUri();
            uris[index] = uri.toString();
            paths[index] = documentName(uri);
        }
        game.post(() -> nativeDocumentResult(request, true, uris, paths));
    }

    private String documentName(Uri uri) {
        try (Cursor cursor = getContentResolver().query(uri,
                new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) return cursor.getString(0);
        }
        return uri.getLastPathSegment();
    }

    @Override public void onLegacyFilesChosen(int request, String[] uris, String[] paths) {
        game.post(() -> nativeDocumentResult(request, true, uris, paths));
    }

    @Override public void onLegacyChooserCancelled(int request) {
        game.post(() -> nativeDocumentResult(request, false, new String[0], new String[0]));
    }

    @Override public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(request, permissions, results);
        boolean[] granted = new boolean[results.length];
        for (int index = 0; index < results.length; index++) {
            granted[index] = results[index] == PackageManager.PERMISSION_GRANTED;
        }
        game.post(() -> nativePermissionsResult(request, granted));
    }

    private final class GameView extends SurfaceView {
        GameView() {
            super(RustActivity.this);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        private void touch(MotionEvent event, int index, int phase) {
            int pointer = event.getPointerId(index);
            float x = event.getX(index), y = event.getY(index);
            game.post(() -> nativeTouch(pointer, x, y, phase));
        }

        @Override public boolean onTouchEvent(MotionEvent event) {
            int action = event.getActionMasked();
            if (action == MotionEvent.ACTION_DOWN || action == MotionEvent.ACTION_POINTER_DOWN) {
                touch(event, event.getActionIndex(), 0);
            } else if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_POINTER_UP) {
                touch(event, event.getActionIndex(), 2);
            } else if (action == MotionEvent.ACTION_MOVE || action == MotionEvent.ACTION_CANCEL) {
                for (int index = 0; index < event.getPointerCount(); index++) {
                    touch(event, index, action == MotionEvent.ACTION_MOVE ? 1 : 3);
                }
            }
            return true;
        }

        @Override public boolean onKeyDown(int code, KeyEvent event) {
            if (code == KeyEvent.KEYCODE_VOLUME_UP || code == KeyEvent.KEYCODE_VOLUME_DOWN
                    || code == KeyEvent.KEYCODE_VOLUME_MUTE) return super.onKeyDown(code, event);
            game.post(() -> nativeKey(code, true));
            int unicode = event.getUnicodeChar();
            if (unicode != 0 && !event.isCtrlPressed() && !event.isAltPressed()) {
                String text = new String(Character.toChars(unicode));
                game.post(() -> nativeText(text));
            }
            return true;
        }

        @Override public boolean onKeyUp(int code, KeyEvent event) {
            if (code == KeyEvent.KEYCODE_VOLUME_UP || code == KeyEvent.KEYCODE_VOLUME_DOWN
                    || code == KeyEvent.KEYCODE_VOLUME_MUTE) return super.onKeyUp(code, event);
            game.post(() -> nativeKey(code, false));
            return true;
        }

        @Override public boolean onCheckIsTextEditor() { return true; }

        @Override public InputConnection onCreateInputConnection(EditorInfo attributes) {
            attributes.inputType = android.text.InputType.TYPE_CLASS_TEXT
                    | android.text.InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            attributes.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_ACTION_DONE;
            return new BaseInputConnection(this, false) {
                @Override public boolean commitText(CharSequence text, int position) {
                    String committed = text.toString();
                    game.post(() -> nativeText(committed));
                    return true;
                }

                @Override public boolean setComposingText(CharSequence text, int position) {
                    // A composing candidate is not committed client text.
                    return true;
                }

                @Override public boolean deleteSurroundingText(int before, int after) {
                    game.post(() -> {
                        for (int index = 0; index < before; index++) {
                            nativeKey(KeyEvent.KEYCODE_DEL, true);
                            nativeKey(KeyEvent.KEYCODE_DEL, false);
                        }
                        for (int index = 0; index < after; index++) {
                            nativeKey(KeyEvent.KEYCODE_FORWARD_DEL, true);
                            nativeKey(KeyEvent.KEYCODE_FORWARD_DEL, false);
                        }
                    });
                    return true;
                }

                @Override public boolean performEditorAction(int action) {
                    game.post(() -> {
                        nativeKey(KeyEvent.KEYCODE_ENTER, true);
                        nativeKey(KeyEvent.KEYCODE_ENTER, false);
                    });
                    return true;
                }
            };
        }
    }

    private static native void nativeCreate(RustActivity activity);
    private static native void nativeDestroy();
    private static native void nativeSurfaceCreated(Surface surface);
    private static native void nativeSurfaceChanged(int width, int height);
    private static native void nativeSurfaceDestroyed();
    private static native void nativeResume();
    private static native void nativePause();
    private static native void nativeFrame(float delta);
    private static native void nativeTouch(int pointer, float x, float y, int phase);
    private static native void nativeKey(int code, boolean down);
    private static native void nativeText(String text);
    private static native void nativeNewIntent(String uri, String path, String scheme, String host, int port);
    private static native void nativeDocumentResult(int request, boolean ok, String[] uris, String[] paths);
    private static native void nativePermissionsResult(int request, boolean[] granted);
    private static native void nativeConfirmConnect(String host, int port);
}
