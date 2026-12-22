package io.github.puzapupbusiness_coder.anykey;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.GestureDescription;
import android.accessibilityservice.GestureDescription.StrokeDescription;
import android.graphics.Path;
import android.graphics.Point;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import java.util.HashMap;
import java.util.Map;
import java.util.Random;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Sends touches. Android runs one gesture at a time and a new one cancels the last,
 * so only one macro runs at once. Everything here happens on the main thread.
 */
final class Engine {
    /** Faster taps are dropped by Android and most apps. */
    static final int MIN_INTERVAL = 5;
    private static final int LONG_PRESS = 650;
    /** Fast taps are sent in groups of up to this many milliseconds, so stopping stays quick. */
    private static final int GROUP = 100;
    private static final int CHUNK = 60;

    private final MacroService service;
    private final Runnable changed;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Random random = new Random();

    /** The running macro ("left", "right", "record" or "task"), or null. */
    String kind;
    /** The macro that `count` belongs to. */
    String last;
    long count;
    /** The running step of a task, or -1. */
    int taskStep = -1;
    /** What the last task could not open, or null. */
    String taskError;
    /** Changes with every start and stop, so late callbacks of an old run do nothing. */
    private int run;

    Engine(MacroService service, Runnable changed) {
        this.service = service;
        this.changed = changed;
    }

    void stop() {
        run++;
        handler.removeCallbacksAndMessages(null);
        kind = null;
        taskStep = -1;
        changed.run();
    }

    private int begin(String newKind) {
        run++;
        handler.removeCallbacksAndMessages(null);
        kind = last = newKind;
        count = 0;
        changed.run();
        return run;
    }

    private static long limit(JSONObject config) {
        return config.optBoolean("limitOn") ? Math.max(1, config.optLong("limit", 1)) : Long.MAX_VALUE;
    }

    // ---- Taps and long presses -------------------------------------------------

    static long interval(JSONObject c) {
        long ms = ((c.optLong("hours") * 60 + c.optLong("minutes")) * 60 + c.optLong("seconds")) * 1000 + c.optLong("millis");
        return Math.max(MIN_INTERVAL, ms);
    }

    private long jittered(long interval, JSONObject config) {
        int jitter = config.optBoolean("jitterOn") ? config.optInt("jitter") : 0;
        if (jitter <= 0) return interval;
        return Math.max(MIN_INTERVAL, interval - jitter + random.nextInt(2 * jitter + 1));
    }

    /** `delay` gives the targets time to let touches through. */
    void tap(String newKind, JSONObject config, float x, float y, int delay) {
        int id = begin(newKind);
        handler.postDelayed(() -> tapGroup(id, config, Math.max(0, x), Math.max(0, y), SystemClock.uptimeMillis()), delay);
    }

    private void tapGroup(int id, JSONObject config, float x, float y, long due) {
        if (id != run) return;
        boolean hold = kind.equals("right"), twice = config.optBoolean("double") && !hold;
        long interval = interval(config), left = limit(config) - count;
        int perTap = twice ? 2 : 1;
        long most = Math.min(left, GestureDescription.getMaxStrokeCount() / perTap);
        GestureDescription.Builder gesture = new GestureDescription.Builder();
        Path point = new Path();
        point.moveTo(x, y);
        long time = 0;
        int taps = 0;
        do {
            long wait = jittered(interval, config);
            if (hold) {
                gesture.addStroke(new StrokeDescription(point, time, LONG_PRESS));
                time += Math.max(wait, LONG_PRESS + 50);
            } else if (twice) {
                // Android sees a double tap only with a gap of 40 to 300 ms.
                long gap = Math.max(1, Math.min(60, wait / 4)), press = Math.max(1, Math.min(30, wait / 4));
                gesture.addStroke(new StrokeDescription(point, time, press));
                gesture.addStroke(new StrokeDescription(point, time + press + gap, press));
                time += wait;
            } else {
                gesture.addStroke(new StrokeDescription(point, time, Math.max(1, Math.min(30, wait / 2))));
                time += wait;
            }
            taps++;
        } while (taps < most && !hold && time + interval <= GROUP);

        int done = taps;
        // A fixed schedule: small delays do not add up.
        long next = Math.max(due + time, SystemClock.uptimeMillis());
        send(gesture.build(), id, () -> {
            count += done;
            if (count >= limit(config)) stop();
            else handler.postAtTime(() -> tapGroup(id, config, x, y, next), next);
        // The user touched the screen, which wins over the macro. Try again shortly.
        }, () -> handler.postDelayed(() -> tapGroup(id, config, x, y, SystemClock.uptimeMillis()), 80));
    }

    // ---- Recordings ------------------------------------------------------------

    void play(Recording recording, JSONObject config) {
        if (recording.gestures.isEmpty()) return;
        float speed = (float) Math.max(0.1, Math.min(10, config.optDouble("speed", 1)));
        int id = begin("record");
        playFrom(id, recording, limit(config), speed, 0, SystemClock.uptimeMillis() + 60);
    }

    private void playFrom(int id, Recording recording, long limit, float speed, int index, long start) {
        if (id != run) return;
        long now = SystemClock.uptimeMillis();
        if (index == recording.gestures.size()) {
            long end = Math.max(now, start + (long) (recording.length / speed));
            handler.postAtTime(() -> {
                if (++count >= limit) stop();
                else playFrom(id, recording, limit, speed, 0, SystemClock.uptimeMillis());
            }, end);
            return;
        }
        Recording.Gesture gesture = recording.gestures.get(index);
        handler.postAtTime(
                () -> play(id, gesture, speed, () -> playFrom(id, recording, limit, speed, index + 1, start)),
                Math.max(now, start + (long) (gesture.at / speed)));
    }

    /** Repeats one gesture for the app below while recording. */
    void echo(Recording.Gesture gesture, Runnable done) {
        play(run, gesture, 1, done);
    }

    private void play(int id, Recording.Gesture gesture, float speed, Runnable done) {
        playChunk(id, gesture, speed, 0, SystemClock.uptimeMillis(), new HashMap<>(), done);
    }

    /**
     * Android moves a finger along its path at a constant speed. Sending the gesture in
     * short connected chunks keeps the original timing, such as drag and then hold.
     */
    private void playChunk(int id, Recording.Gesture gesture, float speed, float from, long start,
            Map<Recording.Stroke, StrokeDescription> held, Runnable done) {
        if (id != run) return;
        float to = from + CHUNK * speed, end = gesture.length();
        if (end - to < 5 * speed) to = Math.max(to, end + 1);
        GestureDescription.Builder builder = new GestureDescription.Builder();
        Map<Recording.Stroke, StrokeDescription> next = new HashMap<>();
        boolean any = false;
        for (Recording.Stroke stroke : gesture.strokes) {
            StrokeDescription before = held.get(stroke);
            if (before == null && (stroke.start() < from || stroke.start() >= to)) continue;
            float a = Math.max(from, stroke.start()), b = Math.min(to, stroke.end());
            boolean more = stroke.end() >= to;
            Path path = new Path();
            float[] p = stroke.at(a);
            path.moveTo(p[0], p[1]);
            for (int i = 0; i < stroke.points.size(); i += 3) {
                float t = stroke.points.get(i);
                if (t > a && t < b) path.lineTo(stroke.points.get(i + 1), stroke.points.get(i + 2));
            }
            p = stroke.at(b);
            path.lineTo(p[0], p[1]);
            long duration = Math.max(1, (long) ((b - a) / speed));
            StrokeDescription part = before != null
                    ? before.continueStroke(path, 0, duration, more)
                    : new StrokeDescription(path, (long) ((a - from) / speed), duration, more);
            if (more) next.put(stroke, part);
            builder.addStroke(part);
            any = true;
        }
        float until = to;
        if (!any) {
            done.run();
            return;
        }
        send(builder.build(), id, () -> {
            if (until > end) {
                done.run();
                return;
            }
            // Fingers that stay down must continue without a pause.
            long due = next.isEmpty() ? start + (long) (until / speed) : 0;
            handler.postAtTime(() -> playChunk(id, gesture, speed, until, start, next, done),
                    Math.max(due, SystemClock.uptimeMillis()));
        }, done);
    }

    // ---- Tasks -------------------------------------------------------------------

    /** Between two steps. */
    private static final int STEP_GAP = 40;
    /** How often and how long to look for a text field, which may still be opening. */
    private static final int FIELD_GAP = 100, FIELD_TRIES = 30;

    static boolean hasSteps(JSONObject config) {
        JSONArray steps = config.optJSONArray("steps");
        return steps != null && steps.length() > 0;
    }

    /** Runs steps such as "open", "click" and "wait"; src/smart.js describes them. */
    void task(JSONObject config, int delay) {
        if (!hasSteps(config)) return;
        taskError = null;
        int id = begin("task");
        long limit = config.has("limitOn") ? limit(config) : 1;
        handler.postDelayed(() -> step(id, config.optJSONArray("steps"), limit, 0), delay);
    }

    private void step(int id, JSONArray steps, long limit, int index) {
        if (id != run) return;
        if (index == steps.length()) {
            if (++count >= limit) {
                Log.i("AnyKey", "task: " + count + " rounds");
                stop();
            } else {
                step(id, steps, limit, 0);
            }
            return;
        }
        taskStep = index;
        JSONObject step = steps.optJSONObject(index);
        if (step == null) step = new JSONObject();
        Runnable next = () -> handler.postDelayed(() -> step(id, steps, limit, index + 1), STEP_GAP);
        Point screen = service.screen();
        switch (step.optString("do")) {
            case "open": {
                String target = step.optString("target").trim();
                if (Device.open(service, target)) {
                    next.run();
                } else {
                    taskError = target;
                    stop();
                }
                return;
            }
            case "click": {
                boolean at = step.optBoolean("at");
                float x = at ? Math.max(0, step.optInt("x")) : screen.x / 2f;
                float y = at ? Math.max(0, step.optInt("y")) : screen.y / 2f;
                long hold = Math.max(0, step.optLong("hold"));
                if (step.optString("button").equals("right")) hold = Math.max(600, hold);
                clicks(id, x, y, Math.min(hold, GestureDescription.getMaxGestureDuration()),
                        Math.max(MIN_INTERVAL, step.optLong("gap", 100)), Math.max(1, step.optLong("times", 1)),
                        SystemClock.uptimeMillis(), next);
                return;
            }
            case "swipe":
                swipe(id, step.optString("dir"), screen, next);
                return;
            case "type": {
                String text = step.optString("text");
                field(id, () -> Device.type(service, text), FIELD_TRIES, next);
                return;
            }
            case "key": {
                // Android lets no app press keys, except Enter of the on-screen keyboard.
                JSONArray keys = step.optJSONArray("keys");
                if (keys != null && keys.length() == 1 && keys.optString(0).equals("Enter")) {
                    field(id, () -> Device.enter(service), FIELD_TRIES, next);
                } else {
                    next.run();
                }
                return;
            }
            case "wait":
                handler.postDelayed(next, Math.max(0, step.optLong("ms")));
                return;
            default:
                next.run();
        }
    }

    private void clicks(int id, float x, float y, long hold, long gap, long left, long due, Runnable done) {
        if (id != run) return;
        Path point = new Path();
        point.moveTo(x, y);
        long press = hold > 0 ? hold : Math.min(30, gap / 2), each = Math.max(gap, press + (hold > 0 ? 50 : 1));
        long most = Math.min(left, GestureDescription.getMaxStrokeCount());
        GestureDescription.Builder gesture = new GestureDescription.Builder();
        long time = 0;
        int count = 0;
        do {
            gesture.addStroke(new StrokeDescription(point, time, press));
            time += each;
            count++;
        } while (count < most && time <= GROUP);

        long rest = left - count, next = Math.max(due + time, SystemClock.uptimeMillis());
        send(gesture.build(), id, () -> {
            if (rest <= 0) done.run();
            else handler.postAtTime(() -> clicks(id, x, y, hold, gap, rest, next, done), next);
        }, () -> handler.postDelayed(() -> clicks(id, x, y, hold, gap, left, SystemClock.uptimeMillis(), done), 80));
    }

    /** The finger moves across the middle of the screen, away from the edges that Android uses itself. */
    private void swipe(int id, String dir, Point screen, Runnable done) {
        if (id != run) return;
        float x = screen.x / 2f, y = screen.y / 2f, dx = 0, dy = 0;
        switch (dir) {
            case "down": dy = screen.y * .2f; break;
            case "left": dx = -screen.x * .3f; break;
            case "right": dx = screen.x * .3f; break;
            default: dy = -screen.y * .2f;
        }
        Path path = new Path();
        path.moveTo(x - dx, y - dy);
        path.lineTo(x + dx, y + dy);
        GestureDescription gesture = new GestureDescription.Builder().addStroke(new StrokeDescription(path, 0, 300)).build();
        send(gesture, id, done, () -> handler.postDelayed(() -> swipe(id, dir, screen, done), 80));
    }

    /** Tries again until a text field has the cursor; without one the step is left out. */
    private void field(int id, java.util.function.BooleanSupplier action, int tries, Runnable done) {
        if (id != run) return;
        if (action.getAsBoolean() || tries <= 1) done.run();
        else handler.postDelayed(() -> field(id, action, tries - 1, done), FIELD_GAP);
    }

    private void send(GestureDescription gesture, int id, Runnable done, Runnable cancelled) {
        boolean sent = service.dispatchGesture(gesture, new AccessibilityService.GestureResultCallback() {
            @Override
            public void onCompleted(GestureDescription g) {
                if (id == run) done.run();
            }

            @Override
            public void onCancelled(GestureDescription g) {
                if (id == run) cancelled.run();
            }
        }, handler);
        if (!sent && id == run) stop();
    }
}
