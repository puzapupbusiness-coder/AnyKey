package io.github.puzapupbusiness_coder.anykey;

import android.accessibilityservice.AccessibilityService;
import android.content.ActivityNotFoundException;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction;
import java.text.Normalizer;
import java.util.Locale;

/** What tasks do besides touches: opening apps and typing. */
final class Device {
    private Device() {}

    /** Opens a web address or an app by its name on the home screen. */
    static boolean open(Context context, String target) {
        Intent intent = target.matches("(?i)https?://\\S+")
                ? new Intent(Intent.ACTION_VIEW, Uri.parse(target).normalizeScheme())
                : launcher(context.getPackageManager(), target);
        if (intent == null) return false;
        try {
            context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            return false;
        }
    }

    /** The app whose name fits best: the same name, then one that starts with it, then one that contains it. */
    private static Intent launcher(PackageManager packages, String name) {
        String wanted = plain(name);
        if (wanted.isEmpty()) return null;
        Intent main = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        ResolveInfo best = null;
        int bestScore = Integer.MAX_VALUE;
        for (ResolveInfo app : packages.queryIntentActivities(main, 0)) {
            String label = plain(app.loadLabel(packages).toString());
            int at = label.indexOf(wanted);
            if (at < 0) continue;
            int score = (at == 0 ? 0 : 1000) + label.length() - wanted.length();
            if (score < bestScore) {
                bestScore = score;
                best = app;
            }
        }
        if (best == null) return null;
        return main.setComponent(new ComponentName(best.activityInfo.packageName, best.activityInfo.name));
    }

    /** Without case, accents, spaces and the difference between i and ı. */
    private static String plain(String name) {
        String lower = name.toLowerCase(Locale.ROOT).replace('ı', 'i');
        return Normalizer.normalize(lower, Normalizer.Form.NFD).replaceAll("[\\p{Mn}\\s]", "");
    }

    /** Adds text to the field that has the cursor. Returns false while there is no such field. */
    static boolean type(AccessibilityService service, String text) {
        AccessibilityNodeInfo field = field(service);
        if (field == null || !field.isEditable()) return false;
        CharSequence before = field.getText();
        // The hint is no text, and a password can only be read as dots.
        if (before == null || field.isShowingHintText() || field.isPassword()) before = "";
        Bundle arguments = new Bundle();
        arguments.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, before + text);
        return field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments);
    }

    /** Presses the search, send or new line key of the on-screen keyboard. */
    static boolean enter(AccessibilityService service) {
        if (Build.VERSION.SDK_INT < 30) return true; // not possible there
        AccessibilityNodeInfo field = field(service);
        return field != null && field.performAction(AccessibilityAction.ACTION_IME_ENTER.getId());
    }

    private static AccessibilityNodeInfo field(AccessibilityService service) {
        // The service listens to no events, so what Android remembers may be old.
        if (Build.VERSION.SDK_INT >= 33) service.clearCache();
        AccessibilityNodeInfo field = service.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
        return field != null && field.refresh() ? field : null;
    }
}
