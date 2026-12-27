# ADR 0050: CLAP の parameter 一覧を作るときに、段階値の表示文字を集めない

- 状態: 採用
- 決定者: user（audio-plugin-keyboard で Six Sines の Macro を初めて動かしたときの固まりと音切れを直すこと。表示文字の取得が原因なら UAPMD に補修を足すことを承認）。集めるのをやめ、使うときに集める形にもしないことは AI の設計
- 関連: [ADR 0003](0003-build-local-dependency-patches.md)（補修の置き方）、[ADR 0037](0037-direct-parameter-automation.md)（合成の前段の補修）、[ADR 0045](0045-patch-browser-read-latency.md)（現在値の取得を省く）、[audio-plugin-keyboard ADR 0007](../../../audio-plugin-keyboard/docs/adr/0007-macro-sweep-per-instrument.md)

## 決定

- remidy が CLAP の parameter 一覧を作るときに、段階値・列挙の parameter の表示文字を plugin から集める処理を、補修 `parameter-enum-labels` で除く。`enums()` は空になる。
- 名前・範囲・flag と、段階値を automation の対象から外す判定は残す。VST3 の一覧は変えない。
- 画面に出す値の文字は、今までどおり `uh_parameter_text` で、要るときに1つずつ plugin に聞く。

## 理由

- 一覧は main thread で作るので、その間は画面が止まる。Six Sines では約2.4秒かかり、そのほぼ全部が表示文字の取得だった。除くと 2 ms 以下になる。
- 集めた文字を読む所が、この shim を使うアプリに無い。

## 却下した案

- **使うときに初めて集める。** 読む所が無いので、使われない処理が増えるだけになる。
- **一覧を別 thread で作る。** CLAP の parameter の列挙は main thread で呼ぶ決まりになっている。

## 結果

- shim を共有する cat-plugin-player・cat-smf-editor・audio-plugin-keyboard のすべてに効く。
- `enums()` か `parameterMetadataList()` の `namedValues` を読む機能を足すときは、補修を外すか、使うときに集める形へ直す。そのままでは CLAP の選択肢が空に見える。
- 適用条件・検証・撤去条件は[補修の説明書](../../patches/uapmd/parameter-enum-labels/README.md)に置く。
