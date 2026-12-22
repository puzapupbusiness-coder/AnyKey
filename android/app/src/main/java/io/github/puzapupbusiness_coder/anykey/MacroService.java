package io.github.puzapupbusiness_coder.anykey;

import android.accessibilityservice.AccessibilityService;
import android.content.res.Configuration;
import android.graphics.PixelFormat;
import android.graphics.Point;
import android.os.Build;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.view.WindowManager.LayoutParams;
import android.view.accessibility.AccessibilityEvent;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Shows the round button, the panel and the targets over other apps, and runs the macros. */
public class MacroService extends AccessibilityService {
    /** The running service, or null while access is not granted. */
    static MacroService running;

    private WindowManager windows;
    private Engine engine;
    private Bubble bubble;
    private Panel panel;
    private boolean panelOpen;
    private final Target[] targets = new Target[2];
    private Recorder recorder;
    private Recording recording;

    @Override
    protected void onServiceConnected() {
        windows = getSystemService(WindowManager.class);
        engine = new Engine(this, this::update);
        recording = Store.recording(this);
        targets[0] = new Target(this, "left", 0xFF007AFF);
        targets[1] = new Target(this, "right", 0xFFFF9500);
        bubble = new Bubble(this);
        running = this;
        if (MainActivity.waiting != null) MainActivity.waiting.finish();
        openPanel();
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {}

    @Override
    public void onInterrupt() {}

    @Override
    public void onDestroy() {
        running = null;
        if (engine != null) engine.stop();
        hideAll();
        if (panel != null) panel.web.destroy();
        super.onDestroy();
    }

    // ---- Windows ---------------------------------------------------------------

    int dp(float dp) {
        return Math.round(dp * getResources().getDisplayMetrics().density);
    }

    Point screen() {
        Point size = new Point();
        windows.getDefaultDisplay().getRealSize(size);
        return size;
    }

    /** Accessibility windows need no separate permission to appear over other apps. */
    LayoutParams params(int width, int height, int flags) {
        LayoutParams p = new LayoutParams(width, height, LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
                flags | LayoutParams.FLAG_LAYOUT_IN_SCREEN | LayoutParams.FLAG_LAYOUT_NO_LIMITS
                        | LayoutParams.FLAG_HARDWARE_ACCELERATED,
                PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.TOP | Gravity.LEFT;
        if (Build.VERSION.SDK_INT >= 30) {
            p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
            p.setFitInsetsTypes(0);
        } else if (Build.VERSION.SDK_INT >= 28) {
            p.layoutInDisplayCutoutMode = LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
        return p;
    }

    void show(View view, LayoutParams p) {
        if (isShown(view)) windows.updateViewLayout(view, p);
        else windows.addView(view, p);
    }

    void hide(View view) {
        if (isShown(view)) windows.removeViewImmediate(view);
    }

    /** Added to the window manager, even if not drawn yet. */
    static boolean isShown(View view) {
        return view != null && view.getParent() != null;
    }

    void openPanel() {
        if (panelOpen) return;
        if (panel == null) panel = new Panel(this, this);
        Point screen = screen();
        boolean wide = screen.x > screen.y;
        int width = Math.min(dp(wide ? 580 : 316), screen.x - dp(24));
        int height = Math.min(dp(wide ? 330 : 546), screen.y - dp(wide ? 24 : 72));
        LayoutParams p = params(width, height, LayoutParams.FLAG_NOT_TOUCH_MODAL | LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH);
        p.x = (screen.x - width) / 2;
        p.y = (screen.y - height) / (wide ? 2 : 3);
        p.softInputMode = LayoutParams.SOFT_INPUT_ADJUST_NOTHING;
        if (Build.VERSION.SDK_INT >= 31 && windows.isCrossWindowBlurEnabled()) {
            p.flags |= LayoutParams.FLAG_BLUR_BEHIND;
            p.setBlurBehindRadius(dp(16));
        }
        panel.setClipToOutline(true);
        panel.setOutlineProvider(new android.view.ViewOutlineProvider() {
            @Override
            public void getOutline(View view, android.graphics.Outline outline) {
                outline.setRoundRect(0, 0, view.getWidth(), view.getHeight(), dp(28));
            }
        });
        panelOpen = true;
        windows.addView(panel, p);
        panel.web.onResume();
        // Grow out of the round button.
        panel.setPivotX(bubble.centerX() - p.x);
        panel.setPivotY(bubble.centerY() - p.y);
        panel.setScaleX(.15f);
        panel.setScaleY(.15f);
        panel.setAlpha(0);
        panel.animate().scaleX(1).scaleY(1).alpha(1).setDuration(240)
                .setInterpolator(new android.view.animation.DecelerateInterpolator(2)).withEndAction(null);
        hide(bubble);
        showTargets();
    }

    /** Shrinks the panel to the round button. */
    void closePanel() {
        if (panelOpen) {
            panelOpen = false;
            panel.animate().cancel();
            panel.web.onPause();
            windows.removeViewImmediate(panel);
        }
        bubble.show();
        update();
    }

    /** Until the app is opened again from its icon. */
    void hideAll() {
        if (recorder != null) stopRecording();
        if (engine != null) engine.stop();
        if (panelOpen) {
            panelOpen = false;
            windows.removeViewImmediate(panel);
        }
        hide(bubble);
        for (Target target : targets) hide(target);
    }

    void showTargets() {
        for (Target target : targets) {
            JSONObject config = Store.macro(this, target.kind);
            if (config.optBoolean("fixedOn")) {
                target.showAt(config.optInt("x"), config.optInt("y"), busy());
            } else {
                hide(target);
            }
        }
        // The round button and the panel stay above the targets.
        if (isShown(bubble)) {
            hide(bubble);
            bubble.show();
        }
    }

    void targetMoved(String kind, int x, int y) {
        try {
            JSONObject settings = Store.settings(this);
            JSONObject macro = settings.optJSONObject(kind);
            if (macro == null) return;
            macro.put("x", x).put("y", y);
            Store.saveSettings(this, settings);
            if (panel != null) panel.event("dot-moved", new JSONArray().put(kind).put(x).put(y));
        } catch (JSONException e) {
            throw new IllegalStateException(e);
        }
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        if (bubble == null) return;
        if (recorder != null) stopRecording();
        if (panelOpen) {
            closePanel();
            openPanel();
        } else if (isShown(bubble)) {
            bubble.show();
        }
    }

    private boolean busy() {
        return engine.kind != null || recorder != null;
    }

    /** After anything started or stopped. */
    private void update() {
        if (bubble == null) return;
        bubble.setBusy(busy());
        for (Target target : targets) target.setLocked(busy());
    }

    /** Stops the running macro. Returns false if there is none. */
    boolean stopMacro() {
        if (recorder != null || engine.kind == null) return false;
        engine.stop();
        return true;
    }

    void bubbleTapped() {
        if (recorder != null) {
            stopRecording();
            openPanel();
        } else {
            openPanel();
        }
    }

    // ---- Commands from the page --------------------------------------------------

    Object handle(String command, JSONObject args) throws JSONException {
        switch (command) {
            case "start":
                start(args.getString("kind"));
                return null;
            case "stop":
                engine.stop();
                return null;
            case "record":
                if (args.getBoolean("on")) startRecording();
                else stopRecording();
                return null;
            case "status":
                return status();
            case "place_dot": {
                Point screen = screen();
                boolean right = args.getString("kind").equals("right");
                // Next to the panel, not under it.
                return screen.x > screen.y
                        ? Panel.point(screen.x / 10, screen.y * (right ? 70 : 40) / 100)
                        : Panel.point(screen.x * (right ? 70 : 30) / 100, screen.y * 85 / 100);
            }
            default:
                throw new IllegalArgumentException("unknown command " + command);
        }
    }

    private void start(String kind) {
        if (recorder != null || engine.kind != null) return;
        JSONObject config = Store.macro(this, kind);
        if (kind.equals("task") && !Engine.hasSteps(config)) return;
        closePanel();
        if (kind.equals("task")) engine.task(config, 120);
        else if (kind.equals("record")) engine.play(recording, config);
        else engine.tap(kind, config, config.optInt("x"), config.optInt("y"), 120);
    }

    private JSONObject status() throws JSONException {
        JSONArray macros = new JSONArray();
        for (String kind : new String[] {"left", "right", "key", "record", "task"}) {
            boolean active = kind.equals(engine.kind);
            macros.put(new JSONObject().put("running", active).put("count", kind.equals(engine.last) ? engine.count : 0));
        }
        return new JSONObject().put("macros", macros).put("recording", recorder != null)
                .put("length", recording.length).put("presses", recording.touches())
                .put("taskStep", engine.taskStep)
                .put("taskError", engine.taskError == null ? JSONObject.NULL : engine.taskError);
    }

    // ---- Recording -----------------------------------------------------------------

    private void startRecording() {
        engine.stop();
        recorder = new Recorder();
        windows.addView(recorder, recorder.layout);
        closePanel(); // also puts the round button above the recorder
    }

    private void stopRecording() {
        Recorder done = recorder;
        recorder = null;
        windows.removeViewImmediate(done);
        engine.stop();
        Recording result = done.finish();
        // An empty recording is a mistake; keep the last one.
        if (!result.gestures.isEmpty()) {
            recording = result;
            Store.saveRecording(this, result);
        }
        update();
    }

    /**
     * Covers the screen to see the touches, and repeats every gesture for the app below as
     * soon as the fingers are up.
     */
    private final class Recorder extends View {
        /** MotionEvent.FLAG_IS_ACCESSIBILITY_EVENT, which is not public. */
        private static final int FROM_ACCESSIBILITY = 0x800;
        private final Recording result = new Recording();
        private final long start = SystemClock.uptimeMillis();
        /** Time spent on repeating gestures, which is not part of the recording. */
        private long repeating;
        private Recording.Gesture gesture;
        private long gestureStart;
        private final Recording.Stroke[] fingers = new Recording.Stroke[32];
        final LayoutParams layout = params(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT, LayoutParams.FLAG_NOT_FOCUSABLE);

        Recorder() {
            super(MacroService.this);
            android.graphics.drawable.GradientDrawable frame = new android.graphics.drawable.GradientDrawable();
            frame.setStroke(dp(3), 0xCCFF3B30);
            setBackground(frame);
        }

        Recording finish() {
            result.length = Math.max(1, SystemClock.uptimeMillis() - start - repeating);
            return result;
        }

        @Override
        @android.annotation.SuppressLint("ClickableViewAccessibility")
        public boolean onTouchEvent(MotionEvent event) {
            // A repeated gesture that arrived before touches were let through.
            if ((event.getFlags() & FROM_ACCESSIBILITY) != 0) return true;
            int index = event.getActionIndex(), id = event.getPointerId(index);
            switch (event.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    gesture = new Recording.Gesture();
                    gestureStart = event.getEventTime();
                    gesture.at = Math.max(0, gestureStart - start - repeating);
                    // fall through
                case MotionEvent.ACTION_POINTER_DOWN:
                    if (gesture == null) return true;
                    fingers[id] = new Recording.Stroke();
                    gesture.strokes.add(fingers[id]);
                    add(event, index);
                    return true;
                case MotionEvent.ACTION_MOVE:
                    for (int i = 0; i < event.getPointerCount(); i++) add(event, i);
                    return true;
                case MotionEvent.ACTION_POINTER_UP:
                    add(event, index);
                    fingers[id] = null;
                    return true;
                case MotionEvent.ACTION_UP:
                    add(event, index);
                    fingers[id] = null;
                    if (gesture != null) repeat();
                    return true;
                default:
                    gesture = null;
                    java.util.Arrays.fill(fingers, null);
                    return true;
            }
        }

        private void add(MotionEvent event, int index) {
            Recording.Stroke stroke = fingers[event.getPointerId(index)];
            if (stroke == null) return;
            // The window starts at the corner of the screen, so these are screen positions.
            stroke.add(event.getEventTime() - gestureStart, event.getX(index), event.getY(index));
        }

        private void repeat() {
            Recording.Gesture finished = gesture;
            gesture = null;
            result.gestures.add(finished);
            long from = SystemClock.uptimeMillis();
            setTouchable(false);
            // The system needs a moment to let touches through.
            postDelayed(() -> {
                if (recorder != this) return;
                engine.echo(finished, () -> {
                    if (recorder != this) return;
                    setTouchable(true);
                    repeating += SystemClock.uptimeMillis() - from;
                });
            }, 100);
        }

        private void setTouchable(boolean on) {
            layout.flags = on ? layout.flags & ~LayoutParams.FLAG_NOT_TOUCHABLE : layout.flags | LayoutParams.FLAG_NOT_TOUCHABLE;
            windows.updateViewLayout(this, layout);
        }
    }
}
