# ADR 0003: 依存ライブラリの補修をpatchesに集約し、ビルド用コピーへ適用する

- 状態: 採用
- 記録範囲: 現在の `patches/` の構成と適用方式。新しい補修の導入を承認するものではない。
- 決定者: user（定期 Release では補修と無関係な変更で公開を止めないことを優先。効果の変わらない当て直しに事前の合意を求めないこと）

## 何の話か

上流修正を取り込むまでローカル補修が必要な不具合がUAPMDにある。
依存checkoutや生成済みキャッシュへの手作業の修正は、再cloneで失われ、
適用状態や上流との差分を追跡しにくい。
補修の理由、処理、検証、撤去条件をリポジトリに残し、同じ条件のソースに再適用できるようにする。

## 決定

- 依存ライブラリへのローカル補修は `patches/<依存名>/<補修名>/` にまとめる。
  UAPMDでは `patches/uapmd/<補修名>/` に適用処理、回帰テスト、説明書、作者向け報告文を置く。
- ソースを補修する場合は依存checkoutを直接書き換えず、既定の `target/shim` 内に補修済みソースを生成して
  コンパイル対象を切り替える。別のtargetディレクトリは作成・使用しない。
- 補修前に、対象ソース、置換に必要なコードとその出現回数、前段の補修から受け取る生成ソースの整合性を検証する。
  上流コミット SHA と上流ファイル全体のハッシュは適用条件にしない。動作確認済みのリビジョンは検証記録に残す。
  条件が一致しなければ、補修名、対象、失敗条件、取得可能な上流リビジョン、説明書の場所を示して停止する。
  上流修正済みの可能性も調査し、黙ってスキップしたり検証条件を削除して通したりしない。
- 説明書に原因、適用条件、検証した上流リビジョン、再適用の仕組み、失敗時の調査手順、
  撤去条件、上流への報告状態と報告済みの場合のリンクを残す。
  作者向け報告文の作成は外部送信の許可として扱わない。
- 補修の追加・撤去時は下の「現在の補修」の表を更新する。
  導入前には目的、適用場所、checkoutへの影響、再clone・既存キャッシュ・上流更新時の挙動を説明し、
  必要な変更範囲の合意を得る。
- 既存の補修を上流の変更に合わせて当て直すだけで、補修の効果が変わらないものは、事前の合意を求めない。
  回帰テストと新しい上流での build を通し、事後に報告する。
  音や操作感が変わる、補修をやめて上流の実装に任せる、影響範囲が読めない場合は、先に合意を得る。

## 現在の補修

| 対象 | 場所 | 決定 |
| --- | --- | --- |
| UAPMD / remidyのCLAP入力Note形式 | [clap-note-dialect](../../patches/uapmd/clap-note-dialect/README.md) | [ADR 0005](0005-clap-input-note-dialect.md) |
| UAPMD / remidyのCLAP state読込失敗 | [clap-state-load-error](../../patches/uapmd/clap-state-load-error/README.md) | [ADR 0013](0013-clap-state-load-error.md) |
| UAPMD / PluginScanToolのdata directory競合 | [scan-tool-data-dir-race](../../patches/uapmd/scan-tool-data-dir-race/README.md) | [ADR 0032](0032-scan-tool-data-dir-race.md) |
| UAPMD / remidyのCLAP/VST3 parameter automation | [parameter-automation](../../patches/uapmd/parameter-automation/README.md) | [ADR 0037](0037-direct-parameter-automation.md) |
| UAPMD / remidyのCLAP VALUES rescanでの現在値の全件取得 | [parameter-value-sweeps](../../patches/uapmd/parameter-value-sweeps/README.md) | [ADR 0045](0045-patch-browser-read-latency.md) |
| UAPMD / remidyのCLAP parameter一覧での表示文字の取得 | [parameter-enum-labels](../../patches/uapmd/parameter-enum-labels/README.md) | [ADR 0050](0050-parameter-listing-without-labels.md) |

撤去済み: Windows VST3ローダー（[ADR 0021](0021-remove-windows-vst3-loader-patch.md)）、stb revision固定（[ADR 0043](0043-remove-stb-revision-pin.md)）。

### 適用経路

[shim/CMakeLists.txt](../../shim/CMakeLists.txt) から共有hostを経由し、各補修の `CMakeLists.cmake` を読み込む。
以下はソース補修の適用方式。
configure時に適用処理が上流ソースを検証し、`target/shim/generated/<補修名>/` に補修済みのコピーを生成して、
remidyの元ファイルをコンパイル対象から外す。
[共有build driver](../../shared/build.rs) は補修ディレクトリと上流の対象ソースを監視し、
CMakeも対象ソースと適用処理の変更を再configureの対象とする。
同じ適用条件を満たすcheckoutでは、再clone後もconfigure時に再生成される。
`UH_SKIP_CMAKE` は既存DLLを流用するため、補修の適用・検証には使わない。

## 見送ったもの

| 案 | 理由 |
| --- | --- |
| 依存checkoutを直接編集する | 再cloneで失われ、依存のローカル変更と補修の適用状態が混ざる |
| 生成済みキャッシュだけを手作業で直す | 新しいビルド領域で再適用できず、リポジトリから修正を再現できない |
| 条件不一致時に補修をスキップする | 既知の不具合を残したままビルドが成功し、適用失敗を見逃す |
| 上流ファイル全体のハッシュを許可リストにする | 置換箇所から離れたコメント修正でも定期 Release が停止し、同じ補修を適用するためだけに許可リストの更新が必要になる |

## 影響と制約

補修の処理と根拠を依存checkoutから独立して管理でき、再適用をテストできる。
一方、置換に必要なコードやCMakeのソース一覧が適用条件を満たさなくなるとビルドが停止し、補修の更新または撤去の判断が必要になる。
停止は上流修正の検出も兼ねる。
コードの一致条件は上流コードの意味全体を保証しないため、条件が一致しても上流更新後の回帰検証は必要。

ファイル全体のハッシュ照合は、補修を適用する前に未確認の上流変更を検出するために採用した。
UAPMD の `d52361a` が CLAP と VST3 にリアルタイム処理要件の判定を追加した際、照合で定期 Release が停止した。
Note・CC とパラメーター送信の補修は引き続き必要で、上流の判定を保ったまま適用できた。
上流の `main` を追う定期 Release では、補修と無関係な更新のたびに公開が止まるコストを重く見て、
置換に必要なコードの検証へ切り替える。回帰テストでは、補修箇所外の変更を生成ソースに引き継げることと、
置換の前提が変わった場合に出力を更新せず停止することを確認する。

当て直しにも事前の合意を求めていた。上流が CC の配送（`onCC`）を実装すると `clap-note-dialect` の一致条件が外れ、
この補修を使う cat-plugin-player と cat-smf-editor の定期 Release が、直るまで毎日失敗した。
直すのは照合1か所で、旧い上流での生成結果は変わらず、差分は git で戻せる。
user は、承認を待つ間に複数のアプリの公開が止まる損が、事前に確認する利点より大きいとして合意を不要にした。

本ADRは、依存全体のバージョン固定や新規環境でのフルビルドの再現性を保証しない。
生成ソースだけを保存して補修処理の代わりにせず、適用スクリプトも配布対象に含める。

## 撤去条件

使用するUAPMDに上流修正が入ったことを差分と実際のconfigureで確認し、修正リビジョンを記録する。
補修の説明書にある撤去前の検証を行ってから、CMakeの補修include、Cargoの監視、補修ディレクトリを撤去し、
本ADRの表を更新する。古いUAPMDもサポートする場合は、その範囲を先に決めてから撤去を判断する。
