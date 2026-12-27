# genshin-artifacter

原神の UID を指定すると、[Enka.Network](https://enka.network/) からキャラクター展示の情報を取得し、ビルドカード画像(1920×1080)を生成する Rust 製ツールです。コマンドラインでの画像出力と、HTTP API としての起動の両方に対応しています。

## 特徴

- Enka.Network の公開 API(`https://enka.network/api/uid/<UID>`)から、キャラクター展示に設定されているキャラクターの情報を取得
- キャラクターの立ち絵、レベル、好感度、天賦レベル、命ノ星座、ステータス、装備中の武器、聖遺物を 1 枚のカードに描画
- 聖遺物のスコアと評価(B / A / S / SS)を部位ごとと合計で表示
- 聖遺物のサブステータスごとに、強化で伸びた値とその段階(低 / 中 / 高 / 最大)を表示
- スコアの基準にするステータスを、キャラクターに合わせて自動選択、または手動で指定
- 出力形式は JPEG と PNG
- 取得したプロフィール、ゲームデータ、画像、フォントを `CACHE_DIR` にキャッシュ(プロフィールは Enka が返す TTL の間だけ再利用)

## 必要なもの

- Rust(edition 2024 に対応したツールチェーン)
- 画像やゲームデータの取得に使うインターネット接続(オフライン生成を除く)

## ビルド

```sh
git clone https://github.com/Harukoto-Project/genshin-artifacter.git
cd genshin-artifacter
cargo build --release --locked
```

実行ファイルは `target/release/genshin-artifacter` に生成されます。

## 設定

`.env.example` を `.env` にコピーして編集できます。`.env` がなくても既定値で動作します。

| 変数 | 既定値 | 説明 |
| --- | --- | --- |
| `BIND` | `0.0.0.0:8080` | HTTP サーバーの待ち受けアドレス |
| `CACHE_DIR` | `./cache` | キャッシュの保存先 |
| `ENKA_USER_AGENT` | `genshin-artifacter/<バージョン> (+https://github.com/Harukoto-Project/genshin-artifacter)` | Enka.Network などへのリクエストに付ける User-Agent |

## コマンドラインで画像を生成する

```sh
cargo run --release --locked -- render --uid <UID> --character 10000002 --out card.png
```

| オプション | 必須 | 説明 |
| --- | --- | --- |
| `--uid <UID>` | はい | 9 桁または 10 桁の UID |
| `--character <CHARACTER>` | はい | キャラクター ID(例: `10000002`)、英語の識別名、または英語名。大文字と小文字は区別しません |
| `--out <PATH>` | はい | 出力先。拡張子が `.png` なら PNG、`.jpg` または `.jpeg` なら JPEG(品質 85)で保存します |
| `--score-type <TYPE>` | いいえ | スコアの基準。`auto`(既定)、`atk`、`hp`、`def`、`em`、`er`、`none` |
| `--offline` | いいえ | ネットワークに接続せず、キャッシュにあるデータだけで生成します |

指定できるのは、その UID のキャラクター展示に表示されているキャラクターだけです。

## HTTP API として起動する

サブコマンドなしで起動すると HTTP サーバーになります。

```sh
cargo run --release --locked
```

| エンドポイント | 説明 |
| --- | --- |
| `GET /health` | `{"status":"ok"}` を返します |
| `GET /v1/uid/{uid}` | プレイヤー情報と、キャラクター展示のキャラクター一覧(`id`、英語の識別名 `name`、日本語名 `name_ja`)を JSON で返します |
| `GET /v1/uid/{uid}/{character}.jpg` | ビルドカード画像を返します |
| `GET /v1/uid/{uid}/{character}/score` | スコアを JSON で返します |

### クエリパラメータ

| 名前 | 対象 | 既定値 | 説明 |
| --- | --- | --- | --- |
| `score_type` | 画像、スコア | `auto` | `auto`、`atk`、`hp`、`def`、`em`、`er`、`none` |
| `format` | 画像 | `jpg` | `jpg`(`jpeg` も可)または `png` |
| `quality` | 画像 | `85` | JPEG の品質(1〜100) |

画像の URL は、PNG で出力する場合も末尾を `.jpg` にします。形式は `format` で切り替えます。

```sh
curl -o card.jpg "http://localhost:8080/v1/uid/<UID>/10000002.jpg"
curl -o card.png "http://localhost:8080/v1/uid/<UID>/10000002.jpg?format=png"
curl "http://localhost:8080/v1/uid/<UID>/10000002/score?score_type=atk"
```

エラー時は `{"error":"..."}` を返します。UID の形式が不正な場合や `quality` が範囲外の場合は 400、UID やキャラクターが見つからない場合は 404、Enka.Network のレート制限に達した場合は 503、その他の取得失敗は 502 です。

## スコアの計算

聖遺物 1 個のスコアは、サブステータスのうち次の値を合計したものです。

- 会心率 × 2
- 会心ダメージ
- 基準にするステータス(攻撃力%、HP%、防御力%、元素熟知、チャージ効率)。元素熟知の場合は × 0.25

`auto` のときは、キャラクターごとに基準のステータスを選びます。`none` のときは会心率と会心ダメージだけで計算します。

| 対象 | A | S | SS |
| --- | --- | --- | --- |
| 合計 | 180 以上 | 200 以上 | 220 以上 |
| 生の花・死の羽 | 40 以上 | 45 以上 | 50 以上 |
| 時の砂 | 35 以上 | 40 以上 | 45 以上 |
| 空の杯 | 37 以上 | 40 以上 | 45 以上 |
| 理の冠 | 30 以上 | 35 以上 | 40 以上 |

A の基準に満たない場合は B です。スコアは小数第 1 位まで表示します。

## 構成

| パス | 内容 |
| --- | --- |
| `crates/api` | コマンドライン引数、HTTP API、サーバー起動(`genshin-artifacter` 実行ファイル) |
| `crates/enka` | Enka.Network とゲームデータの取得、キャッシュ |
| `crates/score` | 聖遺物スコアと評価の計算 |
| `crates/card` | カード画像のレイアウトと描画、JPEG / PNG への書き出し |

## ライセンス

[Apache License 2.0](LICENSE)
