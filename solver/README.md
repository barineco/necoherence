# ソルバー

型付きの遷移モデルについて、マーキングの到達、デッドロック、整礎性 ( 同じマーキングを繰り返す閉路の有無 ) を探索します。

モデルの定義は [docs/typed-transition-model.md](../docs/typed-transition-model.md) を参照してください。

## 実装

| 言語 | パス | パッケージ |
|---|---|---|
| Rust | `solver/rust` | `necoherence-solver` |
| Lean | `solver/lean` | `necoherence-solver` |

どちらの実装も探索機能を備えています。入力の型と証拠の検証関数は、基本のパッケージ `necoherence` にあります。

## 導入

Rust の crate は、`Cargo.toml` の `[dependencies]` に追加します。Rust 1.88 以降で動作します。

```toml
[dependencies]
necoherence-solver = "0.4.0"
```

## 入力

探索の入力は `SolverInput` で表現されます。全てのフィールドが必須です。

| フィールド | 内容 |
|---|---|
| `places` | 場所と、置かれるトークンの型 |
| `transitions` | 遷移と、その入力、出力、失敗の場所 |
| `bindings` | 遷移の入力とトークンの結び付け |
| `goal` | 目標の条件 |
| `graph` | 宣言のグラフ |
| `marking` | 初期のマーキング |
| `bound` | 探索の上限 |

## 操作と結果

### `check_reachability`

- 到達した場合: `Reachable` ( 経路と最終のマーキング )
- 到達しない場合: `Unreachable` ( 探索したマーキングの閉包 )

### `check_deadlock`

- デッドロックした場合: `Deadlocked` ( 進めない状態のマーキング )
- デッドロックしない場合: `NotDeadlocked`

### `check_well_foundedness`

- 整礎の場合: `WellFounded`
- 整礎でない場合: `NotWellFounded` ( 閉路 )

全ての操作に共通して、宣言が不整合な場合は `Invalid`、上限に達した場合は `Unknown` が結果になります。

## 探索の上限

探索の順序は操作ごとに異なります。

- `check_reachability`: 幅優先
- `check_deadlock`: 幅優先
- `check_well_foundedness`: 深さ優先

指定できる上限:

- 探索の手数の上限: `max_search_steps`
- 結び付けの数の上限: `max_bindings`

上限は入力の `bound` で指定します。上限を超えた場合、結果は `Unknown` になります。

## 証拠の検証

基本パッケージ `necoherence` の関数で、結果の証拠を検証します。

- 到達の経路: `verify_reachability_witness`
- 到達しない場合の閉包: `verify_closure_witness`
- 非循環 ( 閉路がないこと ) の証拠: `verify_acyclic_witness`

## 使用例

利用方法の具体例は、[solver/composition/rust/examples/reachability_witness.rs](composition/rust/examples/reachability_witness.rs) を参照してください。出力は `reachable by ["run"]` と `unreachable; closure of 2 markings` です。

## プロバイダ候補の検査

プロバイダ登録と要求から多段の候補経路を列挙する機能は、Rust と Lean の専用モジュールにあります。

- Rust の実装: `necoherence_solver::provider_route_solver`
- Lean の実装: `NecoherenceSolver.ProviderRouteSolver`

候補経路の探索は、遷移入力の構築、部分入力の生成、候補の検査の操作を順に組み合わせる構成です。

- `build_candidate_solver_input`: 登録の事前検査と幅優先の展開により、探索に用いる基本の遷移入力を構築する
- `restrict_solver_input`: 指定した遷移集合を除外した部分入力を構成し、別経路の探索に用いる
- `inspect_candidates`: 到達可能性の探索をワークリストで反復し、基本パッケージにおける独立した検証を通過した候補経路の一覧と残余を返す

列挙された候補経路を基本パッケージの `select_admitted_route` へ渡すと、証明書の受理、到達の証拠、資源の上限、および費用入力を検証して単一の経路を選びます。

## 検査

```sh
cd solver/rust && cargo test
cd solver/lean && lake build NecoherenceSolver NecoherenceSolverTest
```

比較スクリプト `solver/verification/check.py` で、Lean と Rust の結果を検証用の別実装の結果と比較できます。プロバイダ候補の検査と経路選択については、`python3 solver/verification/check_provider_route.py` で Lean と Rust の出力の一致を検証します。

## 合成のソルバー

宣言した関数の組み合わせを探索するソルバーは `composition/` にあります。詳細は [composition/README.md](composition/README.md) を参照してください。

## ライセンス

AGPL-3.0-only
