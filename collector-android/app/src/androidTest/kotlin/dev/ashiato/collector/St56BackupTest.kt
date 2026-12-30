// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Android の自動バックアップから、未送信・写真の台帳・送り先の設定が戻らないことを本物の framework で確かめる。 */
@RunWith(AndroidJUnit4::class)
class St56BackupTest {
    private val context: Context get() = ApplicationProvider.getApplicationContext()

    /** 未送信と写真の台帳の置き場。書き換えの途中と、脇へ退けた名前も含む。 */
    private val places = listOf(
        "${LocationService.OUTBOX_DIR}/st56-backup-test.jsonl",
        "${LocationService.OUTBOX_DIR}/records/1.jsonl",
        "$MEDIA_LEDGER_DIR/$ORIGINALS_FILE",
        "$MEDIA_LEDGER_DIR/$ORIGINALS_FILE.tmp",
        "outbox.jsonl.unreadable.1700000000000",
        "$LEGACY_COUNTERS_FILE.tmp",
    )

    @Test
    fun prepareBackup() {
        clearAppDataWithoutKillingInstrumentation()
        for (place in places) {
            File(context.filesDir, place).apply { parentFile!!.mkdirs() }.writeText("unsent-st56-record")
        }
        // 戻る側の印。これが戻らなければ、往復そのものが動いていない
        context.getSharedPreferences(MainActivity.PREFS, Context.MODE_PRIVATE).edit().putBoolean(CONTROL, true).commit()
        context.getSharedPreferences(Config.SETUP_PREFS, Context.MODE_PRIVATE).edit()
            .putString("setup", "secret-setting-for-st56-test")
            .commit()
    }

    @Test
    fun verifyRestored() {
        // Scenario: 携帯をバックアップから戻しても、未送信と写真の台帳は戻らない
        assertTrue(
            "ほかの設定はバックアップから戻る",
            context.getSharedPreferences(MainActivity.PREFS, Context.MODE_PRIVATE).getBoolean(CONTROL, false),
        )
        for (place in places) assertFalse("$place がバックアップから戻った", File(context.filesDir, place).exists())
        assertFalse(
            "設定の SharedPreferences はバックアップから戻らない",
            context.getSharedPreferences(Config.SETUP_PREFS, Context.MODE_PRIVATE).contains("setup"),
        )
    }

    private companion object {
        const val CONTROL = "st56_control"
    }

    private fun clearAppDataWithoutKillingInstrumentation() {
        context.getSharedPreferences(Config.SETUP_PREFS, Context.MODE_PRIVATE).edit().clear().commit()
        context.filesDir.listFiles().orEmpty().forEach(File::deleteRecursively)
        context.cacheDir.listFiles().orEmpty().forEach(File::deleteRecursively)
        context.noBackupFilesDir.listFiles().orEmpty().forEach(File::deleteRecursively)
    }
}
