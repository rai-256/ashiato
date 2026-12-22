# 深掘り（軽い路）

人間の深掘りと合意を省いた change（2026-11-09 の軽い路）。AI が入口で省く理由を申告し、`scripts/lanes.py entry` が
触れる予定のパスで裏を取った。実装の後に実際の diff で裏を取り直し、外れたら通常の路へ昇格する（`lane-verdict.json`）。

- 理由: small（小さく危うさの無い振る舞いの変更）
- 申告の根拠: 携帯の起動の完了（BOOT_COMPLETED）を受けて、繋ぎ先が設定してあれば収集のサービスを起こす受け手を 1 つ足し、裏の位置の権限が無いときの通知の文を再起動に合わせる。正典 distribution の「更新で入れ替わった後、開かなくても収集を再開する」（ST58 D10。PackageReplacedReceiver と LocationService の種別の選び方）と同じ形を使い、更新の後・画面からの起動の振る舞いは変えない。何を・なぜ・どこまでは本人の決定（受け皿 #574）にあり、残る決めごと（通知の文・起動の印の持ち方）は仮で進めて後から戻せるので、人間に問うことが無い。重くする理由に当たらない: 記録は消さず外への送り先も送り方も変えない（起こせなかったときは今と同じ、開くまで止まった状態に留まる）。秘密・認可・待ち受けに触れず、新しい権限も足さない（RECEIVE_BOOT_COMPLETED は宣言済み）。受け手を外せば元に戻せる。起動の完了から実際に再開できるか（activity.json の U1）は未確認で、エミュレータの計測テストで確かめる。作り方で利用者に見える結果が分かれる不確実性ではない。
- 触れる予定のパス: collector-android/app/src/main/AndroidManifest.xml / collector-android/app/src/main/kotlin/dev/ashiato/collector/BootCompletedReceiver.kt / collector-android/app/src/main/kotlin/dev/ashiato/collector/PackageReplacedReceiver.kt / collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt / collector-android/app/src/main/kotlin/dev/ashiato/collector/UpdateInstall.kt / collector-android/app/src/test/kotlin/dev/ashiato/collector/** / collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/** / tools/android-ch51-boot.sh / tools/android-st58-replace.sh / tools/android-emulator.sh / tools/test-android-emulator.sh / tools/recording/scenarios.d/** / .github/workflows/ci.yml / docs/testing.md / docs/changes/CH51.md
