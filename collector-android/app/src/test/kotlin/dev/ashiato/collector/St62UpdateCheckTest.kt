package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class St62UpdateCheckTest {
    private fun assets(version: String, extra: List<String> = emptyList()): String {
        // 公開リリースに置く 4 つの名前（tools/release/label.sh の public_names と同じ）
        val names = listOf(
            "ashiato-server-$version-build-linux-x86_64.tar.gz",
            "ashiato-server-$version-build-windows-x86_64.zip",
            "ashiato-collector-windows-$version-build-x86_64.zip",
            "ashiato-collector-$version-build.apk",
        ) + extra
        return names.joinToString(",") { """{"name":"$it"}""" }
    }

    private fun release(tag: String, assets: String) = """{"tag_name":"$tag","draft":false,"assets":[$assets]}"""

    private fun assertNoUpdate(json: String) {
        for (component in listOf("collector-android", "server", "collector-windows")) {
            val found = UpdateCheck.choose(component, "0.1.1", json)
            assertEquals(component, null, found.latest)
            assertFalse(component, found.available)
        }
    }

    @Test
    fun `ラベルを付けた公開リリースを更新に数えない`() {
        // Scenario: 今の更新の確認は、ラベルを付けた公開リリースを更新に数えない
        assertNoUpdate("[" + release("v0.2.5", assets("0.2.5")) + "," + release("v0.2.6", assets("0.2.6")) + "]")
    }

    @Test
    fun `下書きの名前の配布物は候補にならない`() {
        // Scenario: 下書きの名前の配布物は、今の更新の確認の候補にならない
        // 番号の下書きの 5 つ（tools/release/number.sh の expected_names と同じ。署名していない APK を含む）
        val unsigned = listOf("ashiato-collector-0.2.1-build-unsigned.apk")
        assertNoUpdate("[" + release("v0.2.1", assets("0.2.1", unsigned)) + "]")
    }

    @Test
    fun `同じ組で -build を外した名前なら版が見つかる`() {
        // 陽性の対照（code.md R16）。名前の形がずれてどの名前も版に読めなくなったとき、上の 2 本が緑のまま残らないようにする
        val plain = assets("0.2.6", listOf("ashiato-collector-0.2.6-build-unsigned.apk")).replace("-build", "")
        assertFalse(plain.contains("-build"))
        val json = "[" + release("v0.2.6", plain) + "]"
        for (component in listOf("collector-android", "server", "collector-windows")) {
            val found = UpdateCheck.choose(component, "0.1.1", json)
            assertEquals(component, "0.2.6", found.latest)
            assertTrue(component, found.available)
        }
    }
}
