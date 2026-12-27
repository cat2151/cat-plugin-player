# ADR 0051: 画面の文字を日本語と英語の2カ国語にする

- 状態: 採用
- 決定者: user（この app を repl-plugin-player と同じく日本語・英語の2カ国語にすること、Analysis の Correlation・Lissajous・Spectrum は英語のままでよいこと）。仕組み・訳す範囲・入れない機能・catalog を読む時機・font・command palette の出し方・初回音源 dialog の言語の決め方・test の言語は AI の提案で、user が承認した。状態欄の英語を残す形（`StatusLine`）は AI の判断
- 関連: repl-plugin-player の `src/i18n.rs`、ADR 0049（dock）

## 決定

- 仕組みは repl-plugin-player と同じ。`locales/en.toml`・`locales/ja.toml`（キー = 文の flat TOML、placeholder は `{$name}`）を `include_str!` で埋め込み、`i18n::t(key)`・`i18n::render(key, values)` で引く。両 catalog のキー集合と各キーの placeholder 集合が一致することを test で保証する。
- 言語は OS の UI 言語（primary language が日本語なら ja）で決め、`--lang ja|en` で上書きする。起動中は変えない。言語の切替えの設定項目と、`%LOCALAPPDATA%` に置いた locale file で訳語を上書きする仕組み（repl の overlay）は作らない。exe がディスクの `locales/` を読む経路も作らず、文言の変更は再 build で反映する。
- catalog は起動時に parse せず、最初の `t()` で parse する。`--lang` の値だけを CLI の parse 時に控える。
- 訳すのは画面に出る文（ラベル・ボタン・menu・palette の項目・help・状態欄・app が組み立てるエラー文）。ログ・stderr・CLI の help・test の文字列・コードの識別子・`layout-auto.toml` の view 名・plugin と音色と preset の名前・下の層（OS・native host・cmrt）が返すエラー文の中身は訳さない。
- 状態欄（`App::status`）は `StatusLine` に、今の言語の文と英語の文を両方持つ。error.log への記録（`error_log::is_error`）と、各 browser の警告の行を出すかの判定は英語の文で行う。進行中の文かどうかは先頭の catalog キーで見る。
- 窓のタイトル `Browse patches`・`Browse effects`・`Browse master effects`・`Drum kits` は訳さない。
- 日本語の font は既存の `shared/japanese_font::add` を、ja のとき `dock::show` の先頭で毎 frame 呼ぶ（2回目からは読み込み済みの印を見て返る）。日本語を含む plugin 名などのための個別の `add_for_text` は残す。
- command palette は今の言語の名前だけを出し、検索は両言語の名前と検索語に掛ける。実行の再検証と履歴は項目の id で行い、名前に依らない。
- 初回音源 dialog の文（`shared/first_instrument_install/text.rs`）は locales へ寄せず shared に残し、`FirstInstrument::set_japanese` で app の言語を渡す。呼ばれなければ今までどおり OS の言語で決める。
- Analysis の `shared/correlation_ui.rs`・`lissajous_ui.rs`・`spectrum_ui.rs` の文は英語のまま。
- test は既定で en。ja の画面は test 専用の `i18n::testing::japanese(|| …)`（thread-local で言語を差し替える）の中で描いて確かめる。

## 理由

- 兄弟の app と同じ作りにすると、片方で踏んだ罠と test の形をそのまま使える。repl で動いている形を移す。
- 起動中の切替え・overlay・ディスクの `locales/` は、無くても2カ国語は成り立つ。
- catalog の parse を起動時に置かないのは、起動から音が鳴るまでの経路に音に要らない処理を足さないため。
- 状態欄を訳した文だけにすると、error.log と警告の行が英語の語（"failed" など）で失敗を拾えなくなり、ja で失敗が記録されず警告も出なくなる。失敗の種類を作る側で持つ形（enum）にすると、状態欄を作る全部の箇所と読む全部の箇所を作り直すことになる。英語の文を横に持てば、読む側の判定は今のまま英語で動く。
- 窓のタイトルは cat-smf-editor が常駐 player の窓をこの文字列で探す（cat-smf-editor の `src/player/browser_loading.rs`）。訳すと日本語の環境で窓を見つけられない。
- font は float・browser・palette の窓がすべて同じ `egui::Context` の immediate viewport で、font も読み込み済みの印も context に1つなので、1か所で足りる。
- palette の両言語の併記は読む量が倍になる。検索を両言語に掛けるのは、ja の画面でも英語の語で打って出したいため。
- 初回音源 dialog と Analysis の3ファイルは cat-smf-editor・audio-plugin-keyboard も compile する。locales へ寄せたり関数の引数を変えたりすると、兄弟 repo を同時に変えないと build が壊れる。method を1つ足すだけなら相手は変わらない。
- test を en にすると、既存の英語の assert を書き換えずに済む。

## 却下した案

- **状態欄を表示の時に英語の文から訳す（英語の型にはめて逆引きする）。** 音色名に `: ` や型と同じ語が入ると誤って当てはまり、何が出るか読めない。
- **状態欄の失敗を種類の enum で持つ。** 上のとおり変える範囲が大きい。英語の文を残す形で、ja でも error.log と警告が今と同じに動く。
- **palette で英語と日本語を併記したままにする。** 上のとおり。

## 結果

- ja で、下の層が返すエラー文（OS・native host・cmrt）は英語のまま状態欄に出る。
- `config_error`（本体窓の上の赤い帯と browser の上の帯）は表示するだけなので、今の言語の文だけを持つ。状態欄へは `StatusLine` の文の値としてだけ入れ、英語の文の外側（"saving failed" など）が error.log の判定に残るようにする。
- 新しく状態欄に文を足すときは、`StatusLine::new(キー, …)` で作り、`locales/` の両方にキーを足す（`status_line::tests::every_status_key_is_in_the_catalog` が過不足を見る）。画面に文を直書きすると `i18n::literal_tests` が落ちる。
- Analysis の3ファイルの見出しと tooltip は、ja でも英語で出る。
