// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import java.io.ByteArrayOutputStream
import java.util.Properties
import org.gradle.process.ExecOperations
import javax.inject.Inject
import javax.xml.parsers.DocumentBuilderFactory
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.artifacts.dsl.LockMode

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("io.gitlab.arturbosch.detekt")
}

dependencyLocking {
    lockAllConfigurations()
    lockMode.set(LockMode.STRICT)
}

// 資格情報は gradle の property が先で、無ければ追跡されない collector-android/local.properties から読む
// （tools/record-env.sh が書く。追跡される gradle.properties には書かない）。
val localProps = Properties().apply {
    rootProject.file("local.properties").takeIf { it.isFile }?.reader(Charsets.UTF_8)?.use { load(it) }
}
fun credential(name: String): String =
    (project.findProperty(name) as String?) ?: localProps.getProperty(name, "")

private data class ParsedBuildVersion(val major: Long, val minor: Long, val patch: Long, val suffix: String?) {
    val numbers get() = "$major.$minor.$patch"
}

private fun parseBuildVersion(value: String): ParsedBuildVersion {
    val match = Regex("^(\\d+)\\.(\\d+)\\.(\\d+)(-(?:beta\\.[1-9]|beta\\.[1-8]\\d|beta\\.9[0-8]|dev\\.\\d{8}))?$").matchEntire(value)
        ?: throw GradleException("版番号の形が違う: $value")
    fun number(i: Int) = match.groupValues[i].toLongOrNull() ?: throw GradleException("版番号の数字が大きすぎる: $value")
    return ParsedBuildVersion(number(1), number(2), number(3), match.groupValues[4].ifEmpty { null })
}

// D3: 左×10,000,000 + 真ん中×10,000 + 右。後ろの -beta・-dev は値に入れない。上限（左 209・真ん中 999・右 9,999）を超えれば落とす
private fun versionCodeFor(value: String): Int {
    val parsed = parseBuildVersion(value)
    if (parsed.major > 209) throw GradleException("左の数字が上限 209 を超えた: ${parsed.major}")
    if (parsed.minor > 999) throw GradleException("真ん中の数字が上限 999 を超えた: ${parsed.minor}")
    if (parsed.patch > 9999) throw GradleException("右の数字が上限 9999 を超えた: ${parsed.patch}")
    return (parsed.major * 10_000_000 + parsed.minor * 10_000 + parsed.patch).toInt()
}

private fun sourceVersionFrom(cargoToml: String): String =
    Regex("(?ms)^\\[workspace\\.package\\].*?^version\\s*=\\s*\"([^\"]+)\"").find(cargoToml)?.groupValues?.get(1)
        ?: throw GradleException("Cargo.toml の [workspace.package] version が無い")

private fun majorFrom(majorFile: String): Long {
    val value = majorFile.trim()
    if (!Regex("^\\d+$").matches(value)) throw GradleException("tools/release/MAJOR が数字 1 つでない: \"$value\"")
    // 先頭の 0 を除いて 19 桁以上は断る（bash・Rust・画面と同じ桁。code.md R33）
    if (value.trimStart('0').length > 18) throw GradleException("tools/release/MAJOR の数字が大きすぎる: $value")
    return value.toLongOrNull() ?: throw GradleException("tools/release/MAJOR の数字が大きすぎる: $value")
}

// D9: 渡した版の 3 つの数字が出所の版と同じなら「番号を持たない版」、左が MAJOR の値で <左>.<真ん中> が 0.0 でなければ「番号」。
// bash（version.sh）・Rust（build-stamp）・TypeScript（build-stamp.ts）と同じ規則で、同じ表（version-check-table.tsv）が固定する
private fun checkBuildVersion(source: String, given: String, major: Long): String {
    val context = "左の数字のファイル $major、出所 $source、渡した版番号 $given"
    // 形の誤り・上限の誤りの文にも出所と MAJOR を含める（Rust・TS と同じ。code.md R20）
    fun <T> withContext(block: () -> T): T = try { block() } catch (e: GradleException) { throw GradleException("${e.message}: $context", e) }
    val sourceParsed = withContext { parseBuildVersion(source) }
    if (sourceParsed.suffix != null || sourceParsed.major != 0L || sourceParsed.minor != 0L || sourceParsed.patch < 1) {
        throw GradleException("版番号の出所が 0.0.<N>（N は 1 以上）の形でない: $context")
    }
    val givenParsed = withContext { parseBuildVersion(given) }
    if (givenParsed.numbers != sourceParsed.numbers) {
        if (givenParsed.major != major) throw GradleException("左の数字が左の数字のファイルと違う: $context")
        if (givenParsed.major == 0L && givenParsed.minor == 0L) throw GradleException("出所の版と違う 0.0.x は番号ではない: $context")
    }
    withContext { versionCodeFor(given) }
    return given
}

val cargoToml = providers.fileContents(rootProject.layout.projectDirectory.file("../Cargo.toml")).asText
val sourceVersion = cargoToml.map { text -> sourceVersionFrom(text) }
val majorFile = providers.fileContents(rootProject.layout.projectDirectory.file("../tools/release/MAJOR")).asText
val buildVersionProvider = providers.environmentVariable("ASHIATO_BUILD_VERSION").orElse("")
val buildVersionInput = buildVersionProvider.get().trim()
val resolvedBuildVersion = if (buildVersionInput.isEmpty()) {
    sourceVersion.get()
} else {
    checkBuildVersion(sourceVersion.get(), buildVersionInput, majorFrom(majorFile.get()))
}
val resolvedVersionCode = versionCodeFor(resolvedBuildVersion)
val isDevBuild = resolvedBuildVersion.contains("-dev.")
val appLabel = if (isDevBuild) "あしあと。開発版" else "あしあと。"
val appChannel = if (isDevBuild) "dev" else "official"

// **Robolectric の android-all を Gradle が取る**（CH03。`tools/tmp-leak-check.sh android` が CI で落ちた）。
// Robolectric が自分で取ると（`MavenArtifactFetcher`）、試験の JVM の `java.io.tmpdir` に数字だけの名前の
// staging のフォルダ（Guava `Files.createTempDir`）を SDK ごとに作り、中身ごと残す（`deleteOnExit` は空でない
// フォルダを消さない）。CI には `~/.m2` の控えも `ASHIATO_ROBOLECTRIC_JARS` も無いので、毎回 3 つ残った。
// Gradle の解決は Gradle の cache に落ちるので、試験の一時フォルダを汚さない。
// 版は Robolectric 4.16 の `DefaultSdkProvider` の表の 34・35・36（試験の `@Config(sdk = [34, 35])` と targetSdk）。
// Robolectric を上げたら合わせる —— 合わなければ offline の Robolectric が jar が無いと言って落ちる。
// 版ごとに別の構成で解く（1 つの構成に入れると、同じ artifact の版の衝突として 16 だけに寄せられる）。
val robolectricSdkJars = listOf(
    "14-robolectric-10818077-i7",
    "15-robolectric-13954326-i7",
    "16-robolectric-13921718-i7",
)
val robolectricJarsDir = layout.buildDirectory.dir("robolectric-jars")
val fetchRobolectricJars by tasks.registering(Copy::class) {
    robolectricSdkJars.forEach { version ->
        from(configurations.detachedConfiguration(
            dependencies.create("org.robolectric:android-all-instrumented:$version")
        ).apply { isTransitive = false })
    }
    into(robolectricJarsDir)
}

private data class PomLicense(val name: String, val url: String, val source: String)

private fun pomChild(parent: org.w3c.dom.Element, name: String): org.w3c.dom.Element? =
    (0 until parent.childNodes.length)
        .asSequence()
        .map { parent.childNodes.item(it) }
        .filterIsInstance<org.w3c.dom.Element>()
        .firstOrNull { it.tagName == name }

private fun pomText(parent: org.w3c.dom.Element, name: String): String =
    pomChild(parent, name)?.textContent?.trim()?.replace(Regex("\\s+"), " ").orEmpty()

private fun readPomLicenses(
    component: ModuleComponentIdentifier,
    resolvePom: (String) -> org.w3c.dom.Document,
): List<PomLicense> {
    var coordinate = "${component.group}:${component.module}:${component.version}"
    var depth = 0
    while (true) {
        val document = try {
            resolvePom(coordinate)
        } catch (e: Throwable) {
            throw GradleException("POM を取れない: $coordinate", e)
        }
        val project = document.documentElement
        val licenses = pomChild(project, "licenses")
            ?.let { licensesElement ->
                (0 until licensesElement.childNodes.length).asSequence()
                    .map { licensesElement.childNodes.item(it) }
                    .filterIsInstance<org.w3c.dom.Element>()
                    .filter { it.tagName == "license" }
                    .map { PomLicense(pomText(it, "name"), pomText(it, "url"), if (depth == 0) "self" else "parent") }
                    .toList()
            }
            .orEmpty()
        if (licenses.isNotEmpty()) return licenses
        if (depth == 5) return listOf(PomLicense("", "", if (depth == 0) "self" else "parent"))
        val parent = pomChild(project, "parent") ?: return listOf(PomLicense("", "", if (depth == 0) "self" else "parent"))
        val group = pomText(parent, "groupId")
        val name = pomText(parent, "artifactId")
        val version = pomText(parent, "version")
        if (group.isEmpty() || name.isEmpty() || version.isEmpty()) {
            return listOf(PomLicense("", "", if (depth == 0) "self" else "parent"))
        }
        coordinate = "$group:$name:$version"
        depth += 1
    }
}

tasks.register("ashiatoDependencyPoms") {
    doLast {
        val output = project.findProperty("ashiato.pomOut")?.toString()
            ?: throw GradleException("ashiato.pomOut が無い")
        val configuration = configurations.getByName("releaseRuntimeClasspath")
        configuration.resolve()
        val components = configuration.incoming.resolutionResult.allComponents
            .mapNotNull { it.id as? ModuleComponentIdentifier }
            .distinctBy { "${it.group}:${it.module}:${it.version}" }
            .sortedBy { "${it.group}:${it.module}:${it.version}" }
        if (components.isEmpty()) throw GradleException("releaseRuntimeClasspath の対象が無い")
        val factory = DocumentBuilderFactory.newInstance()
        factory.isNamespaceAware = false
        fun resolvePom(coordinate: String): org.w3c.dom.Document {
            val detached = configurations.detachedConfiguration(
                dependencies.create("$coordinate@pom"),
            ).apply { isTransitive = false }
            val pom = detached.resolve().singleOrNull()
                ?: throw GradleException("POM を取れない: $coordinate")
            return factory.newDocumentBuilder().parse(pom)
        }
        val lines = components.flatMap { component ->
            val coordinate = "${component.group}:${component.module}:${component.version}"
            readPomLicenses(component, ::resolvePom).map { license ->
                listOf(coordinate, license.name.ifEmpty { "-" }, license.url, license.source).joinToString("\t")
            }
        }
        file(output).apply { parentFile?.mkdirs(); writeText(lines.joinToString("\n") + "\n") }
    }
}

android {
    namespace = "dev.ashiato.collector"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.ashiato.collector"
        minSdk = 30          // Health Connect と scoped storage の前提
        targetSdk = 36
        versionCode = resolvedVersionCode
        versionName = resolvedBuildVersion
        applicationIdSuffix = if (resolvedBuildVersion.contains("-dev.")) ".dev" else null
        manifestPlaceholders["appLabel"] = appLabel

        // 接続先と資格情報は**コミットしない**（製造準備 A-2）。
        // ~/.gradle/gradle.properties か -P で渡す。既定は空で、空のまま動かすと送信は行われない。
        buildConfigField("String", "BASE_URL",
            "\"${project.findProperty("ashiato.baseUrl") ?: ""}\"")
        buildConfigField("String", "API_TOKEN",
            "\"${credential("ashiato.apiToken")}\"")
        buildConfigField("String", "USER_ID",
            "\"${credential("ashiato.userId")}\"")
        // 通知が開く Web の画面のアドレス（ST17 design D10）。BASE_URL（サーバの API）とは別の値。
        // **空のままでもビルドを止めない** —— CI・計測テスト・確認バッチは渡さない。空なら通知は出て、押しても開かない
        buildConfigField("String", "WEB_URL",
            "\"${project.findProperty("ashiato.webUrl") ?: ""}\"")
        buildConfigField("String", "CHANNEL", "\"$appChannel\"")
        buildConfigField("String", "UPDATE_CHECK_URL", "\"https://api.github.com\"")
        // 計測テスト（src/androidTest）。エミュレータでも実機でも同じものが走る（2026-09-14）
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { buildConfig = true }
    // Task 9.1: Android verifies the same malformed-asset matrix as the
    // shared Rust contract; include the canonical file rather than copying it.
    sourceSets {
        getByName("test").resources.srcDir(rootProject.file("../docs/contracts"))
    }
    // Robolectric は本物の framework を JVM 上で動かすので資源が要る。
    // **本番経路（LocationCallback / Activity の権限フロー）を実機なしで通すための唯一の道具**
    testOptions {
        unitTests { isIncludeAndroidResources = true }
        // **Robolectric を offline にできる口。** 既定では `$HOME` 直下に
        // `.robolectric-download-lock` を作ろうとする（`MavenDependencyResolver`）。
        // Codex の sandbox（`-s workspace-write`）は cwd / /tmp しか書けないので、
        // 2026-09-21 の実測では単体テスト 160 本のうち 4 本がここで落ちた。
        // `$HOME` を丸ごと書けるようにすると `~/.ssh` と `~/.config/gh` の token まで
        // 開くことになるので採らない。offline なら resolver を通らない。
        //
        // 環境変数を立てるのは harness（`scripts/codex_env.sh`）で、値は android-all の jar を
        // 集めた場所。読むだけなので、その場所は書けなくてよい。
        // 無ければ Gradle が取った `build/robolectric-jars`（上の `fetchRobolectricJars`）を使う ——
        // CI も手元も offline で走り、Robolectric の取り込みが試験の一時フォルダに残さない（CH03）。
        unitTests.all { test ->
            val jars = System.getenv("ASHIATO_ROBOLECTRIC_JARS")
                ?: robolectricJarsDir.get().asFile.path.also { test.dependsOn(fetchRobolectricJars) }
            test.systemProperty("robolectric.offline", "true")
            test.systemProperty("robolectric.dependency.dir", jars)
            // 試験の JVM の一時フォルダを向ける（CH03。`tools/tmp-leak-check.sh android` が
            // 試験の後の残りを測るため）。OpenJDK の Unix の `java.io.tmpdir` は `TMPDIR` を読まない。
            // 環境変数が無ければ何も変えない。
            System.getenv("ASHIATO_TEST_TMPDIR")?.let { test.systemProperty("java.io.tmpdir", it) }
            // **人が読む契約表も入力**（tasks 7.3 / code-verify R33）。
            // `CollectorContractFixture` は期待値をこの md から読むのに、Gradle は
            // ソースと classpath しか入力に数えない —— **表だけを 1 行変えると
            // `UP-TO-DATE` で rc=0 のまま通り**、手元では 7.3 のガードが効かなかった
            // （`--rerun` を付けたときだけ落ちる。実測 2026-09-26）。
            test.inputs.file(rootProject.file("../docs/collector-contract.md"))
                .withPropertyName("collectorContract")
                .withPathSensitivity(PathSensitivity.RELATIVE)
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildTypes {
        getByName("debug") {
            buildConfigField("String", "UPDATE_CHECK_URL", "\"${project.findProperty("updateCheckUrl") ?: ""}\"")
        }
        getByName("release") {
            buildConfigField("String", "UPDATE_CHECK_URL", "\"https://api.github.com\"")
            signingConfig = if (System.getenv("ASHIATO_APK_UNSIGNED") == "1") {
                null
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }
    gradle.taskGraph.whenReady {
        if (project.findProperty("updateCheckUrl") != null && allTasks.any { it.name.contains("Release", ignoreCase = true) }) {
            throw GradleException("-PupdateCheckUrl は debug の組み立てでだけ指定できます")
        }
    }
    project.findProperty("ashiato.licenseAssets")?.toString()?.takeIf { it.isNotBlank() }?.let { licenseAssets ->
        sourceSets.getByName("release").assets.srcDir(licenseAssets)
    }
}

/**
 * 平文 HTTP を **loopback（`localhost` / `127.0.0.1`）だけ**に許す設定を生成する（ST28 design D13）。
 *
 * **例外を `ashiato.baseUrl` の host から作らない。** 接続先は `https://`（`tailscale serve`）で、
 * 平文が要るのは端末の中のテスト用サーバ（計測テスト）だけ。接続先の host に平文を許す形だと、
 * 設定を間違えただけで網の外へ暗号化なしで出られる。
 * `usesCleartextTraffic="true"` にもしない —— それだと**どこへでも**平文で出られる。
 *
 * `ashiato.baseUrl` が `http://` で host が loopback でなければ**組み立てを落とす**。
 */
abstract class GenerateNetworkSecurityConfig : DefaultTask() {
    @get:Input
    abstract val baseUrl: Property<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun generate() {
        val m = Regex("^([a-zA-Z][a-zA-Z0-9+.-]*)://(\\[[^\\]]*\\]|[^/:?#]+)").find(baseUrl.get())
        if (m != null && m.groupValues[1].lowercase() == "http" &&
            // 生成する domain-config と同じ 2 つだけ（`[::1]` は許可に無いので、通すと組み立てた後に送れない。final review R10）
            m.groupValues[2].lowercase() !in setOf("localhost", "127.0.0.1")
        ) {
            throw GradleException(
                "ashiato.baseUrl が http:// で、接続先が暗号化されていない（loopback 以外へ平文で送らない）。https:// にする",
            )
        }
        val dir = outputDir.get().asFile.resolve("xml")
        dir.mkdirs()
        dir.resolve("network_security_config.xml").writeText(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n" +
                "<!-- 生成物。app/build.gradle.kts の GenerateNetworkSecurityConfig が作る -->\n" +
                "<network-security-config>\n" +
                "    <base-config cleartextTrafficPermitted=\"false\" />\n" +
                "    <domain-config cleartextTrafficPermitted=\"true\">\n" +
                "        <domain includeSubdomains=\"false\">localhost</domain>\n" +
                "        <domain includeSubdomains=\"false\">127.0.0.1</domain>\n" +
                "    </domain-config>\n" +
                "</network-security-config>\n",
        )
    }
}

val generateNetworkSecurityConfig =
    tasks.register<GenerateNetworkSecurityConfig>("generateNetworkSecurityConfig") {
        baseUrl.set(project.findProperty("ashiato.baseUrl")?.toString().orEmpty())
        outputDir.set(layout.buildDirectory.dir("generated/res/nsconfig"))
    }

/**
 * 組み立ての印（ST49 / design D5・D6）: `<版番号>+<commit 40 桁>[.dirty][.debug]`。記録に焼き込まれる収集アプリの版。
 *
 * `providers.exec` は構成キャッシュの入力として組み立てのたびに確かめ直されるので、キャッシュに古い印が残らない。
 * `.dirty` は `collector-android` の未 commit の変更（add していないものを含む）。commit は環境変数 `ASHIATO_BUILD_COMMIT` が
 * 空でなければその値、なければ git の HEAD、git が使えなければ `unknown`。
 */
val repoRoot: File = rootProject.projectDir.parentFile

/**
 * git の標準出力。**git が起こせない（PATH に無い）ときも空にする**（review/code.md R19）。`providers.exec` は
 * 終了コードを無視できても、起動の失敗は投げて組み立てを止める。Rust（`git()` が None）・vite（try/catch）と同じく `unknown` に倒す。
 * `ValueSource` は構成キャッシュの入力として組み立てのたびに取り直される（`providers.exec` と同じ）。
 */
abstract class GitOutput : ValueSource<String, GitOutput.Params> {
    interface Params : ValueSourceParameters {
        val workingDir: DirectoryProperty
        val args: ListProperty<String>
    }

    @get:Inject
    abstract val execOps: ExecOperations

    override fun obtain(): String = try {
        val out = ByteArrayOutputStream()
        execOps.exec {
            workingDir = parameters.workingDir.get().asFile
            commandLine(listOf("git") + parameters.args.get())
            standardOutput = out
            isIgnoreExitValue = true
        }
        out.toString(Charsets.UTF_8).trim()
    } catch (e: org.gradle.api.GradleException) {
        logger.warn("組み立ての印: git を起こせない（{}）。commit は unknown にする", e.message)
        ""
    }

    private companion object {
        val logger: org.gradle.api.logging.Logger = org.gradle.api.logging.Logging.getLogger(GitOutput::class.java)
    }
}
fun gitOutput(vararg args: String): Provider<String> =
    providers.of(GitOutput::class.java) {
        parameters.workingDir.set(repoRoot)
        parameters.args.set(args.toList())
    }
// commit の出所（design D5。Rust・vite と同じ順）: 環境変数 `ASHIATO_BUILD_COMMIT`（空でなければ）→ `git rev-parse HEAD` → `unknown`
val buildCommit: Provider<String> = providers.environmentVariable("ASHIATO_BUILD_COMMIT")
    .map { it.trim() }
    .filter { it.isNotEmpty() }
    .orElse(gitOutput("rev-parse", "HEAD").map { Regex("^[0-9a-f]{40}$").matchEntire(it)?.value ?: "unknown" })
val buildDirty: Provider<Boolean> = gitOutput("status", "--porcelain", "--", "collector-android", "Cargo.toml").map { it.isNotEmpty() }
// 構成キャッシュは script の参照を持てないので、値は引数で渡す（lambda から `android` を読まない）
fun componentVersion(versionName: String, isDebug: Boolean): Provider<String> =
    buildCommit.zip(buildDirty) { commit, dirty ->
        "$versionName+$commit" + (if (dirty) ".dirty" else "") + (if (isDebug) ".debug" else "")
    }

androidComponents {
    onVariants { variant ->
        // release の variant だけ `.debug` を付けない
        val stamp = componentVersion(resolvedBuildVersion, isDebug = variant.buildType != "release")
        variant.buildConfigFields?.put(
            "COMPONENT_VERSION",
            stamp.map { com.android.build.api.variant.BuildConfigField("String", "\"$it\"", "組み立ての印（ST49）") },
        )
        variant.sources.res?.addGeneratedSourceDirectory(
            generateNetworkSecurityConfig,
            GenerateNetworkSecurityConfig::outputDir,
        )
    }
}

tasks.register("verifyVersionCodeTable") {
    inputs.file(rootProject.file("../tools/release/version-table.tsv"))
    doLast {
        rootProject.file("../tools/release/version-table.tsv").useLines { lines ->
            lines.map(String::trim).filter { it.isNotEmpty() && !it.startsWith("#") }.forEach { line ->
                val columns = line.split(Regex("\\s+"))
                if (columns.size == 2 && columns[1] == "-") {
                    // 拒む版番号（beta.99 など。final review R8）
                    if (runCatching { versionCodeFor(columns[0]) }.isSuccess) {
                        throw GradleException("version-table.tsv の拒む版番号を受けた: $line")
                    }
                    return@forEach
                }
                if (columns.size != 2 || versionCodeFor(columns[0]).toString() != columns[1]) {
                    throw GradleException("version-table.tsv の計算結果が違う: $line")
                }
            }
        }
    }
}

tasks.register("verifyVersionCheckTable") {
    inputs.file(rootProject.file("../tools/release/version-check-table.tsv"))
    doLast {
        var rows = 0
        rootProject.file("../tools/release/version-check-table.tsv").useLines { lines ->
            lines.filter { it.isNotEmpty() && !it.startsWith("#") }.forEach { line ->
                // Scenario: 渡した番号の左の数字が左の数字のファイルと違うと、組み立てが失敗する
                val columns = line.split("\t")
                if (columns.size != 4) throw GradleException("version-check-table.tsv の列が 4 つでない: $line")
                // 表の列の読み取りは runCatching の外（3 列目が壊れた ng の行を「断った」と読まない。code.md R20）
                if (!Regex("^\\d+$").matches(columns[2])) throw GradleException("version-check-table.tsv の 3 列目が数字でない: $line")
                // 3 列目は左の数字のファイルの中身として読む（桁の上限も 4 か所で同じ。code.md R33）
                val accepted = runCatching { checkBuildVersion(columns[1], columns[0], majorFrom(columns[2])) }.isSuccess
                when (columns[3]) {
                    "ok" -> if (!accepted) throw GradleException("version-check-table.tsv の受ける版番号を断った: $line")
                    "ng" -> if (accepted) throw GradleException("version-check-table.tsv の断る版番号を受けた: $line")
                    else -> throw GradleException("version-check-table.tsv の 4 列目が ok|ng でない: $line")
                }
                rows += 1
            }
        }
        if (rows < 10) throw GradleException("version-check-table.tsv の行が少ない: $rows")
    }
}

// Kotlin 2.x の DSL。kotlinOptions { jvmTarget } は非推奨。
kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

// lint（2026-10-11）: detekt の既定 + formatting（ktlint）。**今ある違反は baseline に凍結し、新しい違反だけで落とす**
// （1.7 万行を一度に直さない）。baseline を作り直すのは `./gradlew detektBaseline` —— 違反を直したら作り直して縮める。
// `./gradlew detekt` が CI（android job）で走る。`check` にも繋がっている。
detekt {
    buildUponDefaultConfig = true
    config.setFrom(rootProject.file("config/detekt.yml"))
    baseline = rootProject.file("config/detekt-baseline.xml")
    source.setFrom("src/main/kotlin", "src/test/kotlin", "src/androidTest/kotlin")
    parallel = true
}

// detekt 1.23.x は Kotlin 1.9 で作られている。detekt 自身の classpath の kotlin を
// プロジェクトの 2.2 へ引き上げられると起動時に落ちるので、detekt の構成だけ元の版に固定する。
configurations.matching { it.name == "detekt" }.configureEach {
    resolutionStrategy.eachDependency {
        if (requested.group == "org.jetbrains.kotlin") useVersion(io.gitlab.arturbosch.detekt.getSupportedKotlinVersion())
    }
}

dependencies {
    detektPlugins("io.gitlab.arturbosch.detekt:detekt-formatting:1.23.8")
    // 勧告 GHSA-cggx-vw4r-j93f（1.85 で直った）の下限。Robolectric（単体試験）と Kotlin のプラグインが古い版を連れてくる。
    // どちらも配る物には入らない。両方が 1.85 以上を連れてくるようになったら消す（../build.gradle.kts にも同じ下限がある）
    constraints {
        testImplementation("org.bouncycastle:bcprov-jdk18on:1.87")
        listOf("bcprov", "bcpkix", "bcutil", "bcpg").forEach {
            "kotlinBouncyCastleConfiguration"("org.bouncycastle:$it-jdk18on:1.87")
        }
    }
    implementation("androidx.core:core-ktx:1.17.0")
    // 健康データの権限の読み口と求める口（ST11 design D3）。読み取り（ReadRecordsRequest）は呼ばない
    implementation("androidx.health.connect:connect-client:1.1.0")
    // connect-client が listenablefuture を空の版（9999.0）へ固定し、PackageManagerCompat の戻り値の ListenableFuture が
    // コンパイル時に見えなくなる。型を見せるだけ（実行時は guava 31.1-android が来る）
    compileOnly("com.google.guava:guava:31.1-android")
    implementation("com.google.android.gms:play-services-location:21.3.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.16")
    testImplementation("androidx.test:core:1.7.0")
    // 計測テスト（端末の上で走る。`tools/android-emulator.sh` / CI の android-instrumented）。
    // 「実機が要る」と README に書いた 3 クラス（前景サービス・権限の入口・HTTP）を本物の framework で通す
    androidTestImplementation("androidx.test:core:1.7.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test:rules:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    // 権限ダイアログは**システム UI**（permissioncontroller）。自分のプロセスの外なので
    // Espresso では触れない。拒否したときの振る舞いを機械で確かめるために UI Automator を入れる（2026-09-18）
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
}
