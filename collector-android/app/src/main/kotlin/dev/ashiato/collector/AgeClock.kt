// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Context
import android.os.SystemClock
import android.provider.Settings
import java.io.File
import java.io.IOException

/** 端末の 3 つの時計。**試験だけが差し替える。** */
interface DeviceClock {
    /** 壁時計（エポックからのミリ秒）。本人や網が動かしうる */
    fun wallMs(): Long

    /** 起動からの単調な経過（ミリ秒）。眠っている間も進み、起動をまたぐと 0 に戻る */
    fun monoMs(): Long

    /** 起動の回数。取れない端末では null（そのときは単調時計が戻ったことで起動を知る） */
    fun bootCount(): Int?
}

class AndroidDeviceClock(private val context: Context) : DeviceClock {
    override fun wallMs(): Long = System.currentTimeMillis()

    override fun monoMs(): Long = SystemClock.elapsedRealtime()

    override fun bootCount(): Int? =
        runCatching { Settings.Global.getInt(context.contentResolver, Settings.Global.BOOT_COUNT) }.getOrNull()
}

/**
 * **積んでからの経過**を数える時計（ST04 / 深掘り Q4 / C10 / design D2）。
 *
 * 値は「端末の保持が始まってからの、時計の飛びに影響されない経過（ミリ秒）」で、**減らない**。
 * 1 件の「積んでからの経過」は `now() - 積んだときの now()`。
 *
 * - **同じ起動のあいだは単調時計の差で進む** —— 壁時計が先へ飛んでも「サーバに届いていません」は鳴らない（C10・CH33 D5（仮））
 * - **起動をまたぐときは、止まっていた間の壁時計の差で進む**。ただし **30 日を超える空白は数えず**（30 日の値は仮。design D2）、
 *   **負（時計が戻った）なら 0**。単調時計は起動をまたいで比べられないので、長い空白は時計の飛びとして扱う
 *
 * 期限では捨てない（CH33）。空きが足りないときに捨てるのはこの時計と無関係なので、時計がどう狂っても端末の空きは守られる。
 *
 * **見回りのたびに「最後に見た 壁時計・単調時計・起動回数・経過」を小さなファイルに書く**（design D2）。
 * 書けなくても落とさない —— 前回書けた値から数えるので、経過が少なく見積もられる（捨てない側）だけ。
 */
class AgeClock(
    private val device: DeviceClock,
    private val file: File,
    private val log: (String) -> Unit,
    /** 起動をまたぐ空白を数える上限（design D2（仮））。 */
    private val maxGapMs: Long = MAX_REBOOT_GAP_MS,
) {
    /**
     * 最後に見た時計。[discardedMs] は**数えなかった前進の累計**（[MAX_REBOOT_GAP_MS] を
     * 超えた空白）—— 呼び出し側が「壁時計は進んだのにこの時計が数えなかった分」を
     * 差し引けるようにするために持つ。
     */
    private data class Seen(
        val ageMs: Long,
        val monoMs: Long,
        val wallMs: Long,
        val boot: Int?,
        val discardedMs: Long = 0,
    )

    private var last: Seen = load() ?: Seen(0, device.monoMs(), device.wallMs(), device.bootCount())
        .also { save(it) }

    /** いまの経過。**呼ぶたびに最後に見た値を進めて書く。** */
    @Synchronized
    fun now(): Long {
        val mono = device.monoMs()
        val wall = device.wallMs()
        val boot = device.bootCount()
        val sameBoot = mono >= last.monoMs && (boot == null || last.boot == null || boot == last.boot)
        // 起動をまたいで止まっていた間の壁時計の差
        val gap = wall - last.wallMs
        // **数えなかった前進**: 上限（30 日）を超える空白は丸ごと数えない（CH33 の spec「再起動をまたぐ 30 日を超える空白」）
        val discarded = if (sameBoot || gap <= maxGapMs) 0 else gap
        val advance = if (sameBoot) {
            val monoDelta = mono - last.monoMs
            // 同じ起動のあいだに壁時計と単調時計が 1 時間を超えて食い違ったら、時計の飛びを残す（件数だけ）
            if (kotlin.math.abs((wall - last.wallMs) - monoDelta) > CLOCK_JUMP_LOG_MS) {
                log(Telemetry.line("clock_jump", source = null))
            }
            monoDelta
        } else {
            // 起動をまたいだ。**止まっていた間の壁時計の差を、30 日以内なら数え、30 日を超えたら数えず、戻っていたら 0**
            if (gap in 0..maxGapMs) gap else 0
        }
        last = Seen(last.ageMs + advance, mono, wall, boot, last.discardedMs + discarded)
        save(last)
        return last.ageMs
    }

    /**
     * 壁時計は進んだのに**この時計が数えなかった前進**の累計（ST06 / tasks 3.3 /
     * 独立レビュー Important 1）。端末のファイルに残る（プロセスの立て直しで 0 に戻らない）。
     *
     * 起動をまたぐ前進は単調時計で測れないので壁時計の差から数えているが、
     * [MAX_REBOOT_GAP_MS]（30 日）を超える空白は数えない —— **60 日放置した端末では
     * 60 日ぶんがここに落ちる。** その分を差し引けば、
     * 「壁時計と経過の食い違い」から**長い放置の見かけだけ**が消え、
     * **本物の時計の飛びは残る**（跨ぎの前後で時刻が動けば、その分はここに落ちない）。
     *
     * **[now] を呼んだ後に読む**（落ちた分はそこで数えられる）。
     */
    @Synchronized
    fun discardedMs(): Long = last.discardedMs

    private fun load(): Seen? = try {
        if (!file.exists()) {
            null
        } else {
            val p = file.readText().trim().split(" ")
            Seen(
                p[0].toLong(),
                p[1].toLong(),
                p[2].toLong(),
                p.getOrNull(3)?.takeIf { it != "-" }?.toInt(),
                // ST06 より前に書かれたファイルには「数えなかった分」が無い（0 から数え直す）
                p.getOrNull(4)?.toLong() ?: 0,
            )
        }
    } catch (e: IOException) {
        log(Telemetry.line("age_clock_unreadable", source = null, error = e.javaClass.simpleName))
        null
    } catch (e: RuntimeException) {
        log(Telemetry.line("age_clock_unreadable", source = null, error = e.javaClass.simpleName))
        null
    }

    private fun save(s: Seen) {
        try {
            file.parentFile?.mkdirs()
            // **書いてから差し替える**（review R37）。途中で落ちて壊れると経過が 0 に戻り、届いていない知らせの数えが狂う
            val tmp = File(file.parentFile, "${file.name}.tmp")
            tmp.writeText("${s.ageMs} ${s.monoMs} ${s.wallMs} ${s.boot ?: "-"} ${s.discardedMs}")
            if (!tmp.renameTo(file)) throw IOException("rename")
        } catch (e: IOException) {
            log(Telemetry.line("age_clock_save_failed", source = null, error = e.javaClass.simpleName))
        }
    }

    companion object {
        const val DAY_MS: Long = 24 * 60 * 60 * 1000L

        /** 起動をまたぐ空白を数える上限（design D2（仮）。反転条件は design）。 */
        const val MAX_REBOOT_GAP_MS: Long = 30 * DAY_MS

        private const val CLOCK_JUMP_LOG_MS: Long = 60 * 60 * 1000L

        /**
         * 経過 [enqAgeMs] に積んだ記録の、経過 [nowAge] までの時間。経過のファイルを失って 0 から数え直すと、
         * 数え直す前に積んだ記録はいまより後に見える。そのときは数え直した時（経過 0）に積んだものとして数える
         * （review/code.md R24・R31。届いていない時間・受け取らない記録の件数・常駐の通知の日数で同じ式を使う）
         */
        fun sinceEnqueued(nowAge: Long, enqAgeMs: Long): Long = nowAge - (enqAgeMs.takeIf { it <= nowAge } ?: 0L)
    }
}
