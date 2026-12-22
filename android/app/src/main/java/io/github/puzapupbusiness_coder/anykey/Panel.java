package io.github.puzapupbusiness_coder.anykey;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.webkit.JavascriptInterface;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import java.util.concurrent.FutureTask;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** The interface: the same page as on Mac and Windows, see src/android.js. */
@SuppressLint({"ViewConstructor", "AddJavascriptInterface"})
class Panel extends FrameLayout {
    final WebView web;
    private final MacroService service;
    private final Handler main = new Handler(Looper.getMainLooper());

    Panel(Context context, MacroService service) {
        super(context);
        this.service = service;
        web = new WebView(context);
        web.setBackgroundColor(Color.TRANSPARENT);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setTextZoom(100);
        web.setVerticalScrollBarEnabled(false);
        // Only the pages inside the app may use the bridge.
        web.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, android.webkit.WebResourceRequest request) {
                return true;
            }
        });
        web.addJavascriptInterface(this, "AnyKeyNative");
        web.loadUrl("file:///android_asset/index.html");
        addView(web);
    }

    void event(String name, Object payload) {
        web.evaluateJavascript("anykeyEvent(" + JSONObject.quote(name) + "," + payload + ")", null);
    }

    /** Called by the page. Answers with JSON; an object with "error" is an exception there. */
    @JavascriptInterface
    public String call(String command, String json) {
        FutureTask<Object> task = new FutureTask<>(() -> handle(command, new JSONObject(json)));
        main.post(task);
        try {
            Object result = task.get();
            return result == null ? "null" : result.toString();
        } catch (Exception e) {
            Throwable cause = e.getCause() == null ? e : e.getCause();
            return "{\"error\":" + JSONObject.quote(String.valueOf(cause.getMessage())) + "}";
        }
    }

    private Object handle(String command, JSONObject args) throws JSONException {
        Context context = getContext();
        switch (command) {
            case "platform":
                return new JSONObject().put("service", service != null);
            case "get_settings":
                return Store.settings(context);
            case "save_settings":
                Store.saveSettings(context, args.getJSONObject("settings"));
                if (service != null) service.showTargets();
                return null;
            case "has_permission":
                if (args.optBoolean("ask") && MacroService.running == null) askForAccess(context);
                return MacroService.running != null;
            case "minimize":
                if (service != null) service.closePanel();
                else ((Activity) context).moveTaskToBack(true);
                return null;
            case "close":
                if (service != null) service.hideAll();
                else ((Activity) context).finish();
                return null;
            case "update_info":
                return Updates.info();
            case "update_check":
                Updates.check(context, args.optBoolean("download"));
                return null;
            case "find_old_copies":
                context.startActivity(new Intent(context, OldCopies.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                if (service != null) service.closePanel();
                return null;
            case "update_install":
                Updates.install(context);
                return null;
            default:
                return service == null ? Store.idleStatus(context) : service.handle(command, args);
        }
    }

    private static void askForAccess(Context context) {
        String name = new ComponentName(context, MacroService.class).flattenToString();
        android.os.Bundle highlight = new android.os.Bundle();
        highlight.putString(":settings:fragment_args_key", name);
        context.startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                .putExtra(":settings:fragment_args_key", name)
                .putExtra(":settings:show_fragment_args", highlight));
    }

    static JSONArray point(int x, int y) {
        return new JSONArray().put(x).put(y);
    }
}
