// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
import org.gradle.api.artifacts.dsl.LockMode

plugins {
    id("com.android.application") version "8.13.0" apply false
    id("org.jetbrains.kotlin.android") version "2.2.20" apply false
    id("org.jetbrains.kotlin.plugin.serialization") version "2.2.20" apply false
    // lint（2026-10-11）。ktlint は detekt の formatting ルールセット（detekt-formatting）で回す ——
    // 道具も baseline も 1 つで済む。設定は config/detekt.yml、凍結した既存の違反は config/detekt-baseline.xml
    id("io.gitlab.arturbosch.detekt") version "1.23.8" apply false
}

buildscript {
    configurations.classpath {
        resolutionStrategy.activateDependencyLocking()
        resolutionStrategy.eachDependency {
            // 既知の脆弱性 GHSA-cggx-vw4r-j93f の修正版にそろえる（推移的な依存。ST27 design D18）。
            // 道具が自分で 1.85 以上を引くようになったら外せる（外してロックを書き直し、tools/check-vulns.sh が通ること）
            if (requested.group == "org.bouncycastle") useVersion("1.85")
        }
    }
}

dependencyLocking {
    lockAllConfigurations()
    lockMode.set(LockMode.STRICT)
}
