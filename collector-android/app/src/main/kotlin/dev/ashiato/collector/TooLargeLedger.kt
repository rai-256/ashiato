// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import java.io.File
import java.io.IOException
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

/**
 * 送れない記録の台帳（CH34 / design D10）。送らない印（`Sender.tooLarge`。メモリだけ）を付けた記録の識別子・
 * 理由の種別・バイト数を、端末のファイルに書く。**起動し直しても読む** ——
 * 起動の時点の上限の見回りは送信より前に走るので、印がまだ付き直していない記録も 90 日の側で捨てないため。
 *
 * - 台帳から外すのは、記録が未送信から無くなったとき（受け付けられた・2 GB の側で捨てた）だけ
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
                Json.decodeFromString(ListSerializer(Entry.serializer()), file.readText()).forEach { entries[it.id] = it }
            } catch (e: Exception) {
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

    /** 台帳の識別子（90 日の側と知らせの数えが飛ばす集合）。写しを返す */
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
