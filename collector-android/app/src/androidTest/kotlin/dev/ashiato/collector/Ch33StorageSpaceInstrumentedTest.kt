// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Context
import android.os.StatFs
import android.os.storage.StorageManager
import android.util.Log
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * CH33 D1・D2（仮）: 空き容量の 2 つの読み方を、端末の上で実測する（印なし。測るだけの試験）。
 * 値は試験の端末のもので、本人の値ではない。`Log.i`（タグ Ch33Storage）に MB で出す。
 */
@RunWith(AndroidJUnit4::class)
class Ch33StorageSpaceInstrumentedTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private val mb = 1024L * 1024L

    private data class Reading(val allocatable: Long, val available: Long, val total: Long)

    private fun read(): Reading {
        val sm = context.getSystemService(StorageManager::class.java)
        val uuid = sm.getUuidForPath(context.filesDir)
        val stat = StatFs(context.filesDir.path)
        return Reading(sm.getAllocatableBytes(uuid), stat.availableBytes, stat.totalBytes)
    }

    private fun log(label: String, r: Reading) {
        Log.i(
            TAG,
            "$label allocatableMB=${r.allocatable / mb} availableMB=${r.available / mb} totalMB=${r.total / mb} " +
                "allocatableSmaller=${r.allocatable < r.available}",
        )
    }

    private fun write(file: File, megabytes: Int) {
        val chunk = ByteArray(mb.toInt()) { (it * 31 + 7).toByte() }
        file.outputStream().use { out ->
            repeat(megabytes) { out.write(chunk) }
            out.fd.sync()
        }
    }

    @Test
    fun record_how_free_space_reads_after_cache_and_files_writes() {
        val cacheFile = File(context.cacheDir, "ch33-cache-probe.bin")
        val filesFile = File(context.filesDir, "ch33-files-probe.bin")
        try {
            val base = read()
            log("base", base)

            write(cacheFile, 200)
            val afterCache = read()
            log("afterCache200", afterCache)
            Log.i(
                TAG,
                "cacheWrite allocatableSmallerBefore=${base.allocatable < base.available} " +
                    "allocatableSmallerAfter=${afterCache.allocatable < afterCache.available}",
            )

            write(filesFile, 500)
            val afterFiles = read()
            log("afterFiles500", afterFiles)

            assertTrue("allocatable should drop >= 400MB", afterCache.allocatable - afterFiles.allocatable >= 400 * mb)
            assertTrue("available should drop >= 400MB", afterCache.available - afterFiles.available >= 400 * mb)
        } finally {
            cacheFile.delete()
            filesFile.delete()
        }
    }

    private companion object {
        const val TAG = "Ch33Storage"
    }
}
