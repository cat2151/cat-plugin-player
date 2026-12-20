# ADR 0038: TyrellN6とZebralette3のControl A / BをCCで自動変化させる

- 状態: 採用
- 決定者: user（Control A / Bを使うpatchがあれば、Surge XTのMacroの表示やsweepと同様にすること。Zebralette3もTyrellN6と同じくCCで動かし、Macro欄の1・2番目に出すこと）

## 決定

TyrellN6にはSurge XTのMacro 1〜8に似たControl A / Bがあり、patchによってはmodulation sourceがModWheelではなくControl A / Bになっているため、これも自動変化の対象にする。
[ADR 0036](0036-surge-xt-macro-sweep.md)のMacro欄の仕組みをそのまま使い、TyrellN6のControl AをMacro欄の1番目、Control Bを2番目に載せる。
見出しは「CC*n* Control A」「CC*n* Control B」。選択肢・ドラッグ・sweepの周期（Control Aが2.9秒、Control Bが3.7秒）・`M`キー・session保存・patch変更時に固定値を「-」へ戻す動作は、Surge XTのMacroと共通。
patchのUsage欄に`Ctrl A = bass dominator`のような説明があれば、見出しをその説明にする。

factoryの669 patch中、Control Aを使うのは33件、Control Bは7件（重複を除き38件）。
Usage欄にCtrl A / Bの説明があるpatchは、すべてこの判定でも使用と出る。

Zebralette3も同じ仕組みで出す。factoryの382 patch中、Control Aを使うのは298件、Control Bは213件で、Usage欄に説明のある297件・203件を全部含む。
Usage欄は`AT, Ctrl A = vibrato`のように、ほかの操作と並べて書かれることがあるので、`=`の左に`Ctrl A`を含む行を見出しに使う。

## Control A / BとCCの判定

stateのテキスト部（圧縮領域より前）から判定する。読む処理はplay-serverの`H2pPatch::controls`にあり、CC1の接続の判定と同じ項目の一覧を使う。
[u_he_control.rs](../../src/plugin_specific/u_he_control.rs)は、その結果をMacro欄の行に写す。

- 使用: 下の項目の値が、`#ms=`の並びで`CtrlA` / `CtrlB`を指す。どれもCLAPパラメータとして公開され、表示名で値3が`CtrlA`、4が`CtrlB`と出ることを実機で確認した。
  - PCore: `MMS1` `MMS2`（Matrix Source）、`MMVS1` `MMVS2`（Matrix ViaSrc）
  - Tyrell: `TMSrc1` `TMSrc2` `PWSrc` `FMSrc1` `FMSrc2` `ARMod`（AudioRateModSrc）
  - LFO1 / LFO2: `FMS1`、および非公開の`DMS1`
  - Zebralette3: `MM1`〜`MM6`の`Source`・`Via`（`Active=0`の行は除く）、`OSC1`の`PiMSrc`・`PosSrc`・`VolSrc`・`PanSrc`・`WidSrc`・`SpecSrc`、`MSEG1`の`MrphSrc`、`Osc1FX1`・`Osc1FX2`の`Source`、LFO1 / LFO2は上と同じ
- Zebralette3のbuild 20399が保存するstateには、`#ms=`に`CtrlC`・`CtrlD`が増える。番号は並びで変わるので、名前で判定する。C・Dを使うfactory patchは無いため、行は出さない。
- `DMS1`は値の分布がmodulation sourceの範囲と一致し、`DMS1`だけでControl Aを使うpatch（Chromium）のUsage欄が`Ctrl A = vibrato`なので含める。
- depth（`MMD1`など）が0でも使用とみなす。対応するdepth項目が確認できない項目（`ARMod`）があるため。
- CC番号: PCoreの`CtrlA=` / `CtrlB=`。実機で`CtrlA=20`に書き換えると、CC20だけでControl Aが動いた。factory presetの多くはこの行を持たず、読み込み後のstateに値が入る。
- 対象はTyrellN6 CLAP（`com.u-he.TyrellN6`）とZebralette3 CLAP（`com.u-he.Zebralette3`）で、`#AM=`がその製品のstateだけ。CCが0〜127外、行が無いときは欄を出さない。

## 判定の時期

TyrellN6とZebralette3はpatchを変えても`params.rescan`を出さない（実機でstate読み込み後も通知回数が増えない）。
そのため、アプリのBrowse patches・Favorites・Historyでpatchを変えたときは、通知を待たずに次のフレームでstateを読み直す。
TyrellN6はstateを読み込みと同時に適用するので、直後の取得で新しいpatchの値が返る。
Surge XTでもこの読み直しは行われ、前のpatchのstateを返すが、続く通知で正しいstateを読み直すため表示は変わらない。

## 却下した案

- CLAPパラメータとしてControl A / Bを直接動かす: Control A / BはCLAPパラメータとして公開されていない。
- 一定間隔でstateを読み直してTyrellN6のGUIでのpatch変更に追従する: [ADR 0036](0036-surge-xt-macro-sweep.md)と同じく、読むたびにUIスレッドを止める。

## 制限

- プラグインのGUIでpatchを変えても欄の表示・非表示とCC番号は変わらない。アプリでpatchを変えるか、選択を「-」へ変えたときに更新する。
- 「-」のときの値表示は送った値になる。Control A / Bと、ModWheelの現在値はstateのテキスト部に無いため。
- Favoriteの重複判定は、Control A / Bの値が圧縮領域にしか入らないため、[ADR 0011](0011-tyrell-n6-ui-operation-favorite-comparison.md)の比較のまま値の違いを無視する。Zebralette3では値がstateに残らない。
- VST3版は対象外。

## 検証

- 実機TyrellN6 CLAPで、Control A / BをCutoffへ割り当てたstateを読み込み、`CtrlA=20` / `CtrlB=21`から欄のCCを判定。CC20=127でControl Aだけがフィルタを開き（RMS 0.004→0.112）、CC21では変わらないこと、Control Bはその逆になること、演奏後もstateのテキスト部が変わらないことを`native_tyrell_controls_follow_their_saved_ccs`で確認。
- 実機Zebralette3 CLAPで、Control A / Bをoscillatorの音量へ割り当て、CC74・CC11がそれぞれ片方だけを動かすこと（RMS 0.086→0.26）を`native_zebralette_controls_follow_their_saved_ccs`で確認。
- 使用判定の項目・未使用・CC範囲外・他プラグイン・Usage欄の名前をunit testで確認。
