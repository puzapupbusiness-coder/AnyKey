package io.github.puzapupbusiness_coder.anykey;

import android.app.Activity;
import android.os.Bundle;

/** Shows the interface until Accessibility access is granted; then the round button takes over. */
public class MainActivity extends Activity {
    private Panel panel;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (MacroService.running == null) {
            panel = new Panel(this, null);
            setContentView(panel);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (MacroService.running != null) {
            MacroService.running.openPanel();
            finish();
        } else if (panel != null) {
            panel.web.onResume();
        }
    }

    @Override
    protected void onDestroy() {
        if (panel != null) panel.web.destroy();
        super.onDestroy();
    }
}
