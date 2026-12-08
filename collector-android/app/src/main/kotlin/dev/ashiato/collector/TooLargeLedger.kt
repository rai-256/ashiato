// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import java.io.File
import java.io.IOException

/**
 * 送れない記録の台帳（CH34 / design D10）。送らない印（`Sender.tooLarge`。メモリだけ）を付けた記録の識別子・
 * 理由の種別・バイト数を、端末のファイルに書く。**起動し直しても読む** ——
 * 起動の時点の見回りは送信より前に走るので、印がまだ付き直していない記録も日数と知らせの数えから外すため
 * （CH33 の後は期限では捨てない。空きが足りないときはほかと同じに古い順に捨てる）。
 *
 * - 台帳から外すのは、記録が未送信から無くなったとき（受け付けられた・空きが足りずに捨てた）だけ。
 *   ほかの経路で無くなった記録（読めない行を退避した・書く前に落ちた）は、起動の時点の見直し（[releaseMissing]）で外す
 * - 書けない・読めないときはログに種別だけ残し、メモリの写しで続ける（次に書けたときに書く）
 * - ログにも台帳にも記録の中身は載せない
 */
class TooLargeLedger(
    private val file: File,
    private val log: (String) -> Unit = {},
) {
    @Serializable
    data class Entry(val id: String, val reason: String, val bytes: Int)

    private val entries = LinkedHashMap<String, Entry>()

    /** メモリの写しがファイルより新しい（書けなかった） */
    private var dirty = false

    init {
        if (file.exists()) {
            try {
                Json.decodeFromString(
                    ListSerializer(Entry.serializer()),
                    file.readText()
                ).forEach { entries[it.id] = it }
            } catch (e: IOException) {
                log(Telemetry.line("too_large_ledger_unreadable", source = null, error = e.javaClass.simpleName))
            } catch (e: IllegalArgumentException) {
                // 壊れた JSON（SerializationException は IllegalArgumentException の子）
                log(Telemetry.line("too_large_ledger_unreadable", source = null, error = e.javaClass.simpleName))
            }
        }
    }

    /** 台帳に載せる。すでに載っていれば何も変えない。新しく載せたら true */
    @Synchronized
    fun hold(id: String, reason: String, bytes: Int): Boolean {
        val added = entries.putIfAbsent(id, Entry(id, reason, bytes)) == null
        if (added || dirty) persist()
        return added
    }

    /** 未送信から無くなった記録を台帳から外す */
    @Synchronized
    fun release(ids: Collection<String>) {
        var changed = false
        for (id in ids) if (entries.remove(id) != null) changed = true
        if (changed || dirty) persist()
    }

    /**
     * もう未送信に無い識別子を台帳から外す（起動の時点に 1 度。CH34 review/code.md R14）。
     * 外れないと常駐の通知の「送れない大きな記録 N 件」が下がらず、利用者が直す手段も無い。
     * `present` は台帳の識別子のうち未送信に残るもの。**読み切れなかった（null）ときは何も外さない**
     * （外すと、残っている記録が日数と知らせに数えられる）。外した件数を返す。
     */
    fun releaseMissing(present: (Set<String>) -> Set<String>?): Int {
        val held = ids()
        val still = if (held.isEmpty()) held else present(held)
        if (still == null) {
            log(Telemetry.line("too_large_ledger_reconcile_skipped", source = null))
            return 0
        }
        val gone = held - still
        if (gone.isNotEmpty()) {
            release(gone)
            log(Telemetry.line("too_large_ledger_released_missing", source = null, count = gone.size))
        }
        return gone.size
    }

    /** 台帳の識別子（日数と知らせの数えが飛ばす集合）。写しを返す */
    @Synchronized
    fun ids(): Set<String> = LinkedHashSet(entries.keys)

    @Synchronized
    fun count(): Int = entries.size

    private fun persist() {
        try {
            file.parentFile?.mkdirs()
            val tmp = File(file.path + ".tmp")
            tmp.writeText(Json.encodeToString(ListSerializer(Entry.serializer()), entries.values.toList()))
            if (!tmp.renameTo(file)) throw IOException("rename")
            dirty = false
        } catch (e: IOException) {
            dirty = true
            log(Telemetry.line("too_large_ledger_write_failed", source = null, error = e.javaClass.simpleName))
        }
    }
}
