# ADR 0052: 前の配置を履歴に残し、一覧から選び直す

- 状態: 採用
- 決定者: user（command palette で `layout` と打って repl-plugin-player の layout history を出すこと、ADR 0049 が対象外にした「配置の履歴」を覆すこと、覆す範囲を「配置の履歴・一覧（picker）・確定した配置の保存」に限り `[layout]` 切替えは対象外のまま残すこと）。入口・一覧の作り・移植の仕方・保存の形・控える契機・一覧中の poll 停止・項目を出す条件は AI の提案で、user が承認した。外部編集の控えに失敗しても反映すること・一覧を開いたままの終了を取消とすること・history を読めなくても一覧を開くことは AI の判断
- 関連: ADR 0049（dock）、repl-plugin-player の ADR 0008

## 決定

- repl-plugin-player の layout history（`src/gui/dock/history.rs`・`picker.rs`・`picker/view.rs`）を `src/dock/history.rs`・`src/dock/picker.rs`・`src/dock/picker/view.rs` へ移す。共有 crate には切り出さない。
- 履歴は `layout-auto.toml` と同じ dir の `layouts\` に1件1ファイル（`{timestamp19桁}_{NNN}.toml`）で置く。同じ内容の配置は増やさず最初の file を残す。名前と pin は snapshot 自身の top-level `name`・`pinned` に書く。件数の上限と削除の UI は持たない。書き込みは `.lock` を持って行い、SMF 選択の窓と本体窓の2 process が同じ dir を使っても file 名が重ならない。
- 一覧は repl と同じ別 OS 窓（owner は本体窓）。行0「Layout before preview」、行1「Default layout」（`Dock::default`）、以降は pinned が先・各群で新しい順。↑↓ で本体の配置を即座に差し替え、Enter で確定、Esc と窓の × で開いた時の配置へ戻す。F2・「Edit name」で名前、pin ボタンで pin。読めない snapshot は赤字の行で、選んでも配置を変えず確定もしない。
- 一覧を開いている間は `persist::follow` が何もしない（500ms ごとの書き込みも外部編集の反映も止める）。確定で1回だけ書く。一覧を開いたまま app を閉じたら取消として扱い、開いた時の配置を書く。
- 配置が丸ごと置き換わる経路の前に、置き換わる前の配置を控える: 一覧の確定、`layout-auto.toml` の外部編集の反映、app 終了。500ms ごとの書き込みでは控えない。
- 一覧の確定は、控えに失敗したとき、または `layout-auto.toml` が最後に読み書きした時から外で変わっていたときは確定せず、一覧の上に赤字で出す（一覧は開いたままで、Esc で戻せる）。外部編集の反映と終了は、控えに失敗しても反映・書き込みを行い、理由を Library の上の赤字か error.log に出す。
- 入口は ☰ の項目「Layout history (H)」と、それを `D → H` で再生する palette 項目「Layout history / レイアウト履歴」。`layout-auto.toml` を持たない起動（常駐起動）・その file が読めないとき・一覧を開いているときは、どちらも出さない。

## 理由

- user が「作り込んだ配置を保ったまま別の配置を試し、前の配置へ戻れる」ことを求めた。ADR 0049 で履歴を却下したのは小さく始めるためで、計画が進み、UX を検証した結果、機能を実現するのが良いと user が判断した。
- repl で動いている形を移すと、兄弟 app と操作と file の形が揃い、片方で踏んだ罠と test の形をそのまま使える。共有 crate への切り出しは兄弟 repo 全部の変更になる。
- この repo は poll ごとに今の配置を書くので、一覧の間に poll を止めないと preview が `layout-auto.toml` に書かれ、別 process（SMF 選択の窓）がそれを拾う。
- 確定の前に控えないと、履歴の導入後に最初に選び直したとき元の配置を失う。外部編集は repl の「script が配置を置き換えたとき」に当たり、`scripts/e2e_dock.py` や手編集がこの経路を通る。500ms ごとに控えると、pane を動かすたびに snapshot が増える。
- 外部編集の反映は、file がもう書き換わっていて拒んでも本体と file がずれるだけで、エラーを返す先（repl の script の呼び出し元）も無い。
- 一覧中の外部編集の上に確定すると、その編集を黙って消す。
- palette の実行は既存ショートカットのキー列の再生だけなので、先に ☰ に H の入口が要る。保存先の無い起動で項目を出すと、確定しても残らない。

## 却下した案

- **履歴を共有 crate にして兄弟 repo と共用する。** 上のとおり範囲が大きい。
- **`config.toml` の `[layout]` との切替え（repl）。** この repo は `layout-auto.toml` の1方式で足りる。ADR 0049 の却下のまま残す。
- **500ms ごとの書き込みのたびに控える。** 上のとおり snapshot が増え続ける。
- **開いた時の配置を text で持ち、取消で読み直す。** focus・tile id・分割の割合の丸めが変わる。`Dock` そのものを持って戻す。

## 結果

- 履歴は自動では消えない。要らない snapshot は `layouts\` の file を手で消す。
- `layout-auto.toml` を外から書き換えるたびに snapshot が1つ増える（内容が既にあれば増えない）。
- ☰ は Library を描く間（tree を貸し出している間）に呼ばれるので、一覧は項目を押した次の frame で開く。
- headless では一覧の OS 窓の owner と × を確かめられない。実 exe で見る。
