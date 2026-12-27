# ADR 0049: 本体窓を egui_tiles の dock（tab・分割・折りたたみ・float）にする

- 状態: 採用
- 決定者: user（repl-plugin-player・audio-plugin-keyboard と同じく `egui_tiles` で pane のドッキング・tab・折りたたみを持つこと、float 窓の出し入れを両者と揃えること）。pane の切り方・最初の配置・tree の外に残す物・閉じた pane の開き方・key の送り先・保存先と外部編集の反映・`[main]` を書かないこと・Analysis の置き場所切替えを消すこと・E2E が実データ dir を控えて戻すことは AI の提案で、user が承認した
- 関連: audio-plugin-keyboard の ADR 0002、repl-plugin-player の ADR 0006・0008

## 決定

- 再生欄・Library・Routing・Analysis を `egui_tiles`（`=0.19.0`、audio-plugin-keyboard と同じ版）の pane にする。audio-plugin-keyboard の dock を移植し、pane だけ差し替える。tab の drag で分割・移動、tab の右 click で別の OS 窓（float）、float 窓の Dock button と ×（Alt+F4）で本体へ戻す。群は帯に畳める。F6 / Shift+F6 で群の間の focus、Ctrl+F6 で focus の群を畳む・開く、Ctrl+Shift+F6 で畳む群を名前で選ぶ。
- 設定エラーの帯・SMF 選択中の帯・各 browser・MML editor・help・command palette・plugin の GUI は tree の外のまま。
- Library の tab だけ × を出さない。閉じた pane は ☰ の項目で開き、Library の横（再生欄は上、他は右）に分割して置く。本体窓の大きさは変えない。
- key は今どおり窓全体で効き、pane の focus で絞らない。閉じた・tab の裏・畳んだ・別窓の pane は、その frame に本体窓で描かれなければ画面外の見えない Ui で描き、key を効かせる。
- 配置は `%LOCALAPPDATA%\cat-plugin-player\layout-auto.toml` に audio-plugin-keyboard と同じ形式（`[root]`・`[[window]]`・`folded_tabs`）で、変化があれば 500ms ごとと終了時に書く。外から書き換えると次の poll で反映する（配置の履歴・preset の一覧を開いている間はどちらも止める。ADR 0052・0053）。読めない文（`library` の無い配置を含む）は反映せず、Library pane に赤字で出す。読み書きは本体窓が出る起動だけで、読むのは `run_native` の creator。
- `[main]` は書かず、読めば読めない文として扱う。本体窓の位置と大きさは今どおり `config.toml` の `[window.main]` だけで決める。
- Analysis menu の右／下の切替えと `status.json` の `on_right` を消す。置き場所は配置が持ち、Analysis の中の並べ方は pane の幅で決める。

## 理由

- 同じ eframe・`egui_tiles` の版で動いている実装を移植するほうが、作り直すより食い違いが少ない。pane を今の固定 panel の区切りにすると、中身の描画関数を作り直さずに済む。
- browser・MML editor を pane にしないのは、SMF 選択の browser_only や常駐起動がそれらの別窓に依存し、変える範囲が大きいため。
- Library を閉じると ☰（閉じた pane を開く唯一の menu）が消えて開き直せない。
- key を focus で絞らないのは、Space・I・B・U などの今の使い勝手を変えないため。key の処理を描画関数から抜き出す案は、再生欄の key が描画の局所状態（選んだ値・drag 中か）と絡んでいて、再生欄を大きく書き直すことになるので採らなかった。
- 配置のファイルを外部編集で動かせると、CLI flag を足さずに script から操作し、同じファイルと OS 窓の一覧で結果を観測できる（`scripts/e2e_dock.py`）。
- `[main]` を書くと、user の持つ `config.toml` と本体窓の位置の正本が2つになる。`on_right` を残すと、置き場所を配置と2か所に持って食い違う。
- 読むのを creator に置くのは、起動から音が鳴るまでの経路（`restore_before_gui()` まで）に入れないため。

## 却下した案

- **audio-plugin-keyboard と同じく、key を focus の群の pane へ送る。** 上の使い勝手を変える。
- **閉じた pane を開くとき本体窓を広げる（audio-plugin-keyboard）。** あちらは固定の大きさの pad と鍵盤を潰さないために広げる。この窓は大きさ可変で、固定の大きさの部品が無い。
- **repl-plugin-player の `config.toml` の `[layout]` との切替え。** 配置の出どころの機能で、dock の仕組みには要らない。配置の履歴と preset の一覧は当初ここで却下したが、[ADR 0052](0052-layout-history.md)・[ADR 0053](0053-layout-presets-in-repo-file.md) で入れた。
- **E2E のために data dir を差し替える設定を本番に足す。** `dirs::config_local_dir` は Windows の known folder を読み、`LOCALAPPDATA` を差し替えても実 dir を指す。script が実データ dir を控えて戻すほうが小さい。

## 結果

- float 窓の × と Alt+F4 は、アプリを終わらせずその pane を本体へ戻す。
- float 窓に focus があると、本体窓の key・command palette・help は効かない（その窓の pane と menu の key だけが効く）。
- 閉じた pane も毎 frame 見えない Ui で layout される（key を持たない Analysis は除く）。
- headless では float 窓の owner と OS の × を確かめられない。実 exe の `scripts/e2e_dock.py` で見る。
- float 窓は前回の位置をそのまま使うので、画面の構成が変わると画面の外に開くことがある。
