# V690_H1 Nano2D

PW-H1更新パッケージの `system.bin` を静的解析した記録。Inspectorで塗りつぶし・等倍コピーの実機PASS報告あり。
アプリ向けAPIは [`reflex::nano2d`](../crates/reflex/README.md#nano2d) を参照。
対象SHA-256: `315a695c25669c00b46fbcee6c17e13f6959a879e895844d93fb652f1b00f21d`。
ファイルオフセットに `0x60002400` を加えると実行時アドレスになる。

## 公開入口

次の入口はARM命令の分岐テーブル。戻り値は0が成功。
名前は文字列・呼び出し元と処理内容から同定したもので、ヘッダーの復元ではない。

| 実行時アドレス | system内オフセット | 処理 |
| --- | --- | --- |
| `0x60006520` | `0x84974` | open、共有コンテキストの参照数を増やす |
| `0x60006524` | `0x84b3c` | close、参照数を減らし最後の参照で解放 |
| `0x60006528` | `0x84cb4` | allocate(buffer)、非キャッシュ側 |
| `0x6000652c` | `0x84cc4` | free(buffer) |
| `0x60006538` | `0x84f74` | draw_state(mode, color, foreground_rop, background_rop) |
| `0x6000653c` | `0x85000` | commit()、コマンド送信・完了待ち |
| `0x60006540` | `0x85068` | fill(dst, rect, color, blend) |
| `0x60006544` | `0x851f8` | blit(dst, dst_rect, src, src_rect, blend) |
| `0x6000656c` | `0x84cbc` | allocate(buffer)、キャッシュ側 |

`rect` は4個のi32による `(x, y, width, height)`。nullなら全体。
`blend=0` は合成なし。描画状態はホストの `0x95694` と同じ `(0, 0, 12, 12)` を使う。

## バッファ配置

ホストの `0x95a40` は112バイトを確保し、幅・高さ・format・tilingを設定して
allocateを呼ぶ。構造体は以下の配置で、他プラットフォームのNano2Dヘッダーを直接流用しない。

| オフセット | 型 | 内容 |
| --- | --- | --- |
| `+0x00`, `+0x04` | i32 | 幅、高さ |
| `+0x08`, `+0x0c` | i32 | アライン後の幅、高さ |
| `+0x10` | i32 | stride（バイト） |
| `+0x14` | i16 | format |
| `+0x16` | i8 | orientation（0で回転なし） |
| `+0x18` | i32 | tiling（ホストと同じ1） |
| `+0x1c` | u32 | 解放用handle |
| `+0x20` | pointer | CPUから読むmemory |
| `+0x24` | u32 | GPUアドレス |
| `+0x28..+0x6f` | 未確定 | 他形式用のstride・平面・状態等。初期値0 |

format=0は `0x870c0` → `0x87168` で32bpp。
色チャネル順の同定は範囲外とし、Inspectorでは `0x00000000` / `0xffffffff` のみを使う。
`0x8aba8` がstrideとmemory/GPUアドレスを埋める。

## 実行API

`reflex` の `nano2d` featureで、スコープ付きの `with_context` を公開する。
画像の確保、塗りつぶし、矩形描画、等倍コピー、CPUからの読み書きに対応する。
画像ハンドルはスコープ外へ持ち出せない。読み書きとスコープ終了時に自動で同期する。
診断コールバック、レジスタ一覧や命令列の採取、レポートファイル保存は行わない。

入力不正など回復可能な失敗は `Error` を返す。GPUタイムアウト、初期化途中や解放の失敗など
復旧不能な状態では、可能な後始末と一時パッチの復元後、通常スタックへ戻ってpanicする。
GPUが参照している可能性があるメモリは解放しない。panic後は本体を再起動する。
native関数内部の無期限待機や、MMIOアクセス自体の停止は中断できない。

## 初期化・排他

- mutex 8を `0x600a58d4` で `{2, 0, 0}` を指定して生成する。0または既存IDの-41だけを許容する。
  取得は `0x600a5074(8, 0)` で待たずに行い、共有mutex自体は削除しない。
- PCC3 GPU2Dクロックは `0x40b30144`。PR（bit31）を確認し、停止中だけPCS（bits26:24）を
  NIC1 busの1へ変更してCGC（bit30）を有効にする。既存の有効設定は維持する。
  後始末に成功し公開参照数が0になった場合だけ元の設定へ戻す。
- 公開contextは `0x608b5910`、公開参照数は `0x608b5914`、kernel参照数は `0x608b5a08`。
  openからcloseまで同じ排他区間で実行し、終了後のcontext・参照数が実行前と一致することを確認する。
- FPUを使うnativeコードに合わせ、CPACRを確認してFPEXC.ENを有効にし、終了時にFPSCR/FPEXCを復元する。
- 実行には64KiBの専用スタックを使う。公開入口と修正対象の命令を照合してから処理する。
  この照合はファームウェア全体の同一性を保証するものではない。

クロック定義の根拠は [Linux clk-imx7ulp.c](https://github.com/torvalds/linux/blob/master/drivers/clk/imx/clk-imx7ulp.c)。

### 初回リングの準備

native kernel openは初期化の戻り値を検査せず進むため、初回だけ処理を分割する。
OS初期化 `0x60093b30`、queue確保 `0x60093f58` の後で確保リストを修復し、
リングのCPU/GPU先頭を16バイト境界へ揃える。容量から移動分を引き、解放キーのphysical値は保持する。
WAIT/LINK生成後にclean・DSBを行ってから、GPU起動 `0x600940cc` を呼ぶ。
一時的にkernel参照数を1にして公開openによる再初期化を避け、open成功後に一時参照を除く。

リング `0x60800000` はCPUポインター+0、physicalキー+8、GPUアドレス+0x10、
容量（ワード）+0x14、使用量+0x18、mutex+0x1c。確保領域は64KiB。

## 送信・完了待ち

無期限イベント待ちを含む公開commitは使わず、native `0x91fd8` の送信手順を再現する。
context+0x960のhardwareから命令ポインター+0xe8とワード数+0xf0を取得し、リングへコピーする。
描画命令の後にGL_FLUSH_CACHE.PE2D、SEMAPHORE FE→PE、STALL FE→PE、イベント13、WAIT/LINKを追加する。

GPU2DのCPU割り込み（GIC INTID 84）だけを一時的にマスクし、GPU側ではイベント13とbus/MMUエラーを許可する。
INTR_ACKNOWLEDGE（MMIO+0x10）のイベント13で描画完了を確認する。bit30/31はエラー扱い。
成功後、リング先頭へLINKで戻し、DMA（+0x664）が先頭から0〜16バイトの範囲へ戻るまで待つ。
各待機をTSTMRで500msに制限する。GPUエラー時はイベントを無効にし、CPU側のマスク状態は復元する。

WAITをLINK/ENDへ変更するときは引数を書いてclean・DSB、その後に命令語を書いてclean・DSBする。
CPUから画像へ書くときはclean、GPUから読み戻すときはinvalidateし、返されたstrideを使う。
根拠は [Etnaviv state_hi.xml](https://github.com/etnaviv/etna_viv/blob/master/rnndb/state_hi.xml) と
[Linux etnaviv_buffer.c](https://github.com/torvalds/linux/blob/master/drivers/gpu/drm/etnaviv/etnaviv_buffer.c)。

停止確認に必要なFE命令レジスタを読むため、HI_CLOCK_CONTROLのbit11を実行中だけ解除する。
これは診断ダンプではなく終了処理に必要。MMIO+0x800は実機で読み取り時のリセットが報告されているため読まない。

## nativeドライバーの修正と解放

- 確保リストへの挿入は番兵のprevious更新が抜けている。OS管理領域の件数とnext/previousを検証して末尾を修復する。
- 画像は確保と逆順で解放する。最後のclose前にリングへENDを書き、FE命令がENDになるまで最大500ms待つ。
  native close内の無期限停止待ちへ、未停止のGPUを渡さない。
- queue破棄はmutex IDを読む前にqueueをゼロクリアする。close前にIDを保存し、成功後にmutexを削除する。
- hardware生成（system `0x8f48c..0x8f4a4`）の32KiB命令バッファはnative closeでは解放されない。
  close前にhardware+0xe8を保存し、成功後に解放する。
- OS初期化（system `0x91730`）の36バイト管理領域も解放されない。kernel参照数が0で、
  確保リストが空の自己参照になっていることを確認して解放し、`0x608b5964` をnullへ戻す。

### 可変長プールの解放先

native確保 `0x90ce8` は `0xa0374(3, size, &ptr, 0)` を呼び、OSの+0x74の可変長プール表を使う。
一方、native解放 `0x90d14` は60xxxxxxの領域を `0xa1880(3, ptr)` へ渡し、+0x70の固定長プール表を使う。
この戻り値は捨てられるため、確保リストが空でも実メモリが解放されず、繰り返すと停止する。

実行中だけ `0x60093130` の分岐をEA0042D2（600A3C80宛て）から
EA00424E（600A3A70宛て、system `0xa1670` の可変長プール解放）へ変更する。
分岐先はコンパイル時assertで検証する。書き込み可能なRAM別名30093130を使い、
変換・書き込み許可・物理ページ一致を確認する。短い変更区間だけCPU割り込みをマスクし、
D-cache、I-cache、分岐予測を同期する。終了時は元の分岐へ戻す。
アプリ内の関数への分岐は設置しない。

## Inspectorと確認範囲

My辞書 → 決定で16×16の画像2枚を作成し、黒背景へ白矩形 `(3, 5, 7, 4)` を描く。
送信元の全256ピクセルを照合した後、等倍コピー先も照合する。APIと後始末が成功し、
両方の照合が一致した場合だけPASS。最初の不一致の座標・実値・期待値と、8倍のプレビューを表示する。

ドライバー修正後にユーザーから実機PASSの報告あり。診断処理削除後の版は実機未確認。
以前の診断取得ではCHIP_MODEL=320、REV=5341。色チャネル順、回転、拡縮、合成、3Dは未確認。
診断用のファイル保存・逐次画面更新・レジスタダンプは削除した。
