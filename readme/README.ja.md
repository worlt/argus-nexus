# Argus Nexus

**高速で現代的な Windows タスク マネージャー**

Argus 0.8.0 を基に **worlt** が独立して保守するプロジェクトです。

[简体中文](../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [Español](README.es.md) · [Deutsch](README.de.md) · **日本語** · [한국어](README.ko.md) · [Français](README.fr.md) · [Русский](README.ru.md)

[Nexus の機能](#argus-nexus-の機能) · [Argus upstream](https://github.com/Ray-lea/Argus) · [ダウンロード](#ダウンロード) · [ドキュメント](#ドキュメント) · [公式サイト](https://argus-nexus-silk.vercel.app)

## Argus Nexus の機能

### 超軽量バックグラウンドモード

メインウィンドウを非表示にすると画面用リソースを解放し、選択したバックグラウンド監視は継続します。

### データのインポートと履歴スナップショット

設定を確認してからインポートでき、元のファイルは変更されません。履歴スナップショットは読み取り専用で管理できます。

### タスクバー監視

タスクバー監視に**消費電力**と**充電電力**を追加しました。充電中は正数、放電中は負数です。

### ファイルロック検索の強化

Argus 0.8.0 では、ファイルやフォルダーをウィンドウにドロップして使用中のプロセスを検索できました。Nexus ではページバーのボタン、Ctrl+L、一般的な形式のパス入力、確認後の一括終了を追加しています。

### 入力できるパス形式

パス入力欄は次の形式に対応します。環境変数は先に展開され、展開後のパスは絶対パスである必要があります。

| 形式 | 例 |
| --- | --- |
| Windows の絶対パス | `D:\Projects\demo.txt` |
| エクスプローラーからコピーした引用符付きパス | `"D:\Projects\demo file.txt"` |
| `file:` URL | `file:///D:/Projects/My%20Files/demo.txt` |
| 環境変数 | `%USERPROFILE%\Downloads\demo.zip` |
| スラッシュ | `D:/Projects/demo.txt` |
| 連続したバックスラッシュ | `D:\\Projects\\demo.txt` |
| UNC ネットワークパス | `\\server\share\demo.txt` |

相対パスは受け付けません。

## Argus upstream

プロセス、性能、履歴、ファイルロック、サービス、スタートアップ、接続、ハードウェア情報は [Ray-lea/Argus](https://github.com/Ray-lea/Argus) から継承しています。

## ダウンロード

[GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest) からインストーラーまたはポータブル版を取得できます。

## ドキュメント

クイックスタート、ハードウェア、開発、アーキテクチャ、既知の問題を説明しています。

## 動作環境

DirectX 11 対応のグラフィックスデバイスとドライバーを備えた Windows 10 22H2 以降の x64 または ARM64。詳細は[ハードウェアとシステムの対応](../docs/guide/hardware-data.md)を参照してください。

## ライセンス

Argus Nexus は [AGPL-3.0-or-later](../LICENSE) で公開しています。出典と著作権は [NOTICE.md](../NOTICE.md) を参照してください。
