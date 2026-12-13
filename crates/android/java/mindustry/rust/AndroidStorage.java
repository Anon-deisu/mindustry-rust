package mindustry.rust;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.Looper;
import android.telephony.TelephonyManager;
import android.widget.ArrayAdapter;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.FutureTask;
import java.util.concurrent.atomic.AtomicInteger;

/** Android SDK operations only; chooser result handling stays in the Rust launcher. */
public final class AndroidStorage {
    private static final AtomicInteger NEXT_REQUEST = new AtomicInteger(4100);

    private AndroidStorage() {}

    public interface LegacyChoiceListener {
        void onLegacyFilesChosen(int request, String[] uris, String[] paths);
        void onLegacyChooserCancelled(int request);
    }

    private static <T> T onUiThread(Activity activity, Callable<T> operation) throws Exception {
        if (Looper.myLooper() == Looper.getMainLooper()) return operation.call();
        FutureTask<T> task = new FutureTask<>(operation);
        activity.runOnUiThread(task);
        try {
            return task.get();
        } catch (ExecutionException failure) {
            Throwable cause = failure.getCause();
            if (cause instanceof Error) throw (Error) cause;
            throw (Exception) cause;
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw interrupted;
        }
    }

    public static int sdkVersion(Activity activity) {
        return Build.VERSION.SDK_INT;
    }

    public static int phoneType(Activity activity) {
        TelephonyManager telephony = (TelephonyManager) activity.getSystemService(Context.TELEPHONY_SERVICE);
        return telephony == null ? -1 : telephony.getPhoneType();
    }

    public static String externalFilesDirectory(Activity activity) throws IOException {
        File directory = activity.getExternalFilesDir(null);
        if (directory == null) throw new IOException("External app storage is not mounted");
        return directory.getAbsolutePath();
    }

    public static String localStorageDirectory(Activity activity) {
        return activity.getFilesDir().getAbsolutePath();
    }

    public static String cacheDirectory(Activity activity) {
        return activity.getCacheDir().getAbsolutePath();
    }

    /** Complete, versioned asset extraction; mutable user data never enters this directory. */
    public static synchronized String installAssets(Activity activity)
            throws IOException, PackageManager.NameNotFoundException {
        PackageInfo info = activity.getPackageManager().getPackageInfo(activity.getPackageName(), 0);
        long version = Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
        String stamp = activity.getPackageName() + "\n" + version + "\n" + info.lastUpdateTime + "\n";
        File installed = new File(activity.getFilesDir(), "runtime-assets");
        File marker = new File(installed, ".package-version");
        if (marker.isFile() && stamp.equals(readText(marker))) return installed.getAbsolutePath();

        File staging = new File(activity.getFilesDir(), "runtime-assets.installing");
        File previous = new File(activity.getFilesDir(), "runtime-assets.previous");
        removeTree(staging);
        makeDirectory(staging);
        AssetManager assets = activity.getAssets();
        String[] roots = assets.list("");
        if (roots == null || roots.length == 0) throw new IOException("The APK contains no runtime assets");
        for (String root : roots) copyAsset(assets, root, new File(staging, root));
        try (FileOutputStream output = new FileOutputStream(new File(staging, ".package-version"))) {
            output.write(stamp.getBytes(StandardCharsets.UTF_8));
            output.getFD().sync();
        }

        removeTree(previous);
        boolean replacing = installed.exists();
        if (replacing && !installed.renameTo(previous)) {
            throw new IOException("Cannot move installed runtime assets to " + previous);
        }
        if (!staging.renameTo(installed)) {
            IOException failure = new IOException("Cannot commit runtime assets to " + installed);
            if (replacing && !previous.renameTo(installed)) {
                failure.addSuppressed(new IOException("Cannot restore runtime assets from " + previous));
            }
            throw failure;
        }
        removeTree(previous);
        return installed.getAbsolutePath();
    }

    private static String readText(File file) throws IOException {
        try (InputStream input = new FileInputStream(file); ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            copyBytes(input, output);
            return new String(output.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static void makeDirectory(File directory) throws IOException {
        if (!directory.isDirectory() && !directory.mkdirs()) {
            throw new IOException("Cannot create directory " + directory);
        }
    }

    private static void copyAsset(AssetManager assets, String path, File destination) throws IOException {
        String[] children = assets.list(path);
        if (children == null) throw new IOException("Cannot enumerate APK asset " + path);
        if (children.length > 0) {
            makeDirectory(destination);
            for (String child : children) copyAsset(assets, path + "/" + child, new File(destination, child));
        } else {
            // APKs do not retain empty source directories: every leaf must be an asset file.
            try (InputStream input = assets.open(path, AssetManager.ACCESS_STREAMING);
                 FileOutputStream output = new FileOutputStream(destination)) {
                copyBytes(input, output);
            }
        }
    }

    private static void copyBytes(InputStream input, OutputStream output) throws IOException {
        byte[] buffer = new byte[65536];
        int count;
        while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
    }

    private static void removeTree(File file) throws IOException {
        if (!file.exists()) return;
        if (file.isDirectory()) {
            File[] children = file.listFiles();
            if (children == null) throw new IOException("Cannot enumerate directory " + file);
            for (File child : children) removeTree(child);
        }
        if (!file.delete()) throw new IOException("Cannot delete " + file);
    }

    public static boolean permissionGranted(Activity activity, String permission) {
        return (Build.VERSION.SDK_INT >= 23
            ? activity.checkSelfPermission(permission)
            : activity.getPackageManager().checkPermission(permission, activity.getPackageName()))
            == PackageManager.PERMISSION_GRANTED;
    }

    public static void requestPermissions(Activity activity, String[] permissions, int request) throws Exception {
        onUiThread(activity, () -> {
            activity.requestPermissions(permissions, request);
            return null;
        });
    }

    public static int startDocumentActivity(Activity activity, String action, String category,
            String mimeType, String title, boolean multiple) throws Exception {
        int request = NEXT_REQUEST.getAndIncrement();
        return onUiThread(activity, () -> {
            Intent intent = new Intent(action);
            intent.addCategory(category);
            intent.setType(mimeType);
            intent.putExtra(Intent.EXTRA_TITLE, title);
            intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            activity.startActivityForResult(intent, request);
            return request;
        });
    }

    public static byte[] readContentUri(Activity activity, String uri) throws IOException {
        try (InputStream input = activity.getContentResolver().openInputStream(Uri.parse(uri));
             ByteArrayOutputStream output = new ByteArrayOutputStream()) {
            if (input == null) throw new IOException("Document provider did not open " + uri);
            byte[] buffer = new byte[65536];
            int read;
            while ((read = input.read(buffer)) != -1) output.write(buffer, 0, read);
            return output.toByteArray();
        }
    }

    public static void writeContentUri(Activity activity, String uri, String mode, byte[] bytes) throws IOException {
        try (OutputStream output = activity.getContentResolver().openOutputStream(Uri.parse(uri), mode)) {
            if (output == null) throw new IOException("Document provider did not open " + uri);
            output.write(bytes);
        }
    }

    public static String getClipboard(Activity activity) throws Exception {
        String text = getClipboardText(activity);
        return text == null ? "" : text;
    }

    public static String getClipboardText(Activity activity) throws Exception {
        return onUiThread(activity, () -> {
            ClipboardManager clipboard = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
            ClipData clip = clipboard.getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) return null;
            return clip.getItemAt(0).coerceToText(activity).toString();
        });
    }

    public static void setClipboard(Activity activity, String text) throws Exception {
        onUiThread(activity, () -> {
            ClipboardManager clipboard = (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
            clipboard.setPrimaryClip(ClipData.newPlainText("Mindustry", text));
            return null;
        });
    }

    public static int showLegacyFileChooser(Activity activity, boolean open, String[] extensions,
            String fileName, boolean multiple) throws Exception {
        return showLegacyFileChooserAt(activity, open, extensions, fileName, multiple,
            Environment.getExternalStorageDirectory().getAbsolutePath());
    }

    public static int showLegacyFileChooserAt(Activity activity, boolean open, String[] extensions,
            String fileName, boolean multiple, String directory) throws Exception {
        int request = NEXT_REQUEST.getAndIncrement();
        return onUiThread(activity, () -> {
            new LegacyChooser(activity, request, open, extensions, fileName, multiple, new File(directory)).show();
            return request;
        });
    }

    /** Pre-scoped-storage browser. It returns file URIs, also accepted by ContentResolver. */
    private static final class LegacyChooser {
        private final Activity activity;
        private final LegacyChoiceListener listener;
        private final int request;
        private final boolean open;
        private final boolean multiple;
        private final String[] extensions;
        private final TextView location;
        private final ListView list;
        private final EditText name;
        private final List<File> entries = new ArrayList<>();
        private final LinkedHashSet<File> selected = new LinkedHashSet<>();
        private final AlertDialog dialog;
        private File directory;

        LegacyChooser(Activity activity, int request, boolean open, String[] extensions,
                String fileName, boolean multiple, File directory) {
            this.activity = activity;
            this.listener = (LegacyChoiceListener) activity;
            this.request = request;
            this.open = open;
            this.multiple = multiple;
            this.extensions = extensions;
            this.directory = directory;
            LinearLayout content = new LinearLayout(activity);
            content.setOrientation(LinearLayout.VERTICAL);
            location = new TextView(activity);
            content.addView(location);
            list = new ListView(activity);
            list.setChoiceMode(open && multiple ? ListView.CHOICE_MODE_MULTIPLE : ListView.CHOICE_MODE_NONE);
            content.addView(list, new LinearLayout.LayoutParams(-1, 0, 1));
            name = new EditText(activity);
            name.setSingleLine(true);
            name.setText(fileName);
            if (!open) content.addView(name);
            dialog = new AlertDialog.Builder(activity)
                .setTitle(open ? "Open file" : "Save file")
                .setView(content)
                .setNegativeButton(android.R.string.cancel, (view, button) -> listener.onLegacyChooserCancelled(request))
                .setPositiveButton(open ? "Open" : "Save", null)
                .create();
            dialog.setOnCancelListener(view -> listener.onLegacyChooserCancelled(request));
            list.setOnItemClickListener((parent, view, position, id) -> {
                File file = entries.get(position);
                if (file.isDirectory()) {
                    navigate(file);
                } else if (!open) {
                    name.setText(file.getName());
                } else if (multiple) {
                    if (list.isItemChecked(position)) selected.add(file);
                    else selected.remove(file);
                } else {
                    selected.clear();
                    selected.add(file);
                    finish();
                }
            });
            dialog.setOnShowListener(view -> {
                dialog.getWindow().setLayout(-1, -1);
                dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener(button -> {
                    if (open) {
                        if (!selected.isEmpty()) finish();
                    } else {
                        String file = name.getText().toString();
                        if (file.isEmpty() || file.contains("/") || file.equals(".") || file.equals("..")) {
                            name.setError("Enter a file name");
                            return;
                        }
                        selected.clear();
                        selected.add(new File(directory, file));
                        if (selected.iterator().next().exists()) {
                            new AlertDialog.Builder(activity).setMessage("Replace " + file + "?")
                                .setNegativeButton(android.R.string.cancel, null)
                                .setPositiveButton("Replace", (prompt, which) -> finish()).show();
                        } else finish();
                    }
                });
            });
        }

        void show() {
            navigate(directory);
            dialog.show();
        }

        private boolean matches(File file) {
            if (file.isDirectory() || !open || extensions.length == 0) return true;
            String lower = file.getName().toLowerCase(Locale.ROOT);
            for (String extension : extensions) {
                if (extension.equals("*") || lower.endsWith("." + extension.toLowerCase(Locale.ROOT))) return true;
            }
            return false;
        }

        private void navigate(File target) {
            File[] files = target.listFiles(this::matches);
            if (files == null) {
                new AlertDialog.Builder(activity).setMessage("Cannot read directory: " + target)
                    .setPositiveButton(android.R.string.ok, null).show();
                return;
            }
            directory = target;
            location.setText(directory.getAbsolutePath());
            Arrays.sort(files, (left, right) -> {
                if (left.isDirectory() != right.isDirectory()) return left.isDirectory() ? -1 : 1;
                return left.getName().compareToIgnoreCase(right.getName());
            });
            entries.clear();
            List<String> labels = new ArrayList<>();
            if (directory.getParentFile() != null) {
                entries.add(directory.getParentFile());
                labels.add("../");
            }
            for (File file : files) {
                entries.add(file);
                labels.add(file.getName() + (file.isDirectory() ? "/" : ""));
            }
            list.setAdapter(new ArrayAdapter<>(activity,
                open && multiple ? android.R.layout.simple_list_item_multiple_choice : android.R.layout.simple_list_item_1,
                labels));
            for (int index = 0; index < entries.size(); index++) list.setItemChecked(index, selected.contains(entries.get(index)));
        }

        private void finish() {
            String[] uris = new String[selected.size()];
            String[] paths = new String[selected.size()];
            int index = 0;
            for (File file : selected) {
                uris[index] = Uri.fromFile(file).toString();
                paths[index] = file.getAbsolutePath();
                index++;
            }
            dialog.dismiss();
            listener.onLegacyFilesChosen(request, uris, paths);
        }
    }
}
