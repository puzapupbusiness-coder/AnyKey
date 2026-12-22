package io.github.puzapupbusiness_coder.anykey;

import android.content.Context;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Settings and the last recording, kept as JSON files in the app's private folder. */
final class Store {
    private Store() {}

    private static JSONObject read(Context context, String name) {
        try {
            byte[] bytes = Files.readAllBytes(new File(context.getFilesDir(), name).toPath());
            return new JSONObject(new String(bytes, StandardCharsets.UTF_8));
        } catch (IOException | JSONException e) {
            return new JSONObject();
        }
    }

    private static void write(Context context, String name, JSONObject json) {
        try {
            Files.write(new File(context.getFilesDir(), name).toPath(), json.toString().getBytes(StandardCharsets.UTF_8));
        } catch (IOException e) {
            android.util.Log.w("AnyKey", "could not save " + name, e);
        }
    }

    /** Empty before the first start; the page fills in the defaults. */
    static JSONObject settings(Context context) {
        return read(context, "settings.json");
    }

    static void saveSettings(Context context, JSONObject settings) {
        write(context, "settings.json", settings);
    }

    static JSONObject macro(Context context, String kind) {
        JSONObject macro = settings(context).optJSONObject(kind);
        return macro == null ? new JSONObject() : macro;
    }

    static Recording recording(Context context) {
        return Recording.fromJson(read(context, "recording.json"));
    }

    static void saveRecording(Context context, Recording recording) {
        write(context, "recording.json", recording.toJson());
    }

    static JSONObject idleStatus(Context context) throws JSONException {
        JSONArray macros = new JSONArray();
        for (int i = 0; i < 5; i++) macros.put(new JSONObject().put("running", false).put("count", 0));
        Recording saved = recording(context);
        return new JSONObject().put("macros", macros).put("recording", false)
                .put("length", saved.length).put("presses", saved.touches())
                .put("taskStep", -1).put("taskError", JSONObject.NULL);
    }
}
