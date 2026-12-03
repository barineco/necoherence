# コード生成ツール

コード生成ツールは、型と操作の宣言を収めた JSON から各言語のソースコードを出力します。Rust 実装 ( `generator/rust` ) では、ソースコードに加えて実行時に読み込む gzip 圧縮ファイル ( 拡張子 `.graph.json.gz` ) を出力します。中身は入力 JSON をそのまま圧縮したもので、複数言語の生成コードから同じ 1 ファイルを共有できます。加えて TypeScript と Python では、静的型検査用の型スタブファイルも出力します。Lean 実装 ( `generator/lean` ) は、単一の `.lean` ファイルへ値を埋め込んで出力します。入力の JSON に合成が含まれる場合は、合成を実行するコードも生成します。生成に先立ち、JSON の `basis` が呼び出し元の期待値と一致することを照合で確認します。

Rust 実装のツールを使うことで得られる主な利点は次のとおりです。

- 生成コードの小型化: 同じ構造を持つ型同士で変換処理を共有し、重複コードとビルド時間を抑える
- 多言語での単一ファイル共有: 複数の対象言語から同じ `.graph.json.gz` を共有して配布できる
- 必要な宣言だけの出力: オプション `--demand` で使う型や定義だけを絞り込み、必要な型定義と関数だけを出力できる
- 実行時の柔軟な初期化: 任意の経路で読み込んだ `.graph.json.gz` のバイト列を初期化関数へ一度だけ渡して検証できる

## 実装

| ディレクトリ | 言語 | 生成先 |
|---|---|---|
| `generator/rust` | Rust | Rust, Python, TypeScript, Java, Gleam |
| `generator/lean` | Lean | Lean |

CI では、同じ JSON を二つの実装に渡し、照合の結果が一致することを確かめます。

## 入力

入力は JSON 形式で表され、`schema` の値は `ncoh-checked-generation@5` です。

| フィールド | 内容 |
|---|---|
| `schema` | 形式の名前 |
| `basis` | 宣言の内容を識別する値 |
| `signatures` | 型の宣言の集まり |
| `composition` | 合成。無い場合は `null` |
| `entrypoints` | 生成する定義の名前と定義の組の列 |

これら以外のフィールドを持つ JSON は拒否されます。

## 期待する `basis`

呼び出し元は、生成に使ってよい宣言の内容を識別する期待値ファイルを JSON オブジェクトで指定します。期待値ファイルは次の 2 つのフィールドを持ちます。

- `basis`: 期待する識別値
- `observations`: 期待する観測関数族 ( 合成を含める場合に指定し、単独の宣言では `null` とする )

## 照合

入力の JSON の `basis` から証明書を、呼び出し元が指定した値から期待値を作り、`neco-quotient` の照合で比べます。照合の条件と失敗の形は [docs/generation.md](../docs/generation.md) に記載されています。

## 失敗時の出力

Rust 実装で失敗した場合、標準エラー出力に JSON を一行書き、終了コード 1 で終わります。出力ファイルは作成されません。

失敗の種類 ( 主なもの ):

- 引数: `request`
- JSON の復号: `decode`
- 照合: `certificate`
- 生成対象の指定エラー: `invalid_demand`
- 受け入れ検証: [docs/generation.md](../docs/generation.md#受け入れ検証) に定めた各エラー種別
- 生成: `rendering`

Lean 実装では、引数や入力 JSON の復号失敗時はエラーメッセージを出して終了し、受け入れ検証や生成の失敗時は JSON を出力します。

## ライセンス

ツール自体は AGPL-3.0-only です。

生成されたコードには MIT License が適用され、先頭に著作権、ライセンス、生成元の表示が書き込まれます。表示の内容と再利用の条件は [docs/generation.md](../docs/generation.md#出力) を参照してください。

## 使い方

Rust 実装の CLI とライブラリについては、[rust/README.md](rust/README.md) を参照してください。

Lean 実装を使う場合は、`generator/lean` のディレクトリで次のコマンドを実行します。

```bash
lake build semantic_generation
lake exe semantic_generation input.exchange.json expected-basis.json generated.lean
```
