# necoherence-generator

入力 JSON の `basis` を期待値と照合し、コードを生成する crate です。

入力の JSON と期待する `basis` の形は [../README.md](../README.md) に記載されています。

## 導入

Rust 1.88 以降で動作し、コマンド `necoherence-generate` は `cargo install` で導入します。

```sh
cargo install necoherence-generator
```

ライブラリとして使う場合は、`Cargo.toml` に依存を加えます。

```toml
[dependencies]
necoherence-generator = "0.4.0"
```

## 使用例

形式 `ncoh-checked-generation@5` の JSON から Python のコードを生成する例:

```bash
necoherence-generate --target python --expected expected-basis.json --input input.exchange.json --output generated.py
```

複数の言語で同じ `.graph.json.gz` を共有したい場合は、共通の出力先を `--graph-asset` で指定します。

```bash
necoherence-generate --target rust --expected expected-basis.json --input input.exchange.json --output generated.rs --graph-asset shared.graph.json.gz
necoherence-generate --target typescript --expected expected-basis.json --input input.exchange.json --output generated.mjs --graph-asset shared.graph.json.gz
```

大規模な宣言集合から必要な型や定義だけを絞り込んで出力したい場合は、対象を列挙した JSON ファイルを用意して `--demand` へ渡します。指定した対象とそこから参照される宣言だけが型定義と関数として生成されるため、生成サイズとコンパイル時間の削減に役立ちます。

```json
{
  "types": ["Profile"],
  "definitions": ["getProfile"],
  "goals": []
}
```

```bash
necoherence-generate --target rust --expected expected-basis.json --input input.exchange.json --output generated.rs --demand demand.json
```

実行時は、利用者がファイルや埋め込みリソースなど任意の経路で `.graph.json.gz` のバイト列を読み込み、生成されたモジュールの初期化関数へ一度だけ渡します。各言語の初期化関数は次のとおりです。

- Rust・Python・Gleam: `initialize_from_bytes`
- TypeScript・Java: `initializeFromBytes`

## オプション

| オプション | 説明 |
|---|---|
| `--target` | 生成先の言語 |
| `--expected` | 期待する識別値と観測関数族を持つ JSON ファイル |
| `--input` | `ncoh-checked-generation@5` の JSON ファイル |
| `--output` | 出力先のソースコードファイル。TypeScript は `.js` または `.mjs` のみ受理する |
| `--graph-asset` | 任意。実行時に読み込む `.graph.json.gz` の出力先パス。複数言語で共有するときに指定し、省略時は出力ファイルの拡張子を除いた名前に `.graph.json.gz` を付与する |
| `--stub-output` | 任意。Python と TypeScript 用の型スタブ出力先パス |
| `--runtime` | TypeScript の生成で使う実行時パッケージ名。既定は `necoherence` |
| `--java-package` | Java の生成で必須。生成するクラスのパッケージ |
| `--java-class` | Java の生成で必須。生成するクラス名 |
| `--demand` | 任意。生成対象とする型、定義、目標を列挙した JSON ファイル。省略時は全公開宣言を対象とする |

オプション `--target` に指定できる言語:

- `rust`
- `python`
- `typescript`
- `java`
- `gleam`

## 結果

成功した場合は、`--output` のソースコードと圧縮 JSON ファイル ( `.graph.json.gz` ) を書き出し、終了コード 0 で終わります。加えて Python と TypeScript では、型スタブも併せて出力します。

失敗した場合は、標準エラー出力に JSON を一行書き、終了コード 1 で終わります。

たとえば Java の生成で `--java-package` を省いた場合の出力は次のとおりです。

```json
{"failure":{"kind":"request","reason":"java_package"},"result":"failed"}
```

## 主な API

- `renderer::render_signature_exchange`: 生成先と期待値、入力文書、生成設定を受け取り、照合の後に生成結果一式を返す
- `renderer::RenderOptions`: 生成する対象の指定と `.graph.json.gz` のファイル名を指定する設定型
- `renderer::RenderedArtifacts`: 生成されるソースコード、型スタブ、圧縮ファイルのバイト列とハッシュ値を保持する結果型
- `materialization::MaterializationDemand`: 生成対象とする型、定義、目標の指定とその復号関数
- `renderer::Target`: 生成先の言語
- `boundary_failure::generator_failure_value`: 失敗を JSON の値にする

## 検査

```sh
cd generator/rust
cargo test
```

## ライセンス

AGPL-3.0-only

生成したコードは MIT License で、先頭に著作権、ライセンス、生成元の表示が書き込まれます。
