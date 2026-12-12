package mindustry.rust;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.util.Log;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.charset.StandardCharsets;

/** Android system calls only; launcher policy and game operations live in Rust. */
public final class AndroidServices {
    private static final String TAG = "MindustryRust";

    private AndroidServices() {}

    public static void openUri(Activity activity, String uri) {
        activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(uri)));
    }

    public static synchronized void installCrashHandler(Activity activity) {
        Thread.UncaughtExceptionHandler previous = Thread.getDefaultUncaughtExceptionHandler();
        if (!(previous instanceof CrashHandler)) {
            Thread.setDefaultUncaughtExceptionHandler(
                    new CrashHandler(activity.getApplicationContext(), previous));
        }
    }

    public static void moveTaskToBack(Activity activity, boolean nonRoot) {
        activity.runOnUiThread(() -> activity.moveTaskToBack(nonRoot));
    }

    public static void setRequestedOrientation(Activity activity, int orientation) {
        activity.runOnUiThread(() -> activity.setRequestedOrientation(orientation));
    }

    public static Uri intentUri(Activity activity) {
        return activity.getIntent().getData();
    }

    public static void consumeIntentData(Activity activity) {
        Intent consumed = activity.getIntent();
        activity.runOnUiThread(() -> {
            consumed.setAction(Intent.ACTION_MAIN);
            consumed.setData(null);
        });
    }

    public static void confirmConnect(Activity activity, String host, int port,
            String title, String message, String cancel, String confirm) {
        activity.runOnUiThread(() -> new AlertDialog.Builder(activity)
                .setTitle(title)
                .setMessage(message)
                .setNegativeButton(cancel, null)
                .setPositiveButton(confirm, (dialog, which) ->
                        ((RustActivity) activity).confirmConnect(host, port))
                .show());
    }

    /** Post rather than throw across JNI; Android's system crash handler owns termination. */
    public static void reportFatal(Activity activity, String details) {
        new Handler(Looper.getMainLooper()).post(() -> {
            throw new IllegalStateException("Rust native failure:\n" + details);
        });
    }

    private static final class CrashHandler implements Thread.UncaughtExceptionHandler {
        private final Context application;
        private final Thread.UncaughtExceptionHandler previous;

        CrashHandler(Context application, Thread.UncaughtExceptionHandler previous) {
            this.application = application;
            this.previous = previous;
        }

        @Override
        public void uncaughtException(Thread thread, Throwable error) {
            Log.e(TAG, "Uncaught exception on " + thread.getName(), error);
            try {
                writeCrash(thread, error);
            } catch (IOException writeError) {
                Log.e(TAG, "Could not write Android crash report", writeError);
            } finally {
                if (previous != null) {
                    previous.uncaughtException(thread, error);
                } else {
                    Process.killProcess(Process.myPid());
                    System.exit(1);
                }
            }
        }

        private void writeCrash(Thread thread, Throwable error) throws IOException {
            File directory = application.getExternalFilesDir("crashes");
            if (directory == null) {
                throw new IOException("Android external app storage is unavailable");
            }
            StringWriter stack = new StringWriter();
            error.printStackTrace(new PrintWriter(stack));
            File report = File.createTempFile("crash-" + System.currentTimeMillis() + "-", ".txt", directory);
            try (OutputStreamWriter writer = new OutputStreamWriter(
                    new FileOutputStream(report), StandardCharsets.UTF_8)) {
                writer.write("Mindustry Rust Android crash\n");
                writer.write("Android API: " + Build.VERSION.SDK_INT + "\n");
                writer.write("Android release: " + Build.VERSION.RELEASE + "\n");
                writer.write("Device: " + Build.MANUFACTURER + " " + Build.MODEL + "\n");
                writer.write("Thread: " + thread.getName() + "\n\n");
                writer.write(stack.toString());
            }
            Log.e(TAG, "Crash report written to " + report.getAbsolutePath());
        }
    }
}
