// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Context
import android.os.StatFs
import android.os.storage.StorageManager

/**
 * 端末の空き容量の読み取り（CH33 D1）。**読めなかった読み方は null。**
 *
 * - [allocatableBytes]: OS が消せるキャッシュも空きに数える読み方（`StorageManager.getAllocatableBytes`）
 * - [availableBytes]: キャッシュを数えない読み方（`StatFs.availableBytes`）
 * - [totalBytes]: 端末の全容量（`StatFs.totalBytes`）。空きの下限を全容量に比例させる元
 */
data class SpaceReading(
    val allocatableBytes: Long?,
    val availableBytes: Long?,
    val totalBytes: Long?,
) {
    /** 空き容量 = 2 つの読み方の大きい方。片方だけ読めたらその値、両方読めなければ null（深掘り Q9） */
    val freeBytes: Long? get() = listOfNotNull(allocatableBytes, availableBytes).maxOrNull()
}

/** 空き容量の口。`FixSource` と同じく差し替えられる（単体の試験は本物の端末の空きに依らない）。 */
fun interface StorageSpace {
    fun read(): SpaceReading

    /**
     * [bytes] を書けるよう、OS に消せるキャッシュを消させる（`StorageManager.allocateBytes`）。できなくても投げない。
     * 捨てる前に呼ぶ（CH33 / D3（仮）。review/code.md R15）。偽物は何もしない
     */
    fun reserve(bytes: Long) {}
}

/** アプリの置き場（`filesDir`）のある記憶域を読む本物。読み方ごとに失敗を握って null にする。 */
class AndroidStorageSpace(private val context: Context) : StorageSpace {
    override fun read(): SpaceReading {
        val dir = context.filesDir
        val allocatable = runCatching {
            val sm = context.getSystemService(StorageManager::class.java)
            sm.getAllocatableBytes(sm.getUuidForPath(dir))
        }.getOrNull()
        val stat = runCatching { StatFs(dir.path) }.getOrNull()
        val available = stat?.let { runCatching { it.availableBytes }.getOrNull() }
        val total = stat?.let { runCatching { it.totalBytes }.getOrNull() }
        return SpaceReading(allocatable, available, total)
    }

    override fun reserve(bytes: Long) {
        runCatching {
            val sm = context.getSystemService(StorageManager::class.java)
            sm.allocateBytes(sm.getUuidForPath(context.filesDir), bytes)
        }
    }
}
