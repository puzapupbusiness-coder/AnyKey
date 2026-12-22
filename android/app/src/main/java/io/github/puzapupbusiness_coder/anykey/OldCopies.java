package io.github.puzapupbusiness_coder.anykey;

import android.app.Activity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.widget.Toast;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Deletes downloaded files of older versions. An update replaces the installed app by itself,
 * and Android shows an app only the files that the user picks.
 */
public class OldCopies extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) return;
        Uri downloads = DocumentsContract.buildDocumentUri("com.android.providers.downloads.documents", "downloads");
        try {
            startActivityForResult(new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("application/vnd.android.package-archive")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                    .putExtra(DocumentsContract.EXTRA_INITIAL_URI, downloads), 1);
        } catch (android.content.ActivityNotFoundException e) {
            finish();
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result == RESULT_OK && data != null) {
            List<Uri> files = new ArrayList<>();
            ClipData several = data.getClipData();
            for (int i = 0; several != null && i < several.getItemCount(); i++) files.add(several.getItemAt(i).getUri());
            if (files.isEmpty() && data.getData() != null) files.add(data.getData());
            int deleted = 0;
            for (Uri file : files) if (delete(file)) deleted++;
            Toast.makeText(this, (deleted == files.size() ? "✓ " : "✗ ") + deleted + " / " + files.size(), Toast.LENGTH_LONG).show();
        }
        finish();
    }

    /** Only files of this app, even if the user picks something else. */
    private boolean delete(Uri file) {
        try (Cursor cursor = getContentResolver().query(file, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (cursor == null || !cursor.moveToFirst()) return false;
            String name = cursor.getString(0).toLowerCase(Locale.ROOT);
            return name.startsWith("anykey-") && name.endsWith(".apk")
                    && DocumentsContract.deleteDocument(getContentResolver(), file);
        } catch (Exception e) {
            android.util.Log.w("AnyKey", "could not delete", e);
            return false;
        }
    }
}
