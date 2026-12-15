// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

/** 空き容量の口の偽物（CH33 D1）。**本物の端末の空きに依らない。** 読めない読み方は null を渡す。 */
class FakeSpace(
    var allocatable: Long?,
    var available: Long?,
    var total: Long?,
) : StorageSpace {
    var reads = 0

    override fun read(): SpaceReading {
        reads++
        return SpaceReading(allocatable, available, total)
    }

    companion object {
        /** 空きの下限が [floor] バイトになる全容量で、空き容量が [free] の端末（2 つの読み方は同じ値）。 */
        fun withFloor(floor: Long, free: Long): FakeSpace =
            FakeSpace(free, free, totalForFloor(floor))

        /** 既定の比率（0.02）で下限が [floor] になる全容量 */
        fun totalForFloor(floor: Long): Long = Math.round(floor / RetentionPolicy.DEFAULT.lowSpaceRatio)
    }
}

/** いまの未送信が [live] バイトのとき、保持の処理が残りを [keep] バイト以下まで捨てる空き（不足分 = live − keep）。 */
fun spaceToDropDownTo(live: Long, keep: Long): FakeSpace {
    val floor = live + 1_000
    return FakeSpace.withFloor(floor = floor, free = floor - (live - keep))
}

/** いまの未送信 [live] バイトを全部捨てさせる空き */
fun spaceToDropAll(live: Long): FakeSpace = spaceToDropDownTo(live, 0)
