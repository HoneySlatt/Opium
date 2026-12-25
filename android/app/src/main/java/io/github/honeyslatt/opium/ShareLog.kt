package io.github.honeyslatt.opium

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.core.content.FileProvider
import io.github.honeyslatt.opium.core.OpiumException
import io.github.honeyslatt.opium.core.saveLog
import java.io.File

/**
 * "Share log", from a long press on Opium's icon (`res/xml/shortcuts.xml`): the log as one file, in
 * Android's share sheet (ADR-0093). It shows nothing of its own and ends at once; Opium's screen, if
 * it is open, stays as it is, in a task apart.
 */
class ShareLog : Activity() {
    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        try {
            startActivity(Intent.createChooser(send(), null))
        } catch (e: OpiumException) {
            Toast.makeText(this, "There is no log to share: ${(e as? OpiumException.Failed)?.reason ?: e.message}", Toast.LENGTH_LONG).show()
        }
        finish()
    }

    /** Sends the log as it is now, in the one file that `res/xml/shared_files.xml` lets out. */
    private fun send(): Intent {
        val file = File(cacheDir, "shared/opium-log.txt").apply { parentFile?.mkdirs() }
        saveLog(file.path)
        return Intent(Intent.ACTION_SEND)
            .setType("text/plain")
            .putExtra(Intent.EXTRA_STREAM, FileProvider.getUriForFile(this, "$packageName.shared", file))
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }
}
