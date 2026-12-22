package io.github.puzapupbusiness_coder.anykey;

import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Recorded touches. All times are in milliseconds. */
final class Recording {
    /** One finger from down to up. */
    static final class Stroke {
        /** t, x, y, t, x, y, … with t counted from the start of the gesture. */
        final List<Float> points = new ArrayList<>();

        void add(float t, float x, float y) {
            int n = points.size();
            // Android refuses touches outside the screen on the left or top.
            points.add(n == 0 ? t : Math.max(t, points.get(n - 3)));
            points.add(Math.max(0, x));
            points.add(Math.max(0, y));
        }

        float start() {
            return points.get(0);
        }

        float end() {
            return points.get(points.size() - 3);
        }

        /** Where the finger is at time t. */
        float[] at(float t) {
            int last = points.size() - 3;
            for (int i = 0; i < last; i += 3) {
                float t0 = points.get(i), t1 = points.get(i + 3);
                if (t < t1) {
                    float part = Math.max(0, (t - t0) / (t1 - t0));
                    return new float[] {
                        points.get(i + 1) + part * (points.get(i + 4) - points.get(i + 1)),
                        points.get(i + 2) + part * (points.get(i + 5) - points.get(i + 2))
                    };
                }
            }
            return new float[] {points.get(last + 1), points.get(last + 2)};
        }
    }

    /** From the first finger down to the last finger up. */
    static final class Gesture {
        /** When it starts, counted from the start of the recording. */
        long at;
        final List<Stroke> strokes = new ArrayList<>();

        float length() {
            float end = 0;
            for (Stroke stroke : strokes) end = Math.max(end, stroke.end());
            return end;
        }
    }

    long length;
    final List<Gesture> gestures = new ArrayList<>();

    int touches() {
        int touches = 0;
        for (Gesture gesture : gestures) touches += gesture.strokes.size();
        return touches;
    }

    JSONObject toJson() {
        try {
            JSONArray all = new JSONArray();
            for (Gesture gesture : gestures) {
                JSONArray strokes = new JSONArray();
                for (Stroke stroke : gesture.strokes) {
                    JSONArray points = new JSONArray();
                    for (float value : stroke.points) points.put(Math.round(value * 10) / 10.0);
                    strokes.put(points);
                }
                all.put(new JSONObject().put("at", gesture.at).put("strokes", strokes));
            }
            return new JSONObject().put("length", length).put("gestures", all);
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    static Recording fromJson(JSONObject json) {
        Recording recording = new Recording();
        recording.length = json.optLong("length");
        JSONArray all = json.optJSONArray("gestures");
        for (int i = 0; all != null && i < all.length(); i++) {
            Gesture gesture = new Gesture();
            gesture.at = all.optJSONObject(i).optLong("at");
            JSONArray strokes = all.optJSONObject(i).optJSONArray("strokes");
            for (int j = 0; j < strokes.length(); j++) {
                JSONArray points = strokes.optJSONArray(j);
                Stroke stroke = new Stroke();
                for (int k = 0; k + 2 < points.length(); k += 3) {
                    stroke.add((float) points.optDouble(k), (float) points.optDouble(k + 1), (float) points.optDouble(k + 2));
                }
                if (!stroke.points.isEmpty()) gesture.strokes.add(stroke);
            }
            if (!gesture.strokes.isEmpty()) recording.gestures.add(gesture);
        }
        return recording;
    }
}
