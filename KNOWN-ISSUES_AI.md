# 気づいているが直していない件（AI 記録）

- 本体窓の再生欄（Playback の tab）は中身の高さに合わせて伸びず、macro の行が多い音色では再生欄の中に縦 scroll が出る（tab の境目を drag すれば広がる）
- 別窓に出した pane（tab の右 click の Float）の窓に focus があると、本体窓の key（Space・S・B など）・command palette・help（F1）が効かない（本体窓を click すれば効く）
- SMF 選択から開いた窓と普段の本体窓を同時に開いていると、片方で pane を閉じる・動かす・畳むと、0.5 秒ほどでもう片方の配置も同じに変わる（`layout-auto.toml` を2つの process が共有する）
- `layout-auto.toml` を手で書くときに `height`・`width` を省くと、並んだ pane が全部同じ大きさになり、再生欄が本体窓の半分の高さを取る
- 保存済みの effect の plugin ファイルを別の場所へ移してから起動すると、その effect が復元待ちにならないことがある（`native_effect_routing_and_session_restore` が `moved.restoring && !moved.restore_effect.is_empty()` で落ちる。dock の変更はこの経路の行に触れていない）
- Library で、つながっている plugin の行が選択色で強調されないことがある（`native_library_rows_toggle_by_name_and_icon_and_highlight_all_connected_plugins` が落ちる。Library を dock 前の作りに戻しても同じに落ちた）
- `layout-auto.toml` に `[[window]]` だけを書き `[root]` を書かないと、本体窓が空の配置になるが、そのときの見た目と操作は確かめていない
- Altitude の画面で割り当てを大きく増やした自作の音色で、Macro の行が出ず、Macro を動かしただけの音色が別の Favorite として増えることがあるかもしれない（play-server の `AltitudeState` は factory の最長 24041 byte より長い state を読まない。それを超える自作音色があるかは確かめていない）
- Zebralette3 の画面を開いて、音を変えずに操作しただけ（tab の切り替えなど）でも、同じ音色が別の Favorite として増えることがあるかもしれない（比較から外すのは演奏で増える時計だけで、画面を開いたときに state のどこが変わるかは確かめていない）
- CC1 で回転の速さが変わるオルガンや電気ピアノ（Surge XT の `Rotary Blue`・`Glassy E-Piano`・`Trance Ground` など、Rotary Speaker と Osc Drift の計 35 音色）で、CC1 の sweep が止まったままになり、回転の速さの変化が聞けない（音程の揺れとして「音程が変わる音色」に数えている）
- CC1 を上げても音程がほとんど変わらない音色なのに、CC1 の sweep が止まったままになることがある（TyrellN6 の osc2 の FM に CC1 がつながる約 60 音色。例: `Jazz Bass`。Surge XT の `Metallic`・`FM Bass 4` など FM の比と Frequency Shifter の 11 音色、Six Sines の `CZ to DX plus MS20` など 2 音色も同じ）
- CC1 の sweep で音程がわずかに揺れて聞こえる音色がある（Vaporizer2 の `SY Sync`・`AR Dance With Me`、Apricot の `LD Bit of Brass`。10〜18 cent。Detune を音程の変化に数えていない。Glide の速さ・SoftSync・Sync・delay の時間なども数えていない）
