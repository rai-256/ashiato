package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class St62UpdateCheckTest {
    private fun assets(version: String, extra: List<String> = emptyList()): String =
        (
            listOf(
                "ashiato-server-$version-build-windows-x86_64.zip",
                "ashiato-collector-windows-$version-build-x86_64.zip",
                "ashiato-collector-$version-build.apk",
                "ashiato-setup-$version-build-windows-x86_64.exe",
            ) + extra
        ).joinToString(",") { """{"name":"$it"}""" }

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
        assertNoUpdate("[" + release("v0.2.1", assets("0.2.1", listOf("ashiato-collector-dev-0.2.1-build.apk"))) + "]")
    }
}
