// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import javax.xml.parsers.DocumentBuilderFactory

class St56BackupRulesTest {
    /** 外す規則 1 つ。`path` が `.` ならその領域の全部、フォルダならその中も外れる（framework の読み方と同じ）。 */
    private data class Exclude(val domain: String, val path: String) {
        fun covers(domain: String, path: String) = this.domain == domain &&
            (this.path == "." || path == this.path || path.startsWith("${this.path}/"))
    }

    /** 規則の 3 つの節（Android 11 以前・クラウド・端末の移し替え）。注釈の中の行は読まない。 */
    private val sections: Map<String, List<Exclude>> = listOf(
        "health_full_backup_content.xml" to "full-backup-content",
        "health_data_extraction_rules.xml" to "cloud-backup",
        "health_data_extraction_rules.xml" to "device-transfer",
    ).associate { (file, tag) ->
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/xml", file))
        val found = doc.getElementsByTagName(tag)
        assertEquals("$file の $tag", 1, found.length)
        val rows = (found.item(0) as Element).getElementsByTagName("exclude")
        tag to (0 until rows.length).map { i ->
            (rows.item(i) as Element).let { Exclude(it.getAttribute("domain"), it.getAttribute("path")) }
        }
    }

    private fun assertExcluded(domain: String, path: String) = sections.forEach { (section, rules) ->
        assertTrue("$section で $domain の $path を外していない", rules.any { it.covers(domain, path) })
    }

    @Test
    fun backupRulesExcludeCollectorSetupFromCloudAndDeviceTransfer() {
        // Scenario: 両方のバックアップの規則が設定のファイルを外している
        for (prefs in listOf(Config.SETUP_PREFS, HEALTH_PREFS, UpdateCheck.PREFS)) {
            assertExcluded("sharedpref", "$prefs.xml")
        }
    }

    @Test
    fun backupRulesExcludeUnsentRecordsAndMediaLedger() {
        // Scenario: 両方のバックアップの規則が未送信と写真の台帳を外している
        val dir = File("x")
        val inOutbox = listOf("records/1.jsonl", "drops-open.json", "unreadable.jsonl", "salvaged/a", "last-delivered")
        val inMedia = listOf("ledger-external_primary.jsonl", "cursor.json", ORIGINALS_FILE)
        val roots = listOf(
            "outbox.jsonl",
            "heartbeat.jsonl",
            LEGACY_COUNTERS_FILE,
            usageWindowFile(dir, APP_USAGE_LOGICAL_SOURCE).name,
            usageRollupProgressFile(dir, APP_USAGE_ROLLUP_LOGICAL_SOURCE).name,
            usageRollupSeenFile(dir, APP_USAGE_ROLLUP_LOGICAL_SOURCE).name,
        )
        val places = inOutbox.map { "${LocationService.OUTBOX_DIR}/$it" } +
            inMedia.map { "$MEDIA_LEDGER_DIR/$it" } + roots
        // 書き換えの途中の名前と、読めなくて脇へ退けた名前も外れる
        for (place in places) for (suffix in listOf("", ".tmp", ".unreadable-pending", ".unreadable.1700000000000")) {
            assertExcluded("file", place + suffix)
        }
    }

    /** 置き場を足した・名前を変えた時に落ちる。バックアップに入れてよい物かを決めてから、下の表に書く。 */
    @Test
    fun everyStorePlaceInTheCodeIsKnownToTheRules() {
        // Scenario: バックアップの規則が知らない置き場をコードが使うと、検査が落ちる
        val code = File("src/main/kotlin").walkTopDown().filter { it.extension == "kt" }
            .associate { it.name to it.readText() }
        val outside = Regex(
            "getDatabasePath|openOrCreateDatabase|SQLiteOpenHelper|\\bgetDir\\(|" +
                "[eE]xternalFilesDir|[eE]xternalCacheDir|[eE]xternalMediaDirs|" +
                "createDeviceProtectedStorageContext|\\bdataDir\\b|[dD]ataStore\\(|\\bobbDir",
        )
        for ((name, text) in code) {
            assertEquals("$name が、規則の見ていない領域に置いている", null, outside.find(text)?.value)
        }
        val used = code.flatMap { (name, text) ->
            Regex("getSharedPreferences\\(\\s*([^,]+?)\\s*,").findAll(text).map { "$name ${it.groupValues[1]}" }
        }.toSet()
        assertEquals((EXCLUDED_PREFS + KEPT_PREFS).toSortedSet().toList(), used.sorted())
        // 外す側は、規則の名前と一致する（上の試験）。残す側は、間違って外していない
        val names = listOf(Config.SETUP_PREFS, HEALTH_PREFS, UpdateCheck.PREFS).map { "$it.xml" }.sorted()
        for ((section, rules) in sections) {
            assertEquals(section, names, rules.filter { it.domain == "sharedpref" }.map { it.path }.sorted())
        }
    }

    private companion object {
        /** 外す設定（`ファイル 渡している名前`） */
        val EXCLUDED_PREFS = setOf(
            "Config.kt SETUP_PREFS",
            "FeelingReminderReceiver.kt Config.SETUP_PREFS",
            "LocationService.kt Config.SETUP_PREFS",
            "LocationService.kt HEALTH_PREFS",
            "MainActivity.kt Config.SETUP_PREFS",
            "MainActivity.kt HEALTH_PREFS",
            "MainActivity.kt UpdateCheck.PREFS",
            "SetupActivity.kt Config.SETUP_PREFS",
            "SetupActivity.kt UpdateCheck.PREFS",
            "SetupNotifier.kt Config.SETUP_PREFS",
            "SetupStore.kt Config.SETUP_PREFS",
            "UpdateCheck.kt UpdateCheck.PREFS",
        )

        /** 残す設定。端末の識別子と、知らせを出したか・画面を見せたかの覚えだけで、記録も止めた時間も持たない */
        val KEPT_PREFS = setOf(
            "AndroidIdStore.kt \"ashiato\"",
            "FeelingReminderReceiver.kt FILE",
            "LocationService.kt ContractWaitStore.PREFS",
            "LocationService.kt OutageNotice.PREFS",
            "LocationService.kt ServerAlertNotice.PREFS",
            "LocationService.kt StorageNotice.PREFS",
            "LocationService.kt UnsavedVideoNotice.PREFS",
            "MainActivity.kt ContractWaitStore.PREFS",
            "MainActivity.kt PREFS",
            "PauseNotifier.kt PREFS",
            "UpdateInstall.kt FAILURE_PREFS",
            "UpdateInstall.kt START_PREFS",
        )
    }
}
