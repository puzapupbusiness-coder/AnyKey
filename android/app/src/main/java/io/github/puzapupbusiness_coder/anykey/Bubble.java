package io.github.puzapupbusiness_coder.anykey;

import android.animation.ValueAnimator;
import android.annotation.SuppressLint;
import android.content.SharedPreferences;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Point;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.drawable.Drawable;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.WindowManager.LayoutParams;

/** The round button. Drag it anywhere; it rests at the nearest side of the screen. */
@SuppressLint("ViewConstructor")
class Bubble extends View {
    private static final int SIZE = 52;
    private final MacroService service;
    private final SharedPreferences store;
    private final LayoutParams layout;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Drawable icon;
    private boolean busy;
    private float downX, downY, startX, startY;
    private boolean dragging;
    /** This touch already stopped a macro. */
    private boolean used;

    Bubble(MacroService service) {
        super(service);
        this.service = service;
        store = service.getSharedPreferences("bubble", 0);
        icon = service.getDrawable(R.drawable.icon_foreground);
        int size = service.dp(SIZE);
        layout = service.params(size, size, LayoutParams.FLAG_NOT_FOCUSABLE);
        setContentDescription("AnyKey");
        place();
    }

    /** The side and height are kept, also when the screen turns. */
    private void place() {
        Point screen = service.screen();
        layout.x = store.getBoolean("left", false) ? service.dp(6) : screen.x - layout.width - service.dp(6);
        layout.y = Math.round(store.getFloat("height", .4f) * (screen.y - layout.height));
    }

    int centerX() {
        return layout.x + layout.width / 2;
    }

    int centerY() {
        return layout.y + layout.height / 2;
    }

    void show() {
        place();
        service.show(this, layout);
    }

    void setBusy(boolean busy) {
        this.busy = busy;
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float size = getWidth(), edge = service.dp(2), middle = size / 2;
        paint.setStyle(Paint.Style.FILL);
        paint.setShader(new LinearGradient(0, 0, 0, size, busy ? 0xF2FF6259 : 0xE6FFFFFF, busy ? 0xF2E0352B : 0xD9DCE3EE, Shader.TileMode.CLAMP));
        paint.setShadowLayer(edge, 0, edge / 2, 0x55000000);
        canvas.drawCircle(middle, middle, middle - edge * 1.5f, paint);
        paint.setShader(null);
        paint.clearShadowLayer();
        if (busy) {
            float half = size * .13f;
            paint.setColor(0xFFFFFFFF);
            canvas.drawRoundRect(new RectF(middle - half, middle - half, middle + half, middle + half), edge, edge, paint);
        } else {
            icon.setBounds(0, 0, getWidth(), getHeight());
            icon.draw(canvas);
        }
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(edge / 2);
        paint.setColor(0xB3FFFFFF);
        canvas.drawCircle(middle, middle, middle - edge * 1.7f, paint);
    }

    @Override
    @SuppressLint("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        float x = event.getRawX(), y = event.getRawY();
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                downX = x;
                downY = y;
                startX = layout.x;
                startY = layout.y;
                dragging = false;
                // Not only at the end of the touch: the next gesture of the macro would cancel it.
                used = service.stopMacro();
                return true;
            case MotionEvent.ACTION_MOVE:
                dragging |= Math.hypot(x - downX, y - downY) > ViewConfiguration.get(service).getScaledTouchSlop();
                if (dragging) {
                    layout.x = Math.round(startX + x - downX);
                    layout.y = Math.round(startY + y - downY);
                    service.show(this, layout);
                }
                return true;
            case MotionEvent.ACTION_UP:
                if (dragging) rest();
                else if (!used) service.bubbleTapped();
                return true;
            default:
                return true;
        }
    }

    private void rest() {
        Point screen = service.screen();
        boolean left = centerX() < screen.x / 2;
        float height = Math.max(0, Math.min(1, layout.y / (float) (screen.y - layout.height)));
        store.edit().putBoolean("left", left).putFloat("height", height).apply();
        int fromX = layout.x, fromY = layout.y;
        place();
        int toX = layout.x, toY = layout.y;
        ValueAnimator move = ValueAnimator.ofFloat(0, 1).setDuration(180);
        move.addUpdateListener(a -> {
            if (!MacroService.isShown(this)) return;
            layout.x = Math.round(fromX + (toX - fromX) * a.getAnimatedFraction());
            layout.y = Math.round(fromY + (toY - fromY) * a.getAnimatedFraction());
            service.show(this, layout);
        });
        move.start();
    }
}
