package io.github.puzapupbusiness_coder.anykey;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Finds, downloads and installs new versions from the GitHub releases page. */
final class Updates {
    private static final String API = "https://api.github.com/repos/puzapupbusiness-coder/AnyKey/releases/latest";
    private static final String DOWNLOADS = "https://github.com/puzapupbusiness-coder/AnyKey/releases/download/";
    private static final String FILE = "AnyKey-Android.apk";

    private static String stage = "idle";
    private static String version, notes, url, digest;
    private static File file;

    private Updates() {}

    static synchronized JSONObject info() throws JSONException {
        return new JSONObject().put("current", BuildConfig.VERSION_NAME).put("stage", stage)
                .put("version", version == null ? JSONObject.NULL : version)
                .put("notes", notes == null ? JSONObject.NULL : notes);
    }

    private static synchronized void set(String newStage) {
        stage = newStage;
    }

    static synchronized void check(Context context, boolean download) {
        boolean known = stage.equals("available");
        if (stage.equals("checking") || stage.equals("downloading") || stage.equals("ready") || (known && !download)) return;
        stage = known ? "downloading" : "checking";
        File target = new File(context.getCacheDir(), FILE);
        new Thread(() -> {
            try {
                if (!known && !find()) {
                    set("latest");
                } else if (!download) {
                    set("available");
                } else {
                    set("downloading");
                    download(target);
                    set("ready");
                }
            } catch (Exception e) {
                android.util.Log.w("AnyKey", "update failed", e);
                set("failed");
            }
        }).start();
    }

    private static InputStream open(String address) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) new URL(address).openConnection();
        connection.setConnectTimeout(20_000);
        connection.setReadTimeout(30_000);
        return connection.getInputStream();
    }

    private static boolean find() throws IOException, JSONException {
        JSONObject release;
        try (InputStream in = open(API)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            copy(in, out);
            release = new JSONObject(out.toString(StandardCharsets.UTF_8.name()));
        } catch (java.io.FileNotFoundException nothingReleasedYet) {
            return false;
        }
        String tag = release.getString("tag_name").replaceFirst("^v", "");
        if (!isNewer(tag, BuildConfig.VERSION_NAME)) return false;
        JSONArray assets = release.getJSONArray("assets");
        for (int i = 0; i < assets.length(); i++) {
            JSONObject asset = assets.getJSONObject(i);
            String address = asset.getString("browser_download_url"), sum = asset.optString("digest");
            if (asset.getString("name").equals(FILE) && address.startsWith(DOWNLOADS) && sum.startsWith("sha256:")) {
                synchronized (Updates.class) {
                    version = tag;
                    notes = release.isNull("body") ? "" : release.getString("body");
                    url = address;
                    digest = sum;
                }
                return true;
            }
        }
        return false;
    }

    static boolean isNewer(String version, String than) {
        String[] a = version.split("\\."), b = than.split("\\.");
        if (a.length != 3 || b.length != 3) return false;
        try {
            for (int i = 0; i < 3; i++) {
                int difference = Integer.parseInt(a[i]) - Integer.parseInt(b[i]);
                if (difference != 0) return difference > 0;
            }
        } catch (NumberFormatException e) {
            return false;
        }
        return false;
    }

    private static void download(File target) throws Exception {
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        try (InputStream in = open(url); OutputStream out = new FileOutputStream(target)) {
            byte[] buffer = new byte[65536];
            for (int n; (n = in.read(buffer)) > 0; ) {
                hash.update(buffer, 0, n);
                out.write(buffer, 0, n);
            }
        }
        StringBuilder sum = new StringBuilder("sha256:");
        for (byte b : hash.digest()) sum.append(String.format("%02x", b));
        if (!sum.toString().equals(digest)) {
            target.delete();
            throw new IOException("the checksum does not match");
        }
        file = target;
    }

    private static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] buffer = new byte[65536];
        for (int n; (n = in.read(buffer)) > 0; ) out.write(buffer, 0, n);
    }

    /** Android checks that the update has the same signature and asks the user. */
    static void install(Context context) {
        if (file == null) return;
        PackageInstaller installer = context.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(context.getPackageName());
        try (PackageInstaller.Session session = installer.openSession(installer.createSession(params))) {
            try (InputStream in = new FileInputStream(file); OutputStream out = session.openWrite("app", 0, file.length())) {
                copy(in, out);
                session.fsync(out);
            }
            int mutable = android.os.Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0;
            session.commit(PendingIntent.getBroadcast(context, 0, new Intent(context, Result.class),
                    PendingIntent.FLAG_UPDATE_CURRENT | mutable).getIntentSender());
        } catch (IOException e) {
            throw new IllegalStateException(e.getMessage());
        }
    }

    /** Opens the system's install question. */
    public static final class Result extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                Intent question = intent.getParcelableExtra(Intent.EXTRA_INTENT);
                if (question != null) context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                if (MacroService.running != null) MacroService.running.closePanel();
            } else if (status != PackageInstaller.STATUS_SUCCESS) {
                android.util.Log.w("AnyKey", "install failed: " + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            }
        }
    }
}
