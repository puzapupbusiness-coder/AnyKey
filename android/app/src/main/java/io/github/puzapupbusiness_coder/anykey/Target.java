package io.github.puzapupbusiness_coder.anykey;

import android.annotation.SuppressLint;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager.LayoutParams;

/** Marks where a macro taps. The user drags it to the right place. */
@SuppressLint("ViewConstructor")
class Target extends View {
    private static final int SIZE = 56;
    final String kind;
    private final MacroService service;
    private final int color;
    private final LayoutParams layout;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private float offsetX, offsetY;

    Target(MacroService service, String kind, int color) {
        super(service);
        this.service = service;
        this.kind = kind;
        this.color = color;
        int size = service.dp(SIZE);
        layout = service.params(size, size, LayoutParams.FLAG_NOT_FOCUSABLE);
    }

    void showAt(int x, int y, boolean locked) {
        layout.x = x - layout.width / 2;
        layout.y = y - layout.height / 2;
        lock(locked);
        service.show(this, layout);
    }

    /** Lets touches through while a macro runs. */
    void setLocked(boolean locked) {
        lock(locked);
        if (MacroService.isShown(this)) service.show(this, layout);
    }

    private void lock(boolean on) {
        layout.flags = on ? layout.flags | LayoutParams.FLAG_NOT_TOUCHABLE : layout.flags & ~LayoutParams.FLAG_NOT_TOUCHABLE;
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float u = getWidth() / 48f;
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0x2AFFFFFF);
        canvas.drawCircle(24 * u, 24 * u, 16 * u, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeCap(Paint.Cap.ROUND);
        for (int pass = 0; pass < 2; pass++) { // a thin dark edge, then the color
            paint.setColor(pass == 0 ? 0x40000000 : color);
            paint.setStrokeWidth((pass == 0 ? 4.4f : 3) * u);
            canvas.drawCircle(24 * u, 24 * u, 16 * u, paint);
            canvas.drawLine(24 * u, 3 * u, 24 * u, 15 * u, paint);
            canvas.drawLine(24 * u, 33 * u, 24 * u, 45 * u, paint);
            canvas.drawLine(3 * u, 24 * u, 15 * u, 24 * u, paint);
            canvas.drawLine(33 * u, 24 * u, 45 * u, 24 * u, paint);
        }
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xFFFFFFFF);
        canvas.drawCircle(24 * u, 24 * u, 3.2f * u, paint);
        paint.setColor(color);
        canvas.drawCircle(24 * u, 24 * u, 2.3f * u, paint);
    }

    @Override
    @SuppressLint("ClickableViewAccessibility")
    public boolean onTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                offsetX = layout.x - event.getRawX();
                offsetY = layout.y - event.getRawY();
                return true;
            case MotionEvent.ACTION_MOVE:
                layout.x = Math.round(event.getRawX() + offsetX);
                layout.y = Math.round(event.getRawY() + offsetY);
                service.show(this, layout);
                return true;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL:
                android.graphics.Point screen = service.screen();
                int x = Math.max(0, Math.min(screen.x - 1, layout.x + layout.width / 2));
                int y = Math.max(0, Math.min(screen.y - 1, layout.y + layout.height / 2));
                showAt(x, y, false);
                service.targetMoved(kind, x, y);
                return true;
            default:
                return true;
        }
    }
}
