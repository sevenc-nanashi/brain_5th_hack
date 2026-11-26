# SharpLib API 一覧（PW-H1 / V690_H1）

ROMダンプの `SHARP/SharpLib/SharpLib.bin` を対象に、公開ジャンプテーブルの全非ゼロ入口を列挙した。
**356入口（分岐346、即時return10）のうち、346入口に解析から用途・挙動を付記している（うち21入口は無効化された実装の挙動のみ）。**
これとは別に、3入口は照合した更新パッケージのカーネルでcontrol未対応のため0を返す。
全入口を掲載しているが、挙動の注記は機能・型の完全な特定を意味しない。正式なSDKの関数名・プロトタイプ一覧ではない。

- 調査日: 2026-11-26
- ROMの `version.txt`: 3.40 / PW-H1
- SharpLibのロード先: `0x84000000`
- ファイルサイズ: 1346764バイト
- SHA-256: `6cc6db061c404f938f691c462a7d2935657c4b974a7927d2fc5f9f3d8f07faa3`
- V690_H1更新パッケージ002のSharpLibと同一。別機種・別版への互換性は未確認。

## 読み方と範囲

「公開入口」は呼び出し先の実行時アドレス。「転送先」はSharpLib.bin内のファイルオフセットで、
実行時アドレスにするには `0x84000000` を加える。転送先は最初の分岐先であり、
そこからさらにサンクやカーネルへ転送する場合がある。

ファイル `0x10000..0x13fff` の4バイト境界を調べた。
非ゼロ領域は `0x10000..0x10eff` に収まり、ARMの無条件Bまたは `mov pc, lr` のみで構成される。
ゼロの隙間は呼び出し可能なAPIとして扱わず、表から除外した。
`0x14000` からは別のベクター・データ領域になる。
この表は確認できた公開ジャンプテーブルの一覧であり、全内部関数の一覧ではない。
全356行のアドレスと命令をROMから再照合し、346件の分岐先・10件の即時return、および上記SHA-256の一致を確認した。
この照合は一覧の完全性と転送先を検証するもので、推定した機能・型・安全条件の実証とは別である。

用途は既存の解析資料・Reflex実装による仮称。根拠へのリンクを各行に付けた。
用途や型が未確定の項目は、その制限を各行または詳細資料に記載する。
「即時return」は何もせず戻る命令で、戻り値を0に設定するスタブではない。

「参照例」は純正AppMain.bin 14本とDicMain.binから、
公開入口と等しい32ビット値を4バイト境界で検索した結果。
`アプリ@offset` のoffsetは参照値のファイル位置で、呼び出し命令の位置ではない。
データ中の偶然一致もありうるため、呼び出し実証とは区別する。
各入口につき異なるアプリを最大3件掲載し、残りは件数で示した。
「—」でも動的参照・間接呼び出し・非整列リテラルの可能性は残る。

## 用途が分かっている主なAPI

| 分類 | 公開入口 | 詳細 |
| --- | --- | --- |
| タスク生成 | `0x84010010`、`0x8401018c` | スタックサイズ・関数・引数を指定。後者はスタック領域も指定 |
| タスク終了待ち・後始末 | `0x840100fc`、`0x84010008`、`0x8401001c` | [タスク・同期](multithreading.md)。終了待ち、ハンドル解放、自タスク終了・削除は別操作 |
| 再帰ロック | `0x84010070`、`0x84010014`、`0x8401014c`、`0x84010150` | 初期化、Mutex削除、取得、解放 |
| 音量 | `0x84010054`、`0x840100bc` | [取得・設定](audio.md) |
| PCM再生・録音 | `0x840101d4..0x840101fc` | [音声](audio.md)。open、configure、再生・録音開始、停止、状態照会、バッファ通知 |
| 電源遷移 | `0x84010080` | [許可ビットの変更](power.md)。戻り値を使って元の状態を復元する |
| アプリ起動・終了 | `0x84010138`、`0x8401013c` | [起動・終了](app-lifecycle.md) |
| 操作バー | `0x84010640..0x84010674` | [Reflex実装](../crates/reflex/src/operation_bar.rs)・[追加API解析](sharplib-signatures.md)。内部フラグなどに未確定箇所あり |
| ダイアログ・文字列コールバック | `0x84010a00..0x84010a0c` | [表示モード・引数・結果コード](sharplib-signatures.md#モード付きgui表示の公開ラッパー)。文字幅切り替え、NULL補足文、共有contextに注意 |

具体的な型・戻り値・例外的な挙動は [機能・シグネチャ解析](sharplib-signatures.md) を参照。

## 全入口

### 0x84010000〜0x840101b8（111入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010000` | `0xe7058` | object_find(id, after)：共有GUIリスト内のID検索／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x147a4`、`SetMenu@0x615c0`、`DicMain@0x37c4f0` |
| `0x84010004` | `0x10eb8c` | ハンドルの free（0x10008と同じfree先へ転送）／[タスク・同期](multithreading.md) | `SetMenu@0x39f98`、`DicMain@0x26923c` |
| `0x84010008` | `0x10eb90` | ラッパーハンドルの free／[タスク・同期](multithreading.md) | `SetMenu@0x376a4`、`DicMain@0x15ffd4` |
| `0x8401000c` | `0x12ef9c` | int32_t event_create(uint32_t manual_reset, uint32_t initially_signaled)：イベント生成、失敗0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x376c4`、`DicMain@0x269264` |
| `0x84010010` | `0x10ea44` | create(stack_size, entry, argument) → handle / null／[タスク・同期](multithreading.md) | `SetMenu@0x3769c`、`DicMain@0x15ffc4` |
| `0x84010014` | `0x10ec58` | 内部Mutexを削除／[タスク・同期](multithreading.md) | — |
| `0x84010018` | `0xe61fc` | uint32_t display_auto_orientation_exchange(uint32_t enabled)：0で自動方向変更を抑止、非0で抑止解除。旧許可状態を0／1で返す／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2efa4`、`FirstTOEIC@0x1a77e0`、`SetMenu@0x30e24` 他1本 |
| `0x8401001c` | `0x10eba8` | 現在のタスクを終了・削除／[タスク・同期](multithreading.md) | `SetMenu@0x3b814`、`DicMain@0x15ffdc` |
| `0x84010020` | `0xf7d0c` | uint32_t setting_2_get(void)：自動電源オフ時間の取得（秒、満了時の電源移行要求から同定）／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x225234`、`SetMenu@0x3d074`、`DicMain@0x3901ec` |
| `0x84010024` | `0xe684c` | sd_card_absent()：SDカード状態0なら1、非0なら0。照会失敗も1となりうる／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x147cc`、`SetMenu@0x566a0`、`DicMain@0x21047c` |
| `0x84010028` | `0xf7e74` | uint32_t setting_4_get(void)：充電開始音の設定取得（1=入、0=切）／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0c4`、`DicMain@0x39021c` |
| `0x8401002c` | `0x10eb94` | 現在のタスクID取得／[タスク・同期](multithreading.md) | `SetMenu@0x376b4`、`DicMain@0x269244` |
| `0x84010030` | `0xe6380` | uint32_t state_1040_get(void)：STYLE処理の判定状態と入力ビットを取得。各姿勢との対応は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010034` | `0xe6288` | display_orientation_state()：表示寸法の縦横切り替えに使う状態を取得／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a77a8`、`pvss@0x2195c4`、`rekiken@0x26684` 他3本 |
| `0x84010038` | `0xf7dbc` | uint32_t setting_0_get(void)：明るさ設定の取得／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x390204` |
| `0x8401003c` | `0xf7e04` | uint32_t setting_1_get(void)：バックライト減光時間（秒）の取得／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x22522c`、`SetMenu@0x3d0b4`、`DicMain@0x390214` |
| `0x84010040` | `0xe68e8` | storage_info(path, out)：40バイトのストレージ情報。総容量・空き容量・名前・読み取り専用フラグ／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x179c0`、`SetMenu@0x56aa8`、`DicMain@0x21046c` |
| `0x84010044` | `0xf7f1c` | uint32_t setting_8_get(void)：オープニング表示設定の取得。0=表示なし、1=オートデモ、2=写真、3=所有者情報、4は未特定／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0dc`、`DicMain@0x39023c` |
| `0x84010048` | `0x13023c` | settings_record_read(record, with_extra)：384バイトの保存データを検証して取得。指定時は追加領域も確保・取得。成功0、失敗-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0ec`、`DicMain@0x390244` |
| `0x8401004c` | `0xe61f4` | platform_name()：固定文字列「i.MX7ULP」へのポインターを返す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010050` | `0xf7eac` | uint32_t setting_5_get(void)：音声再生速度の取得。1=遅く〜5=速く、3=標準／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2170a4`、`SetMenu@0x3d084`、`DicMain@0x2183fc` |
| `0x84010054` | `0xf7d64` | 音量取得 volume() → u32／[音量](audio.md) | `ATR_UG@0x2c164`、`FirstTOEIC@0x1ae1c4`、`pvss@0x218700` 他3本 |
| `0x84010058` | `0xf7ee4` | uint32_t setting_7_get(void)：マイク音量設定の取得（1..9）／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0a4`、`DicMain@0x3901fc` |
| `0x8401005c` | `0xf7e3c` | uint32_t setting_3_get(void)：本体形状に連動する表示方向切替設定の取得（1=有効、0=無効）／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0d4`、`DicMain@0x39022c` |
| `0x84010060` | `0xe6910` | storage_id_text(path, out)：ストレージ識別情報の16進8文字、出力9バイト必要／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x210484` |
| `0x84010064` | `0x12ef08` | state_snapshot4(out)：電源・電池フラグと電圧から求めた段階値を各16ビットで取得。個別ビットに未確定箇所あり／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2f034`、`FirstTOEIC@0x1b17bc`、`pvss@0x217104` 他4本 |
| `0x84010068` | `0x13157c` | int32_t clock_get(ClockFields *out)：16バイトの本体日時取得／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0xa18a8`、`FirstTOEIC@0x1a5884`、`rekiken@0x1f864` 他3本 |
| `0x8401006c` | `0xe63c0` | uint32_t scheduler_counter(void)：ミリ秒単位のソフトウェアカウンター下位32ビット、初期設定は10ms刻み／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2ef9c`、`pvss@0x2121cc`、`rekiken@0x265bc` 他3本 |
| `0x84010070` | `0x10ec18` | 再帰ロック用の12バイト状態を初期化／[タスク・同期](multithreading.md) | `DicMain@0x26924c` |
| `0x84010074` | `0xe688c` | notify_app_launched()：起動完了通知（slot=0）とログ出力、常に1／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010078` | `0x12f048` | diagnostic_printf(format, ...)：256バイト領域へ無制限に整形。このsystemでは出力せず0を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x41124`、`DicMain@0x2ae550` |
| `0x8401007c` | `0xe7214` | message_post(kind, param, data0, data1)：PEGメッセージ送信要求／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010080` | `0xe6198` | 電源遷移許可ビットの変更 power_mask(mask, enable) → 変更前の該当ビット／[電源](power.md) | `ATR_UG@0x2c14c`、`FirstTOEIC@0x1a77c8`、`rekiken@0x26614` 他3本 |
| `0x84010084` | `0x12f018` | uint32_t event_reset(int32_t id)：信号解除、成功1／失敗0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x376d4`、`DicMain@0x269274` |
| `0x84010088` | `0x10eadc` | int32_t task_resume(TaskHandle *handle)：中断解除、解除前の中断回数または-1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x15ffcc` |
| `0x8401008c` | `0xf7f38` | common_settings_flush()：共通設定領域512バイトをeMMCのセクター0x10へ保存／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x37ce34` |
| `0x84010090` | `0xe68b4` | storage_reinitialize(path)：パーティションとFAT形式を作り直すフォーマット。接頭辞で対象デバイスを選ぶ、データ変更あり／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x180c0`、`DicMain@0x210474` |
| `0x84010094` | `0xf7cf0` | uint32_t setting_2_set(uint32_t value)：自動電源オフ時間の変更（秒）、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x22527c`、`SetMenu@0x3d06c`、`DicMain@0x3901e4` |
| `0x84010098` | `0xf7e58` | uint32_t setting_4_set(uint32_t value)：充電開始音の設定変更（1=入、0=切）、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0cc`、`DicMain@0x390224` |
| `0x8401009c` | `0x12ef38` | clock_mode_exchange(value)：下位24ビットのモードでクロック制御値を更新。bit28は強制再設定。旧モードを返す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840100a0` | `0xe6238` | display_orientation_set(angle)：0または270を保存して更新通知。旧方向を返し、範囲外は-1／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1b84ac`、`pvss@0x2140b8`、`PCConnect@0x14794` 他2本 |
| `0x840100a4` | `0x12f028` | uint32_t event_set(int32_t id)：信号設定、成功1／失敗0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x376dc`、`DicMain@0x26927c` |
| `0x840100a8` | `0xf7da0` | uint32_t setting_0_set(uint32_t value)：明るさ設定の変更、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0ac`、`DicMain@0x39020c` |
| `0x840100ac` | `0xf7dd8` | uint32_t setting_1_set(uint32_t value)：バックライト減光時間（秒）の変更、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x225274`、`SetMenu@0x3d0bc`、`DicMain@0x3901dc` |
| `0x840100b0` | `0xf7f00` | uint32_t setting_8_set(uint32_t value)：オープニング表示設定の変更、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0e4`、`DicMain@0x3901d4` |
| `0x840100b4` | `0x1303b4` | settings_record_write(record, use_extra)：署名・チェックサムを更新して保存。入力構造体も変更する。成功0、失敗-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0f4`、`DicMain@0x39024c` |
| `0x840100b8` | `0xf7e90` | uint32_t setting_5_set(uint32_t value)：音声再生速度の変更（1..5）、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x21211c`、`SetMenu@0x3d08c`、`DicMain@0x2183dc` |
| `0x840100bc` | `0xf7d28` | 音量設定 set_volume(value) → u32／[音量](audio.md) | `ATR_UG@0x2c16c`、`FirstTOEIC@0x1ae1bc`、`pvss@0x21212c` 他3本 |
| `0x840100c0` | `0xf7ec8` | uint32_t setting_7_set(uint32_t value)：マイク音量設定の変更（1..9）、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d054`、`DicMain@0x3901cc` |
| `0x840100c4` | `0xf7e20` | uint32_t setting_3_set(uint32_t value)：本体形状に連動する表示方向切替設定の変更、変更前の取得値を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x39f90`、`DicMain@0x390234` |
| `0x840100c8` | `0x131558` | int32_t clock_set(const ClockFields *value)：本体日時設定。本版は変更後も-1を返す経路あり／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d0fc`、`DicMain@0x390254` |
| `0x840100cc` | `0xe70a0` | object_282_control(mode)：電池・給電状態表示（固定ID 0x282）を制御、以前のstatus bit0を返す／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x26928c` |
| `0x840100d0` | `0xe70ec` | object_281_control(mode)：シフト表示（固定ID 0x281）を制御、負数は状態取得のみ／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840100d4` | `0xe63bc` | int32_t task_delay(uint32_t duration_ms)：ミリ秒指定のタスク遅延待ち、初期設定は10ms刻み。0xffffffffは無限待ちにならない／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2ef84`、`pvss@0x2156a4`、`rekiken@0x1f79c` 他2本 |
| `0x840100d8` | `0x10eb2c` | int32_t task_suspend(TaskHandle *handle)：中断、要求前の中断回数または0／-1（詳細参照）／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x269234` |
| `0x840100dc` | `0xe6140` | uint32_t auto_off_timer_refresh_request(void)：自動電源オフの期限再設定通知／[電源](power.md) | `FirstTOEIC@0x1b17c4`、`SetMenu@0x3d064`、`DicMain@0x7cf4ac` |
| `0x840100e0` | `0xe61c4` | power_event_request(event)：0は0x102に置換して電源イベントを要求。戻り値1は電源遷移成功を示さない／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x214078`、`PCConnect@0x1479c`、`SetMenu@0x2ed98` 他1本 |
| `0x840100e4` | `0xe6950` | state_1000_request(flags)：0x40/0x100/0x200を共有状態のbits0..2へ変換し通知。既存値は置換／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3b834` |
| `0x840100e8` | `0xe665c` | touch_calibration_sample(index, x, y)：各点25サンプルのうち最後の15個を平均し、次点通知を送る／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x4981c` |
| `0x840100ec` | `0xe6594` | touch_calibration_end(save)：校正を終了し共有状態を解放。非0は保存、0は保存済み値の復元。常に0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x497b4` |
| `0x840100f0` | `0xe6414` | touch_calibration_begin(first_point)：4点校正を開始。最初の表示座標を出力し共有152バイト状態を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5dd48` |
| `0x840100f4` | `0xe616c` | uint32_t power_timers_refresh_request(void)：減光・自動電源オフの期限再設定通知／[電源](power.md) | `ATR_UG@0x2c15c`、`FirstTOEIC@0x1b1220`、`PCConnect@0x19c38` 他2本 |
| `0x840100f8` | `0x12eff0` | uint32_t event_wait(int32_t id, int32_t timeout_ms)：0指定は即時判定、-1は期限なし。成功0、全エラー0x102／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x376cc`、`DicMain@0x26926c` |
| `0x840100fc` | `0x10ebac` | int32_t task_wait(TaskHandle *handle, uint32_t timeout_ms)：状態照会失敗で0、待機予算消費で-1。実時間の上限ではない／[タスク・同期](multithreading.md) | `SetMenu@0x376ac`、`DicMain@0x15ffe4` |
| `0x84010100` | `0xe746c` | debug_puts(text)：NUL終端文字列を同期デバッグ出力、改行追加なし／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2ee60`、`FirstTOEIC@0x1aa46c`、`pvss@0x219478` 他4本 |
| `0x84010104` | — | 即時return（mov pc, lr） | — |
| `0x84010108` | `0xe3248` | region_at(region, offset)：範囲検査付きアドレス取得、終端位置も許可／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x21df44`、`SetMenu@0x4db70`、`DicMain@0x4790a8` |
| `0x8401010c` | — | 即時return（mov pc, lr） | — |
| `0x84010110` | `0x1314f0` | ramdisk_format_mount(index, memory, byte_size)：メモリーディスクを登録・初期化しRDn:へマウント。index=0は固定領域を使用／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a77a0`、`rekiken@0x265f4`、`DicMain@0x3d5740` |
| `0x84010114` | `0x13151c` | ramdisk_unmount(index)：アンマウント後、成否にかかわらずメモリーディスク登録を解除／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a77d8`、`rekiken@0x2661c`、`DicMain@0x3d5748` |
| `0x84010118` | — | 即時return（mov pc, lr） | — |
| `0x8401011c` | `0xf7fc0` | uint16_t *str16_concat(uint16_t *dst, const uint16_t *src)：連結、容量検査なし／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x7e648`、`DicMain@0x22da80` |
| `0x84010120` | `0xf7ff4` | int32_t str16_compare(const uint16_t *a, const uint16_t *b)：辞書順比較、-1/0/1／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a58cc`、`DicMain@0x1d4624` |
| `0x84010124` | `0xf7fa0` | uint16_t *str16_copy(uint16_t *dst, const uint16_t *src)：終端込みコピー、容量検査なし／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x785b8`、`FirstTOEIC@0x1a584c`、`rekiken@0x1f82c` 他2本 |
| `0x84010128` | `0xf7f80` | uint32_t str16_len(const uint16_t *s)：0終端16ビット文字列長／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x785b0`、`FirstTOEIC@0x1df130`、`rekiken@0x778f0` 他2本 |
| `0x8401012c` | `0xf805c` | int32_t str16_compare_n(const uint16_t *a, const uint16_t *b, uint32_t count)：上限付き比較、先読みあり／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x74580`、`DicMain@0x228254` |
| `0x84010130` | `0xe6978` | uint32_t reset_flags(void)：起動時に抽出したリセット関連フラグを取得。0x01／0x40／0x80の原因名は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010134` | `0x12f044` | int32_t event_delete(int32_t id)：イベント削除、カーネル戻り値／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x376e4`、`DicMain@0x269284` |
| `0x84010138` | `0xe69f4` | アプリ起動（Presentation、実行パス、引数、スロット）／[起動・終了](app-lifecycle.md) | `DicMain@0x3d5750` |
| `0x8401013c` | `0xe6bdc` | 実行パスを使ったアプリ終了通知／[起動・終了](app-lifecycle.md) | `ATR_UG@0x2c13c`、`FirstTOEIC@0x1a7780`、`pvss@0x21210c` 他3本 |
| `0x84010140` | `0xe72bc` | message_find(out, target, first_kind, last_kind, remove)：キュー検索、remove=1のみ除去／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2f01c`、`DicMain@0x250dc0` |
| `0x84010144` | `0xe72f8` | message_purge(target, kind, param)：条件付きキュー削除、本版は常に1を返す／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x22526c`、`PCConnect@0x15a64`、`SetMenu@0x30e44` 他1本 |
| `0x84010148` | `0xe6994` | uint32_t reset_key_state(void)：起動時のキー判定。1=特定の3キー、2=電源キー単独、0=該当なし・失敗等／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x40bd34` |
| `0x8401014c` | `0x10ec7c` | 所有タスクIDと再帰回数を管理してロック／[タスク・同期](multithreading.md) | `DicMain@0x269254` |
| `0x84010150` | `0x10ecc8` | 再帰回数が0になったときアンロック／[タスク・同期](multithreading.md) | `DicMain@0x26925c` |
| `0x84010154` | `0xe6ca8` | path_parent_or_sys(path, out)：ROM:はSYS:\へ置換。それ以外は末尾を除いて最後の\までを残す。容量引数なし／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2ee58`、`FirstTOEIC@0x1aa464`、`rekiken@0x2290c` 他1本 |
| `0x84010158` | `0xe716c` | message_broadcast(message)：対象リストへ送信し下位処理の非0応答件数を返す。格納成功の保証なし、sourceが先頭なら自身にも送信／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21db08` |
| `0x8401015c` | `0xe6d2c` | system_sound_request(mode, target)：システム音を非同期要求。1=内蔵音、2=alarm、3=charge、4=charge_err。再生成功は保証しない／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010160` | `0xe63dc` | uint64_t hardware_counter(void)：ハードウェアカウンター取得、32ビット版とは別系統／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0xa18a0`、`FirstTOEIC@0x1ebbb0`、`rekiken@0x84334` 他2本 |
| `0x84010164` | `0xe69c0` | app_slots_reset()：12スロットの管理領域を消去して通知（文字列の解放・アプリ終了処理なし）／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x548564` |
| `0x84010168` | `0xe6bc0` | app_slot_has_path(slot)：パス欄の非NULL判定（実行中の保証なし、範囲検査なし）／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x381f64` |
| `0x8401016c` | `0xe6d54` | usb_storage_start(path)：USBマスストレージの対象選択と開始要求／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x15a74`、`SetMenu@0x615c8` |
| `0x84010170` | `0xe6db4` | usb_storage_stop()：USBマスストレージの停止要求、完了待ちは行わない／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x15a7c`、`SetMenu@0x615b8` |
| `0x84010174` | `0x131620` | version_info(out)：80バイトの機種・構成別版数・合算版数を取得。常に0を返し失敗を報告しない／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3d104`、`DicMain@0x39025c` |
| `0x84010178` | `0xe6de0` | slot_addresses(slot, first, second)：スロットのアドレス対を取得、未対応は0出力／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x21219c`、`DicMain@0x3d5768` |
| `0x8401017c` | `0xe62a4` | display_is_not_480x320()：480×320または320×480なら0、それ以外1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x54858c` |
| `0x84010180` | `0xe6310` | display_set_large(large)：480×320／800×480へ寸法状態を変更、変更前の分類を返す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010184` | `0xe6e44` | graphics_control(command)：20バイトの操作指定。Nano2D描画・共有設定・バッファ確保／解放。戻り値は処理成功を保証しない／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010188` | `0xe6e70` | uint32_t setting_11_set(uint32_t value)：STYLE連動の点灯・消灯と保存設定からの明るさ更新を抑止。下位1ビットを保存し、以前の値を返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x615d0` |
| `0x8401018c` | `0x10e9ac` | 上記にスタック領域ポインターを加えた4引数版／[タスク・同期](multithreading.md) | `DicMain@0x26922c` |
| `0x84010190` | `0xe6ea8` | uint32_t backlight_dim_inhibit_exchange(uint32_t value)：非0でタイマー減光を抑止、0で解除。旧抑止状態を0／1で返す／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21db10` |
| `0x84010194` | `0xe45d8` | font_state_create(index)：7種の共有フォントに対応する描画状態を生成／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010198` | `0xe4620` | font_state_destroy(font)：フォント描画状態を解放／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x8401019c` | `0xe4648` | font_set_size(font, size)：サイズ設定、旧サイズを返す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101a0` | `0xe4734` | font_set_colors(font, color1, color2, old_color1, old_color2)：色・256段階の補間表を設定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101a4` | `0xe4864` | font_update_flags(font, set_bits, clear_bits)：マスク内の描画フラグを変更／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101a8` | `0xe4890` | font_set_target(font, pixels, width, height)：16ビット画素の描画先を設定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101ac` | `0xe5f24` | font_text_width(font, text, byte_length)：フォントに基づく文字列幅の計算／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101b0` | `0xe5b70` | font_draw_text(font, x, y, text, byte_length)：文字列を描画し横方向の到達位置を返す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101b4` | `0xe458c` | font_face_open(index)：登録済みメモリーフォントから本体ハンドル生成、番号の範囲検査なし／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840101b8` | `0xe45d4` | font_face_close(face)：フォント本体の参照を解放、成功0／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x840101d4〜0x84010348（94入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x840101d4` | `0x12ecb4` | open(mode) → handle、失敗時 null／[音声](audio.md) | `ATR_UG@0x3dd4c`、`FirstTOEIC@0x1b1248`、`pvss@0x22525c` 他3本 |
| `0x840101d8` | `0x12ecfc` | close(handle)／[音声](audio.md) | `ATR_UG@0x3dd34`、`FirstTOEIC@0x1b1240`、`pvss@0x214050` 他3本 |
| `0x840101dc` | `0x12ed2c` | configure(handle, config)／[音声](audio.md) | `ATR_UG@0x3dd54`、`FirstTOEIC@0x1b1250`、`pvss@0x225264` 他3本 |
| `0x840101e0` | `0x12ed64` | 再生開始(handle)／[音声](audio.md) | `ATR_UG@0x3dd6c`、`FirstTOEIC@0x1b1230`、`pvss@0x22524c` 他2本 |
| `0x840101e4` | `0x12ed98` | 録音開始(handle)／[音声](audio.md) | `ATR_UG@0x3dd5c`、`SetMenu@0x7f4dc`、`DicMain@0x250dc8` |
| `0x840101e8` | `0x12edcc` | 停止要求(handle)／[音声](audio.md) | `pvss@0x225254`、`DicMain@0x216444` |
| `0x840101ec` | `0x12ee00` | 停止要求と待機(handle)／[音声](audio.md) | `ATR_UG@0x3dd3c`、`FirstTOEIC@0x1b1238`、`pvss@0x214048` 他2本 |
| `0x840101f0` | `0x12ee34` | seek(handle, position, flags)／[音声](audio.md) | `pvss@0x225244`、`DicMain@0x21645c` |
| `0x840101f4` | `0x12ee5c` | status(handle, out)／[音声](audio.md) | `ATR_UG@0x3dd44`、`FirstTOEIC@0x1b1228`、`pvss@0x22523c` 他1本 |
| `0x840101f8` | `0x12ee94` | 再生バッファ補充(handle, index, length)／[音声](audio.md) | `ATR_UG@0x3dd74` |
| `0x840101fc` | `0x12eee0` | 録音バッファ処理完了通知(handle, index, 第3引数)／[音声](audio.md) | `ATR_UG@0x3dd64`、`SetMenu@0x7f354`、`DicMain@0x7d89e8` |
| `0x84010200` | `0xe2080` | text_code_lookup(code, variant, table_id, out_codes, out_attribute1, out_attribute2)：ROM表から描画用コード・属性を取得。成功0／対応外1／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2170f4`、`SetMenu@0x30e64`、`DicMain@0x2ed884` |
| `0x84010204` | `0xea970` | uint32_t text_code_width(selector, high, low)：文字の進み幅。high非0では選択値ごとの固定幅／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a88b4`、`rekiken@0x1ba60` |
| `0x84010208` | `0xec1f8` | text_internal_width(selector, high, low)：内部コードの文字幅。共有設定により計測・キャッシュまたは幅表を使用／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2c880`、`DicMain@0x404660` |
| `0x8401020c` | `0xec4c0` | text_extended_width(selector, kind, high, low)：拡張種別付きコードの幅。共有設定により計測または種別別の幅選択／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x1ba68`、`SetMenu@0x2c870`、`DicMain@0x404658` |
| `0x84010210` | `0xec758` | multibyte_code_to_internal(high, low, option, kind)：Shift_JIS系1文字を内部コードへ変換、成功0／非対応1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x4cf3c0` |
| `0x84010214` | `0xed3c0` | code_pair_convert_special(high, low, option, kind)：5件の特殊対応付きコード変換。特殊対応時はkindを変更しない／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x218434` |
| `0x84010218` | `0xed468` | internal_code_to_multibyte(high, low)：内部コード1文字をShift_JIS系へ変換、成功0／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x259fd4` |
| `0x8401021c` | `0xf1fa8` | is_extended_code_prefix(code)：0x7e69〜0x7e6fなら1。純正アプリの4バイト文字判定／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5a510`、`DicMain@0x259fbc` |
| `0x84010220` | `0xf1fc4` | extended_code_to_bytes(kind, high, low)：対応する拡張文字をSHIFT_JISX0213の2バイトへ変換。成功0、範囲外1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x259fcc` |
| `0x84010224` | `0xf2278` | uint32_t *text_state_read(uint32_t *out)：文字処理の共有値をコピーしてoutを返す。文字列描画経路では終了x座標／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e84`、`DicMain@0x48a7cc` |
| `0x84010228` | `0xf235c` | text_escaped_draw_limited(resource, x, y, max_width, text, byte_length)：$hh／$S／$G／$Jを解釈して幅制限付き描画／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x48a7d4` |
| `0x8401022c` | `0xf27cc` | text_escape_read(kind, high, low, cursor, remaining)：$付き文字コード表記を読む。消費バイト数を返しcursorを更新／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x4cf3c8` |
| `0x84010230` | `0xf3354` | text_record_measure_failed(resource, record36)：1要素の幅計測後、結果の最上位ビットを返す。通常成功0／失敗1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2ed88c` |
| `0x84010234` | `0xf3f48` | text_state_exchange(value)：文字処理用共有値を交換し、非0判定をcontrolへ転送／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30df4`、`DicMain@0x148998` |
| `0x84010238` | `0xf3f6c` | text_state_get()：文字処理用共有値を取得／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e1c`、`DicMain@0x1489a8` |
| `0x8401023c` | `0xf3f78` | text_backend_exchange(value)：文字処理の分岐に使う共有値を交換／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x303aec` |
| `0x84010240` | `0xf47b8` | shared_word_3203c_set(value)：共有32ビット値を保存。値の用途・正式な戻り型は不明／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010244` | `0xf67e4` | text_utf16_draw(resource, x, y, text, unit_count, option, mode)：長さ付きUTF-16描画。終了xを共有値へ保存／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21841c` |
| `0x84010248` | `0xf6920` | text_utf16_unit_draw(resource, x, y, packed_units, option, mode)：UTF-16単文字を描画。文字置換と色・背景モードの変更あり／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x1dd450` |
| `0x8401024c` | `0xf69d4` | text_utf16_unit_width(selector, packed_units, option, mode)：UTF-16単文字の幅。サロゲート2要素は32ビットに格納／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x1489b0` |
| `0x84010250` | `0xf6a5c` | str16_to_sjis(dst, src)：16ビット文字列をShift_JIS系へ変換、未対応は空白／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2f024`、`FirstTOEIC@0x1a5774`、`rekiken@0x1f7fc` 他2本 |
| `0x84010254` | `0xf6ab0` | sjis_to_str16(dst, src)：Shift_JIS系を16ビット文字列へ変換／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2c18c`、`FirstTOEIC@0x1addfc`、`rekiken@0x265dc` 他2本 |
| `0x84010258` | `0xf6bd4` | draw_colors_set(resource, color_a, color_b, extra)：最大10件の共有表に色と追加値を登録／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x78588`、`SetMenu@0x2c1e4`、`DicMain@0x1dd3f8` |
| `0x8401025c` | `0xf6d38` | draw_colors_get(resource, out_a, out_b, out_extra)：登録色と追加値を取得／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2c1dc`、`DicMain@0x1dd3f0` |
| `0x84010260` | `0xf7034` | draw_pixels1_bw(target, unused, x, y, width, height, pixels)：1 bppを白黒描画。描画先の色設定変更が残る／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2eb9b0` |
| `0x84010264` | `0xf71a4` | draw_pixels16(resource, x, y, width, height, pixels)：16 bpp画素の描画／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e54`、`DicMain@0x2eb9c0` |
| `0x84010268` | `0xf71e4` | draw_pixels16_with_color(..., color)：カラーキー付き16 bpp描画。colorをRGB565へ変換した値と一致する画素は転送しない／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e5c`、`DicMain@0x2eb9b8` |
| `0x8401026c` | `0xf7360` | draw_rect_xor_filtered(resource, unused, x, y, width, height)：特定色を除いて画素をXOR／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2c1ec`、`DicMain@0x3c2624` |
| `0x84010270` | `0xf7640` | draw_rect_checker(resource, x, y, width, height)：市松模様に色を置く。返値はheight／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x24c6c8` |
| `0x84010274` | `0xf7654` | draw_rect_fill(resource, unused, x, y, width, height, use_color_a)：登録色A/Bで矩形を塗りつぶす／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x26674`、`SetMenu@0x2c858`、`DicMain@0x1dd430` |
| `0x84010278` | `0xf7750` | draw_colors_reset(resource)：登録色をA=0、B=0xffff、extra=0へ戻す／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x22825c` |
| `0x8401027c` | `0xf788c` | draw_image16_header(resource, x, y, image)：15ビット幅・高さヘッダー付き16 bpp画像の描画／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x147c4`、`DicMain@0x218414` |
| `0x84010280` | `0xf78c4` | image_data_by_id(id)：内蔵画像ヘッダーへの借用ポインターを取得。未登録IDは系統の先頭画像／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x147bc`、`SetMenu@0x30e4c`、`DicMain@0x218404` |
| `0x84010284` | `0xf7a5c` | draw_pixels16_read(resource, x, y, width, height, out)：矩形の16ビット画素を取得、成功0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e74`、`DicMain@0x2c582c` |
| `0x84010288` | `0x11ff28` | image_resources_acquire(path_hint)：共有画像領域の初期化・参照数加算。この版は固定ROMパス／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x22ec34`、`PCConnect@0x145dc`、`SetMenu@0x497ec` 他1本 |
| `0x8401028c` | `0x11ffbc` | font_resources_acquire(path_hint)：共有フォント領域・文字参照表の初期化と参照数加算／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x54853c` |
| `0x84010290` | `0x120028` | font_region_data(out)：共有フォント領域の先頭を借用。非NULLなら1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x548544` |
| `0x84010294` | `0xf7b9c` | code_remap_a(high, low, kind)：文字コード・種別を表Aで置換、成功1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2ed894` |
| `0x84010298` | `0xf7bc0` | code_remap_b(high, low, kind)：文字コード・種別を表Bで置換、成功1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2ed89c` |
| `0x8401029c` | `0x10bf28` | overlay_state_get(out)：カーソルと推定される共有描画状態を20バイト構造体へ取得／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x484aa0` |
| `0x840102a0` | `0x10bf60` | overlay_state_set(state)：共有描画状態を復元しflagsに応じて表示動作を開始／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x484aa8` |
| `0x840102a4` | `0x10bfd8` | overlay_suspend()：共有描画動作を停止し、以前のflagsを返す／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2f4`、`DicMain@0x26ed54` |
| `0x840102a8` | `0x10bff8` | overlay_resume(flags)：bit7が1なら共有描画動作を再開／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2fc`、`DicMain@0x26ed4c` |
| `0x840102ac` | `0x10c418` | uint32_t overlay_color_exchange(uint32_t color)：共有描画色の下位16ビットを交換し、旧値を返す／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x303b04` |
| `0x840102b0` | `0x10c42c` | uint32_t overlay_update_exchange(uint32_t enabled)：共有更新許可の下位8ビットを交換。更新条件は値が1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x303b0c` |
| `0x840102b4` | `0xf3bd0` | text_records36_draw(resource, x, y, records36, count, color1, color2, background_option, reserved)：同一フォントで列を描画。成功側0／失敗1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x47e76c` |
| `0x840102b8` | `0xf3704` | text_record36_draw(resource, x, y, record36, color1, color2, background_option, reserved)：RGB565色指定で描画。成功側0／失敗1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e6c`、`DicMain@0x47e774` |
| `0x840102bc` | `0xe9b30` | text_extended_code_draw(resource, x, y, kind, high, low, glyph_shift_x, glyph_shift_y)：拡張独自コードを描画。種別・selectorで分岐、一部描画無効／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a4ec4`、`rekiken@0x1bad0`、`SetMenu@0x2c868` 他1本 |
| `0x840102c0` | `0xe4250` | display_metric(key)：表示分類・向きに応じた寸法、6キー対応／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x840102c4` | `0xe3700` | draw_resource_create(owner, width, height, metadata)：内部画像を所有するリソース生成。metadataはRGB565カラーキーと制御ビット／[機能・シグネチャ](sharplib-signatures.md) | `PCConnect@0x1473c`、`SetMenu@0x2c1c4`、`DicMain@0x2673d0` |
| `0x840102c8` | `0xe3b94` | draw_resource_prepare(resource, rect)：owner・矩形・IDを描画準備処理へ渡す／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x78580`、`FirstTOEIC@0x1a57a4`、`rekiken@0x1f7c4` 他3本 |
| `0x840102cc` | `0xe3c3c` | draw_rect_copy(dst, x, y, width, height, src, src_x, src_y)：画像矩形を転送。通常1／NULL入力0、部分コピーの座標計算に注意／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a583c`、`rekiken@0x1f81c`、`SetMenu@0x30e3c` 他1本 |
| `0x840102d0` | `0xe35c0` | draw_resource_create_from(source, width, height)：ownerと画像フラグbit4を引き継いで生成／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a57bc`、`rekiken@0x1f7cc`、`SetMenu@0x30e34` 他1本 |
| `0x840102d4` | `0xe3b58` | draw_resource_image(resource)：画像ポインター取得／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x1f7d4`、`SetMenu@0x30e8c`、`DicMain@0x2c580c` |
| `0x840102d8` | `0xe39f4` | draw_resource_destroy(resource)：描画リソース管理領域を破棄／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x785a0`、`FirstTOEIC@0x1a57c4`、`rekiken@0x1f7dc` 他3本 |
| `0x840102dc` | `0xe398c` | draw_resource_wrap(owner, id)：60バイトの描画リソース管理領域を生成／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a57cc`、`rekiken@0x1f7e4` |
| `0x840102e0` | `0xe39f0` | draw_resource_destroy_arg2(unused, resource)：第2引数を破棄／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a57dc`、`rekiken@0x1f7ec` |
| `0x840102e4` | `0xe34fc` | image16_create(width, height, pixels)：16ビット画像管理領域生成／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x1dd440` |
| `0x840102e8` | `0xe7984` | text_style_set(resource, selector, option, flags, color_a, color_b, extra)：描画先の文字設定と色を登録。保持上限10件／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x78590`、`FirstTOEIC@0x1a4eb4`、`rekiken@0x1bac0` 他3本 |
| `0x840102ec` | `0xe8424` | text_internal_draw_limited(resource, x, y, max_width, text, byte_length)：独自コード列を幅制限・省略付きで描画。境界計算に注意／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x218424` |
| `0x840102f0` | `0xe338c` | object_rect(object, out)：矩形を排他的な右端・下端へ変換／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2cc`、`DicMain@0x2b5220` |
| `0x840102f4` | `0xe7b50` | text_multibyte_draw_limited(resource, x, y, max_width, text, byte_length)：1／2バイト混在列を幅制限・省略付きで描画／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x78598`、`FirstTOEIC@0x1a4ebc`、`PCConnect@0x147b4` 他2本 |
| `0x840102f8` | `0xe82a8` | text_internal_draw(resource, x, y, text, byte_length)：2／4バイト独自コード列を描画。長さは符号付き16ビット、共有状態を変更／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x252420` |
| `0x840102fc` | `0xe3290` | draw_resource_transfer(target, source)：画像と左上座標を描画系へ転送／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x2667c`、`PCConnect@0x1476c`、`SetMenu@0x2c1d4` 他1本 |
| `0x84010300` | `0xe8704` | text_multibyte_code_draw(resource, x, y, high, low, glyph_shift_x, glyph_shift_y)：入力コードを内部コードへ変換して1文字描画／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x1bab8`、`DicMain@0x24c6d0` |
| `0x84010304` | `0xe9068` | text_internal_code_draw(resource, x, y, high, low, glyph_shift_x, glyph_shift_y)：独自コード1文字を描画。末尾2引数は字形内シフト（経路により無視）、一部経路は描画無効／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x1bac8`、`PCConnect@0x15a6c`、`SetMenu@0x2c878` 他1本 |
| `0x84010308` | `0xe3aa0` | draw_resource_exchange18(resource, value)：色color2（内部+0x18）を交換／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x252428` |
| `0x8401030c` | `0xe7dac` | text_multibyte_draw_marked(resource, x, y, max_width, text, byte_length)：特殊マーカーを10ドット空け、幅制限・省略付きで描画／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010310` | `0xe33d4` | object_local_rect(object, out)：原点(0,0)の幅・高さ領域を取得／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2c4`、`DicMain@0x2b5208` |
| `0x84010314` | `0xe38f8` | draw_resource_wrap_image(owner, image)：画像記述子をコピー、画素は借用／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010318` | `0xe3430` | image1_create(width, height, pixels)：1ビット画像管理領域生成／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2c581c` |
| `0x8401031c` | `0xe4328` | draw_scaled_copy(dst, x, y, width, height, src, src_x, src_y, src_width, src_height)：矩形を別寸法へ変換して描画／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2eb40`、`DicMain@0x1dd428` |
| `0x84010320` | `0xf65d4` | text_utf16_draw_ellipsis(resource, x, y, text, width_limit, option, mode)：幅制限付きUTF-16描画。必要ならU+2026へ置換／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010324` | `0xe7a40` | uint32_t text_selector_get(resource)：文字寸法の選択値を取得。未登録0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010328` | `0xf6b0c` | text_utf16_width(selector, text, option, mode)：UTF-16文字列の幅合計の下位16ビット。サロゲートの検証なし／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x8401032c` | `0xe3a90` | draw_resource_exchange10(resource, value)：色color1（内部+0x10）を交換／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2c5824` |
| `0x84010330` | `0xe37f0` | draw_resource_create_aligned(owner, width, height, metadata, extra)：内部画像の幅を8単位に切り上げて生成／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010334` | `0xe3adc` | draw_resource_measure(resource, text, byte_length, out)：幅・高さを計測、負値の長さ指定に注意／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010338` | `0xf311c` | text_records32_measure(resource, records32, count)：32バイト文字レコード列の幅を計測・保存。合計幅／失敗-1／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x8401033c` | `0xf3368` | text_records_measure(resource, records36, count)：文字レコード列の幅を計測・保存。合計幅／失敗-1、部分更新あり／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x47e77c` |
| `0x84010340` | `0xf40cc` | uint32_t text_nominal_size(selector)：文字選択値ごとの固定寸法。未対応0、共有状態への依存なし／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010344` | `0xf6b6c` | text16_map_bytes(dst, src)：外部表で16ビット文字列をバイト列へ変換。未対応要素は省略、通常戻り値0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010348` | `0xe4454` | draw_resource_id(resource)：内部IDの絶対値を取得／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010400〜0x84010400（1入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010400` | `0x132670` | uint32_t api_10400_zero(void)：引数・メモリーを参照せず常に0を返す。正式用途は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010440〜0x84010464（10入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010440` | `0xe67e8` | uint32_t touch_calibration_reset_saved(void)：タッチ校正係数を初期値へ戻して設定ID 9へ保存。最後のcontrol結果を返す／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x546398` |
| `0x84010444` | `0xe7310` | notify_broadcast(source, param, data0)：kind=0x10eの複数送信、下位処理が1件以上非0なら1。格納成功の保証なし／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x3d5760` |
| `0x84010448` | `0xe7364` | notify_2a0(source, kind, param, data0)：固定ID 0x2a0へ通知。DicMainではAppWindowが受信、内部送信結果は捨てる／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x8401044c` | `0xe73f0` | notify_code(source, code)：対応コードをkind=0x10bの通知へ変換／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010450` | `0xe6f00` | control27_mode1(value)：照合したsystemではcontrol未対応、処理なしで0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010454` | `0xe6f28` | control27_mode0(value)：照合したsystemではcontrol未対応、処理なしで0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010458` | `0xe6f50` | control27_mode2(value)：照合したsystemではcontrol未対応、処理なしで0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x8401045c` | `0xe7140` | object_281_status()：シフト表示（固定ID 0x281）のstatus bit0取得／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x30e2c` |
| `0x84010460` | `0xf80e0` | str8_compare_mapped(a, b)：初期状態はASCIIの大小を無視して比較／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x50f450` |
| `0x84010464` | `0xf812c` | str8_compare_mapped_n(a, b, count)：初期状態はASCIIの大小無視、上限付きでも文字列全体の終端が必要／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010600〜0x8401060c（4入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010600` | `0x11cb44` | config_tree_init(source)：共有状態を初期化し設定ツリーを複製。通常1、初期化済み／NULL入力0。設定用途は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010604` | `0x11cbdc` | DicMainは28バイトのConfigTreeポインターを渡す。この版は読まず1を返すスタブ、正式用途不明／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x260cfc` |
| `0x84010608` | `0x11cbe8` | DicMainは第1引数に0を渡す。この版は引数を読まず1を返すスタブ、正式用途不明／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x260cf4` |
| `0x8401060c` | `0x11cbec` | 引数準備なしの状態照会として呼ばれる。この版は常に0を返すスタブ、正式用途不明／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x260cec` |

### 0x84010620〜0x84010624（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010620` | `0xf8838` | tool_jump_menu_run(owner)：ツールジャンプメニューを表示してGUIループ実行、初期化失敗-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2edc8`、`DicMain@0x3b5c58` |
| `0x84010624` | `0xf8de0` | tool_jump_menu_close()：共有データを解放し、メニューへ終了イベントを送る／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x548514` |

### 0x84010640〜0x84010674（14入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010640` | `0x111390` | Bar *bar_create(target, value10, config, value14)：操作バー生成。config=NULLで既定設定。配置領域は60スロット分で超過検査なし、第2・第4引数の用途未確定／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2186e0`、`PCConnect@0x156b0`、`SetMenu@0x2edb0` 他1本 |
| `0x84010644` | `0x111670` | uint32_t bar_destroy(Bar *bar)：バーを破棄して1、無効なら0。通知先は解放しない／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2186d8`、`PCConnect@0x1474c`、`SetMenu@0x2b2ac` 他1本 |
| `0x84010648` | `0x111784` | uint32_t bar_control(Bar *bar, uint32_t flags)：表示制御・グループ選択。変更しても0を返す場合あり／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2186f0`、`PCConnect@0x1470c`、`SetMenu@0x2b2b4` 他1本 |
| `0x8401064c` | `0x11198c` | bar_select_group(bar, parent, index)：表示グループ選択／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21e344` |
| `0x84010650` | `0x111a60` | bar_current_group(bar, parent_out, index_out)：現在のグループ取得／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21e33c` |
| `0x84010654` | `0x11175c` | bar_set_target(bar, target)：対象ポインター交換、以前の値を返す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010658` | `0x111ae4` | uint32_t bar_suspend_updates(Bar *bar, uint32_t suspend)：非0で更新保留、0で再開。ネスト不可、有効なbarなら1／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2186e8`、`PCConnect@0x156b8`、`SetMenu@0x2edb8` 他1本 |
| `0x8401065c` | `0x111b48` | bar_clear_interaction(bar)：操作中フラグ解除・リピート停止・押下表示解除。項目が生存する間に呼ぶ／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010660` | `0x111bd8` | uint32_t bar_creation_stamp(Bar *bar)：生成時カウンターに1をORした値。ポインターと併用する同一性確認用、一意性保証なし／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21e334` |
| `0x84010664` | `0x111bfc` | uint32_t bar_add_item(bar, parent_id, item)：項目追加、非0の自動採番IDを返す。失敗0でもグループ追加済みの場合あり／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x2186f8`、`PCConnect@0x156c0`、`SetMenu@0x2eda0` 他1本 |
| `0x84010668` | `0x112694` | bar_set_item_state(bar, id, flag, state)：項目状態を変更。対応項目ではflag最下位bitで追加画像列を選択し、座標入力から除外／[機能・シグネチャ](sharplib-signatures.md) | `pvss@0x218708`、`SetMenu@0x2eda8`、`DicMain@0x21e32c` |
| `0x8401066c` | `0x112740` | bar_item_state(bar, id)：項目状態を取得／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010670` | `0x1127a8` | bar_remove_item(bar, id)：項目と子階層を削除、id=0は全削除／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010674` | `0x112858` | bar_cache(bar, cache)：リソースキャッシュ生成・接続・解放／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x370320` |

### 0x84010800〜0x84010840（17入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010800` | `0x10cafc` | handwriting_module_init()：HWRモジュール読み込み・関数登録。末尾到達1／stat・確保失敗-1。I/O失敗の一部は未検査／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x497f4`、`DicMain@0x54854c` |
| `0x84010804` | `0x10cd14` | 手書き認識設定の取得・3組への複製、成功1／失敗-1 | `SetMenu@0x497fc`、`DicMain@0x2b74bc` |
| `0x84010808` | `0x10cecc` | void handwriting_task_cleanup(void)：入力バッファ消去、認識系タスクの終了待ち、ハンドル解放。停止要求なし／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2b74c4` |
| `0x8401080c` | `0x10cc80` | void handwriting_buffers_reset(void)：手書き認識系の共有バッファ・カウンターを初期化。モジュール解放なし／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x4107c`、`DicMain@0x3052cc` |
| `0x84010810` | `0x10d378` | handwriting_mode_set(flags, mode)：認識モード・フラグと導出した内部フラグを保存／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5c7b8`、`DicMain@0x3052b4` |
| `0x84010814` | `0x10d1b4` | handwriting_recognize(config, buffer, codes, kinds, limit, flags)：同期認識・候補出力・入力消去。通常1／入力なし等-1／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x4293f4` |
| `0x84010818` | `0x10cf3c` | handwriting_point_append(index, x, y)：16ビット座標ペアを追加。追加0／重複1／容量超過2。末尾マーカーあり／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5c7a8`、`DicMain@0x3052c4` |
| `0x8401081c` | `0x10d5e0` | handwriting_result_select(config, selection)：認識結果の選択番号を変更し件数を返す。設定無効／上限以上は-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5a500`、`DicMain@0x4266d0` |
| `0x84010820` | `0x10d938` | handwriting_selected_get(config, flags, codes, kinds, capacity)：各枠の選択中候補を最大12枠取得。処理枠数／設定無効-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5a508`、`DicMain@0x4266d8` |
| `0x84010824` | `0x10d694` | handwriting_candidates_get(config, flags, slot, codes, kinds, capacity)：指定枠の候補列を変換して取得。出力先NULL可／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5a518`、`DicMain@0x4266e0` |
| `0x84010828` | `0x10d468` | handwriting_result_build(config, buffer)：認識結果オブジェクトを置き換え、選択可能な結果数を返す。失敗-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5c7c0`、`DicMain@0x4e47d4` |
| `0x8401082c` | `0x10ce10` | 手書き認識設定先頭の4値を3組とも更新（各16ビット） | `DicMain@0x36dbdc` |
| `0x84010830` | `0x10ce64` | 手書き認識設定+0xcの2値を3組とも更新（各16ビット） | `DicMain@0x36dbe4` |
| `0x84010834` | `0x10cea0` | 手書き認識設定+0x16を3組とも更新（16ビット） | `DicMain@0x36dbec` |
| `0x84010838` | `0x10ceac` | 手書き認識設定+0x1aを3組とも更新（16ビット） | `DicMain@0x36dbf4` |
| `0x8401083c` | `0x10d35c` | handwriting_recognize_default(config, buffer, codes, kinds, limit)：候補変換フラグ8固定の同期認識／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x3052bc` |
| `0x84010840` | `0x10e908` | handwriting_capacity_mode_set(mode)：点列の容量モードを8ビットで保存。0／1／2で1024／2048／4096基準／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x3f020`、`DicMain@0x34bb30` |

### 0x84010870〜0x84010874（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010870` | `0x11cce8` | uint32_t api_10870_zero(void)：引数を参照せず常に0を返す。正式用途は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010874` | `0x11cbf8` | bytes_to_internal(dst, src, capacity)：バイト文字列を内部2／4バイトコード列へ変換。出力数を返す／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010900〜0x84010904（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010900` | `0x132568` | tts_module_init(context)：TTS.bin読み込み・オブジェクト初期化。通常1／stat・前処理失敗0。一部I/O失敗は未検査／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x548554` |
| `0x84010904` | `0x132648` | tts_object_get(out)：TTSモジュールの共有オブジェクトポインターを*outへ保存。outのNULL検査なし／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x21daf0` |

### 0x84010a00〜0x84010a1c（8入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010a00` | `0xf97d4` | gui_prompt(arg0, owner, text, extra, mode)：2択・本文・OK等のGUI表示。mode下位8ビットが0・11〜15ならタイマー表示後0、それ以外は16ビット結果。0は失敗専用ではない。bit7で文字列の読み取り幅が変わる／[機能・シグネチャ](sharplib-signatures.md#モード付きgui表示の公開ラッパー) | `FirstTOEIC@0x1b1218`、`rekiken@0x1db5c`、`PCConnect@0x147d4` 他1本 |
| `0x84010a04` | `0xf9828` | gui_prompt_with_context(..., context)：共有context付きGUI表示。復帰時にNULL化し旧値は復元しない／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010a08` | `0xf98d8` | gui_prompt_text_context(owner, text, extra, mode, context)：modeへbit7を追加する16ビット文字列用GUI表示。追加前の32ビットmodeが0・11〜15の経路ではcontextが残留。文字集合・モード別の例外は詳細参照／[機能・シグネチャ](sharplib-signatures.md#モード付きgui表示の公開ラッパー) | `DicMain@0x246b24` |
| `0x84010a0c` | `0xfa2a4` | gui_text_hooks_set(hooks)：幅計測・描画コールバックの2アドレスを共有領域へ保存し1を返す。純正関数は5引数／9引数。呼び出し側はエラー戻り値を検査しない／[機能・シグネチャ](sharplib-signatures.md#gui文字列の計測描画コールバック登録) | `DicMain@0x3ce074` |
| `0x84010a10` | `0xf9280` | object_287_create(bounds, rect, unused, reference, associated)：既存対象の破棄依頼後、ID 0x287を生成。bounds内を約50%暗くし、rect内は透明に抜く（各矩形8バイト）。associatedは入力イベント転送先。確保失敗NULL／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2d4`、`DicMain@0x252e08` |
| `0x84010a14` | `0xf9380` | object_287_destroy(object)：共有GUIリストにID 0x287として登録された対象だけ破棄依頼。NULLは無操作／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2e4`、`DicMain@0x252e18` |
| `0x84010a18` | `0xf93fc` | gui_run_with_aux(primary, auxiliary, set_flag)：登録後に主対象の実行メソッドを呼び、補助ID 0x287の関連ポインターを解除／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x2b2dc`、`DicMain@0x252e10` |
| `0x84010a1c` | `0xf93c8` | object_287_exists(object)：共有GUIリストのID 0x287内でポインター一致を確認。存在1／なし0／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010c00〜0x84010c04（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010c00` | `0x10567c` | text_edit_dispatch_a(event12, state, io8)：別実装の文字編集イベント処理／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c04` | `0x10a974` | text_cursor_recalculate_a(state)：行頭からカーソル座標を再計算、前-1／後1／範囲内0／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010c20〜0x84010c24（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010c20` | `0x1175a4` | text_edit_dispatch(event12, state, io8)：文字編集イベントを適用。イベント・状態・入出力領域を更新／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x593c8`、`DicMain@0x423a88` |
| `0x84010c24` | `0x11be0c` | text_cursor_recalculate(state)：文字位置からカーソル座標を再計算。表示範囲の前-1／後1／範囲内0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x593d0`、`DicMain@0x423a90` |

### 0x84010c40〜0x84010c60（9入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010c40` | `0xfd59c` | candidate_source_supported(kind)：kind=1のみ1。辞書の存在は検査しない／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c44` | `0xfd600` | candidate_source_create(kind, option)：kind=1でJPKK.DICを使う636バイトのsourceを生成。未対応等NULL、辞書ロード失敗のNULL検査なし／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740a8`、`DicMain@0x552ddc` |
| `0x84010c48` | `0xfd758` | candidate_source_destroy(source)：追加領域・辞書Region・本体を解放。成功1／自己参照不一致0、NULL非対応／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740f8`、`DicMain@0x552e2c` |
| `0x84010c4c` | `0xfd810` | candidate_source_reset(source, option)：辞書を保持して作業状態を初期化。成功1／自己参照不一致0、NULL非対応／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c50` | `0xfe6f0` | candidate_source_search(source, flags, text, byte_length)：前回状態を消去し入力をコピーして候補検索。負の長さはstrlen、成功1／失敗0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740b8`、`DicMain@0x552dec` |
| `0x84010c54` | `0xfe930` | candidate_source_count(source, option)：基本件数＋補助候補フラグ数。状態不成立0、optionは保存のみ／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740c0`、`DicMain@0x552df4` |
| `0x84010c58` | `0xfe990` | candidate_source_seek(source, origin, offset)：先頭0／現在1／末尾2基準で位置指定。位置／失敗-1、走査失敗時の復元なし／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c5c` | `0xfea5c` | candidate_source_next(source, codes, kinds, capacity)：次候補をバイト列で取得。出力長／失敗0、容量不足でも位置と部分出力が残る／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740d0`、`DicMain@0x552e04` |
| `0x84010c60` | `0xfeadc` | candidate_flags_control(command, value)：共有検索フラグの設定・取得・既定値取得。組み込み既定値0x3c050000／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740b0`、`DicMain@0x552de4` |

### 0x84010c74〜0x84010cf0（32入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010c74` | `0x11f9f4` | object_285_items_seek(handle, offset, origin)：先頭0／現在1／件数2基準で位置指定し範囲内へ丸める。位置／無効-1／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x83788` |
| `0x84010c78` | `0x11fa4c` | object_285_item_write(handle, item112)：モードに応じて112バイト項目を挿入・上書き。成功1／容量不足等0、末尾では位置が留まる／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c7c` | `0x11fb14` | object_285_item_current(handle)：現在項目の内部ポインターを取得。対象なしNULL、所有権移転なし／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c80` | `0x11f0ec` | object_285_handle_create(owner, flags)：64バイトのハンドルとID 0x285のGUIを生成。二段目の確保失敗時にNULL参照／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2c0d4`、`rekiken@0x6ee24`、`SetMenu@0x497d4` 他1本 |
| `0x84010c84` | `0x11f214` | object_285_handle_destroy(handle)：GUI破棄依頼・管理領域解放。別の同一IDが先頭にあると検索ループ／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2c12c`、`rekiken@0x6ee44`、`SetMenu@0x2ed90` 他1本 |
| `0x84010c88` | `0x11f2ac` | object_285_handle_info(handle, info40)：先頭サイズ40以上の構造体へ設定・状態・借用ポインターを出力。成功1／失敗0／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2c0dc`、`rekiken@0x2664c` |
| `0x84010c8c` | `0x11f37c` | object_285_handle_owner_set(handle, owner)：非NULLのownerを保持値へ保存。成功1／失敗0、GUI側への即時反映なし／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x40fec` |
| `0x84010c90` | `0x11f3a8` | object_285_handle_options_set(handle, value, mask)：設定ビットをマスク更新してGUI処理を呼ぶ。成功1／無効0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c94` | `0x11f3fc` | object_285_handle_rules_set(handle, pairs)：16ビットマスク対の条件表を借用。NULL可、後続走査は範囲・終端検査なし／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010c98` | `0x11f4c8` | object_285_handle_apply(handle, packed)：上下16ビットの設定を条件表で適用。適用結果0／1、失敗時も状態更新が残る／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x40fe4`、`rekiken@0x6ee4c`、`SetMenu@0x497dc` 他1本 |
| `0x84010c9c` | `0x11f53c` | object_285_handle_selection_set(handle, selection)：許可マスクと交差すれば選択値を保存・反映。有効ハンドルなら無操作でも1／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ca0` | `0x11f584` | object_285_handle_control(handle, enable)：管理状態を切り替えGUI管理操作を呼ぶ。有効ハンドルなら無操作でも1／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x40fd4`、`rekiken@0x6ee34`、`SetMenu@0x6f68c` 他1本 |
| `0x84010ca4` | `0x11f610` | object_285_handle_transition(handle, request)：管理状態が有効な場合に表示位置の遷移を要求。1は表示完了を保証しない／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x6ee3c` |
| `0x84010ca8` | `0x11f684` | object_285_items_configure(handle, capacity, flags)：112バイト項目の領域を再初期化。容量0は解放、成功1／失敗0／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x2c0e4`、`rekiken@0x6ee2c` |
| `0x84010cac` | `0x11f928` | object_285_items_clear(handle)：項目を初期化。flags bit 0により件数0または既定項目N個。成功1／対象なし0／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x83780`、`rekiken@0x6ee5c` |
| `0x84010cb0` | `0x11fb5c` | object_285_items_count(handle)：現在の項目件数。無効ハンドル・領域なし-1／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x83770` |
| `0x84010cb4` | `0x11fb8c` | object_285_codes_get(handle, start, out, capacity)：選択コードを16ビット列で取得。NULL出力は終端込み必要要素数、不正-1／[機能・シグネチャ](sharplib-signatures.md) | `ATR_UG@0x83778`、`rekiken@0x6ee54` |
| `0x84010cb8` | `0x11fc50` | object_285_codes_write(handle, codes, count)：現在位置からコード列を部分挿入・上書き。処理要素数／不正-1／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010cbc` | `0x11fd78` | object_285_items_delete(handle, count)：前後の項目を削除・既定化。負数の補正とコピー長に問題があり、範囲外読み出し条件あり／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010cc0` | `0x130474` | string_list_create(parent, x, y, capacity)：文字列リスト生成、初期容量は最低20。失敗NULL／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740c8`、`DicMain@0x552dfc` |
| `0x84010cc4` | `0x130550` | string_list_destroy(list)：文字列・配列・本体を解放。成功1／無効0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x49834`、`DicMain@0x548584` |
| `0x84010cc8` | `0x1305e8` | string_list_reserve(list, capacity)：配列容量の拡張。結果の容量を返し、確保失敗では旧容量／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ccc` | `0x13069c` | string_list_insert(list, index, text)：文字列を複製して挿入。index=-1は末尾。位置／失敗-1／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740d8`、`DicMain@0x552e0c` |
| `0x84010cd0` | `0x130774` | string_list_remove(list, index)：1項目を解放・削除し残り件数を返す。選択位置は未調整／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010cd4` | `0x130800` | string_list_text_get(list, index, dst, capacity)：文字列取得。NULL出力は終端込み容量、コピー時は終端除外長／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x4982c`、`DicMain@0x54857c` |
| `0x84010cd8` | `0x1308a0` | string_list_selection_get(list)：選択位置を取得。無効なlistも-1／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010cdc` | `0x1308c4` | string_list_selection_set(list, index)：選択位置を変更。-1は未選択、成功1／失敗0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ce0` | `0x130934` | string_list_layout(list)：内部コード文字列の幅・行高から矩形を計算し表示準備。未選択を0へ変更。通常1／無効0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740e0`、`DicMain@0x552e14` |
| `0x84010ce4` | `0x1308fc` | string_list_callback_set(list, callback, context)：選択位置・イベント通知を登録。成功1／無効0、NULLでの解除不可／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740e8`、`DicMain@0x552e1c` |
| `0x84010ce8` | `0x130ba4` | string_list_view_create(list, id)：表示用オブジェクトを生成・親へ接続。レイアウト済みが必要、失敗NULL／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x740f0`、`DicMain@0x552e24` |
| `0x84010cec` | `0x130c24` | string_list_view_destroy(list)：表示との相互参照を切り破棄依頼。リスト本体は保持、操作1／対象なし0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x74108`、`DicMain@0x552e3c` |
| `0x84010cf0` | `0x130c78` | string_list_view_activate(list, event)：管理側へ対象を再指定し、非0イベントを処理。操作1／無効0／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x74100`、`DicMain@0x552e34` |

### 0x84010d00〜0x84010d20（9入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010d00` | `0x10332c` | object_hooks_manage(hooks, size_or_id)：コールバック登録・更新・ID指定削除。削除の一部条件で無限ループ／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010d04` | `0x103424` | object_hooks_get(hooks, size)：ID指定取得またはID 0で既定関数表取得。成功28／失敗0／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010d08` | — | 即時return（mov pc, lr） | — |
| `0x84010d0c` | — | 即時return（mov pc, lr） | — |
| `0x84010d10` | `0x1034e8` | object_text_candidates_start(state, source)：コールバック経由。既定処理は元文字列を保存して候補取得開始、開始済みなら次へ／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010d14` | `0x103520` | object_text_candidates_step(state, direction, source)：コールバック経由。既定処理は0で前、1で次の候補を循環取得／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010d18` | `0x103560` | object_text_backspace(state)：コールバック経由。既定処理は編集状態解除または末尾2バイト削除、0／1／2／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010d1c` | `0x103590` | object_text_take(state)：コールバック経由。既定処理は文字列を別フィールドへ移動、0／2／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010d20` | `0x10553c` | input_table_get(selector)：1=入力状態表、2=キーコード列、3=候補表を返す。他NULL、ROM内の借用ポインター／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010e00〜0x84010e2c（12入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010e00` | `0xe74c4` | shared_value_set(value)：共有32ビット値を保存。rekikenはオブジェクトのアドレスを渡すが、保存後の用途は未確定／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1b3840`、`rekiken@0x265fc` |
| `0x84010e04` | `0xe74d0` | shared_table_get(index)：共有11要素表を参照、範囲外0。要素8はDicMainのメッセージ種別に使用／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x3d5758` |
| `0x84010e08` | `0xe74e8` | r0=0で戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e0c` | `0xe74f4` | r0を変更せず戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e10` | `0xe74f8` | r0=0で戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e14` | `0xe74fc` | r0を変更せず戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e18` | `0xe7500` | r0を変更せず戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e1c` | `0xe7508` | r0=0で戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e20` | `0xe750c` | key_to_code(key, flags)：キー値を内部コードへ変換、共有フラグで追加変換／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1a77f8`、`pvss@0x212134`、`rekiken@0x2663c` 他3本 |
| `0x84010e24` | `0xe77b4` | guarded_flags_update(set_bits, clear_bits, token)：識別値付き共有フラグ更新／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x2a88d0` |
| `0x84010e28` | `0xe7810` | code_to_event(code)：下位15ビットからイベント値へ変換、未対応0／[機能・シグネチャ](sharplib-signatures.md) | `FirstTOEIC@0x1adec8`、`rekiken@0x26644`、`DicMain@0x21d47c` |
| `0x84010e2c` | `0xe7504` | r0=0で戻る（無効化実装）／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5c7b0`、`DicMain@0x303af4` |

### 0x84010e40〜0x84010e44（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010e40` | `0x10eda8` | expand_pairs(input_count, first_be, second_be, byte_capacity)：候補を重複除去してバッファへ書き戻す／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e44` | `0x10ecf0` | pair_candidates(first, second, out)：値の組を候補表で検索、容量引数なし／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010e60〜0x84010e70（5入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010e60` | `0xf818c` | map_char_pair(kind_be, code_be, src_le)：16ビット入力を拡張文字の種別0x7e6c／0x7e6dと後続コードへ変換／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e64` | `0xf8224` | char16_to_sjis(dst, src)：先頭1要素をShift_JIS系へ変換／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x4818ec` |
| `0x84010e68` | `0xf8284` | map_char_bytes(dst, src)：代替文字対応を含むGBK系の1〜2バイト＋終端へ変換／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e6c` | `0xf82dc` | map_hangul_bytes(dst, src)：Unicodeのハングル互換字母／音節をCP949へ変換／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010e70` | `0xf8368` | codepoint_to_internal16(dst_le, codepoint)：303件の内蔵表で内部16ビットコードへ変換／[機能・シグネチャ](sharplib-signatures.md) | — |

### 0x84010e80〜0x84010e84（2入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010e80` | `0xe787c` | shared16_get()：認識モードの16ビット共有値を取得。純正UIでは0=手動、1=自動／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x5c7a0`、`DicMain@0x3052ac` |
| `0x84010e84` | `0xe7888` | shared16_exchange(value)：認識モードの共有値を下位16ビットで交換し旧値を返す。通知なし、0／1への制限なし／[機能・シグネチャ](sharplib-signatures.md) | `SetMenu@0x710fc`、`DicMain@0x303afc` |

### 0x84010ec0〜0x84010efc（16入口）

| 公開入口 | 転送先オフセット | 用途・挙動／根拠 | 参照例 |
| --- | --- | --- | --- |
| `0x84010ec0` | `0x10c920` | 本版はr0=0で戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ec4` | — | 即時return（mov pc, lr） | — |
| `0x84010ec8` | — | 即時return（mov pc, lr） | — |
| `0x84010ecc` | — | 即時return（mov pc, lr） | — |
| `0x84010ed0` | `0x10c8ec` | 本版はr0=0で戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ed4` | `0x10c8f0` | 本版はr0=0で戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ed8` | `0x10c8fc` | 本版はr0を変更せず戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010edc` | — | 即時return（mov pc, lr） | — |
| `0x84010ee0` | `0x10c900` | 本版はr0=1で戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | `DicMain@0x3e5398` |
| `0x84010ee4` | `0x10c908` | 本版はr0=0で戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ee8` | `0x10c90c` | 本版はr0=0で戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010eec` | — | 即時return（mov pc, lr） | — |
| `0x84010ef0` | `0x10c910` | 本版はr0を変更せず戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ef4` | `0x10c914` | 本版はr0を変更せず戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |
| `0x84010ef8` | `0x10c918` | 本版はr0を変更せず戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | `rekiken@0x26664` |
| `0x84010efc` | `0x10c91c` | 本版はr0を変更せず戻る。本来の機能・引数型は未確定／[機能・シグネチャ](sharplib-signatures.md) | — |

## 検証と制限

分岐先はARM B命令の符号付き変位から算出し、llvm-objdump-20の全分岐結果と一致することを確認した。
バイナリーのハッシュ、分岐先がファイル内にあること、用途を付記した入口が表に存在することも確認した。

一覧と用途の解析は静的解析に基づく。用途未特定の項目の解明と全ABIの復元は未完了で、実機での呼び出し検証は行っていない。
特にタスクAPIの存在は、ReflexのアロケーターやPEG APIを複数タスクから安全に呼べることを意味しない。
