# ADR 0054: 音色の音量を揃え、最後に limiter を掛ける

- 状態: 採用（目標の音量・補正の範囲・ceiling は暫定値）
- 決定者: user（この app に auto gain と limiter を入れること、audio-plugin-keyboard の処理を共有のコードに移して使うこと）。掛ける位置と、kit・選択範囲の扱いは AI の設計
- 関連: audio-plugin-keyboard の ADR 0019（測り方と理由）、[0027](0027-surge-xt-effect-swap-fade.md)

## 決定

- 処理は `shared/auto_gain.rs` に置く。
- chain の出力に auto gain、limiter、effect 差し替えの fade の順に掛ける。画面の波形と spectrum は、掛けた後の音を見る。
- drum kit と、cat-smf-editor から渡された選択範囲の再生では、一番大きい音を基準に決めた gain を下げるだけにし、途中で測り直さない。

## 理由

- fade を先に掛けると、fade の途中の小さい音を音色の音量として測る。
- kit の各音や選択範囲の強弱は、測り直すと平らになる。

## 却下した案

- **音色ごとの gain を次の再生まで覚えておく。** 同じ音色を鳴らし直したときの頭も揃うが、覚える鍵と捨てる時期が要る。大きい音色は鳴った block の中で下がるので、覚えなくても轟音にはならない。
- **offline で描く測定用の音（`src/offline_render.rs`）にも掛ける。** 音色の性質を測る入力が変わる。

## 結果

- 音色や effect を替えるたびに、小さい音色は最初の1音の頭だけ小さく鳴ってから持ち上がる。
