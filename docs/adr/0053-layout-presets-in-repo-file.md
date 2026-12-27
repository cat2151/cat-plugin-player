# ADR 0053: 配置の preset を repo の `layout-presets.toml` に書き、履歴と別の入口の一覧から選ぶ

- 状態: 採用（初期の5つの preset の名前と組み合わせは仮。使いながら作り直す前提）
- 決定者: user（command palette で `layout` と打って repl-plugin-player の layout preset を出すこと、中身を repl と同じ振る舞いにすること、ADR 0049 が対象外にした範囲のうち「配置の一覧（preset）・確定した配置の保存」を覆し、`[layout]` 切替えは対象外のまま残すこと）。入口・一覧の作り・手書きの file に置き app から書かないこと・初期の preset・移植の仕方・一覧中の poll 停止・`[preset.main]` を持たないこと・項目を出す条件は AI の提案で、user が承認した。読めない preset を選ぶ前に赤字の行にすること・file 全体が読めなくても一覧を開くことは AI の判断
- 関連: ADR 0049（dock）、ADR 0052（履歴と一覧）、repl-plugin-player の ADR 0083

## 決定

- preset は repo 直下の手書きの `layout-presets.toml` 1つに、一覧に出す順で `[[preset]]`（`name` と、`layout-auto.toml` の `[root]`・`[[window]]`・`folded_tabs` を `preset.` の下に置いた形）で書く。app は書かない。file は `include_str!` で埋め込み、exe の祖先 dir に `Cargo.toml` と `layout-presets.toml` が両方あればディスクの file を読む。一覧を開くたびに読む。
- 一覧は ADR 0052 の一覧と同じ別 OS 窓の picker を使い、入口と行を分ける。行0「Layout before preview」、続けて preset を file の順に並べる（「Default layout」・名前変更・pin は出さない）。↑↓ で即 preview、Enter で確定、Esc と窓の × で開いた時の配置へ戻す。確定は履歴と同じ手順で、置き換わる前の配置を履歴に控えてから `layout-auto.toml` に書く。
- preset は `layout-auto.toml` と同じ読み方（`file::read`）で一覧を開くときに読み、読めない preset（`library` が無い・`[preset.main]` がある・view 名の誤り・名前が無い）は赤字の行にして、選んでも確定しない。top-level が `preset` の並びでない file は、preset の行を出さず一覧の上に赤字で出す。
- `[preset.main]` は書けない。本体窓の位置と大きさは `config.toml` の `[window.main]` だけで決める（ADR 0049）。
- 入口は ☰ の項目「Layout presets (L)」と、それを `D → L` で再生する palette 項目。`layout-auto.toml` を持たない起動（常駐起動）・その file が読めないとき・一覧を開いているときは、どちらも出さない。

## 理由

- user が palette の `layout` で repl と同じ preset を選べることを求めた。ADR 0049 で配置の一覧を入れなかったのは小さく始めるためで、計画が進み、UX を検証した結果、機能を実現するのが良いと user が判断した。
- 書式が `layout-auto.toml` と同じなので、作った配置の文をそのまま写せ、git で管理できる。今の配置を残す用途は履歴（ADR 0052）の名前と pin で足りるので、保存の UI は要らない。
- 履歴は使うほど増えるので、同じ一覧に混ぜると preset が埋もれる。画面を同じにすると、操作と罠と test の形を ADR 0052 と共有できる。
- この repo は 500ms ごとに今の配置を書くので、一覧の間に poll を止めないと preview が `layout-auto.toml` に書かれ、Esc で戻す前に別 process（SMF 選択の窓）が拾う（止め方は ADR 0052 の一覧と同じ）。
- `layout-auto.toml` が `[main]` を読まないのと同じ理由で、preset が窓の位置を持つと正本が2つになる。
- 赤字の行を選ぶ前に出すのは、`[preset.main]` のような書けない preset を、選んで初めて気づくより早く直せるため。file 全体が読めないときも一覧を開くのは、項目を隠すと file を直すべき理由が見えなくなるため。
- 毎回ディスクから読むのは、file を直しながら一覧で見比べるのに build も再起動も要らないため。祖先 dir で判定し `CARGO_MANIFEST_DIR` との前方一致にしないのは、Windows のパスの大小文字の差で外れうるのと、別の checkout へ写した exe が写し先の file を読めるため。

## 却下した案

- **履歴の一覧に preset も並べる。** 上のとおり preset が埋もれる。
- **preset を `%LOCALAPPDATA%` に置き、app の中で保存・改名・削除する。** 履歴の名前と pin と役割が重なる。
- **repl と同じく、起動時に1回だけ読んで持つ。** file を直すたびに再起動が要る。
- **共有 crate に切り出して兄弟 repo と共用する。** 兄弟 repo 全部の変更になる。
- **`config.toml` の `[layout]` との切替え（repl）。** ADR 0049 の却下のまま残す。

## 結果

- repo の外へ置いた exe は、build した時の `layout-presets.toml` の中身を使う。
- preset を確定するたびに、置き換わる前の配置が履歴に1つ増える（内容が既にあれば増えない）。
- headless では一覧の OS 窓の owner と × を確かめられない。実 exe で見る。
