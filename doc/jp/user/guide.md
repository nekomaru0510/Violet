# 利用者ガイド：VM 構成の書き方

> 本書は、プロジェクト（`proj/`）で VM の構成を記述する人向けに、プロジェクトの書き方を示す。用語は [設計書の付録A](../dev/design.md#付録a-用語) に従う。
> よく使う API の一覧は [API 一覧](./api.md)（作成予定）を、詳細は `cargo doc` を参照すること。アドオンを作る場合は [アドオン開発ガイド](./addon-guide.md)（作成予定）を参照すること。

`proj/qemu_linux` を例に、プロジェクトの記述方法を示す。

## 1. ファイル構成

| ファイル | 内容 |
|---|---|
| `src/setup.rs` | `SystemConfig`、`app_init!(setup)`、資源の登録、タスクの生成 |
| `src/main.rs` | エントリ |
| `src/vm_linux.rs` | VM の構築関数とトラップハンドラ |

## 2. setup()（コンテナ BSP 上で実行）

1. `create_container()` でコンテナを生成する。
2. 資源（UART・PLIC・CLINT タイマ）を登録する。
3. `create_task(2, boot_linux, 1)` で VM 起動タスクを pCPU1 に割り当てる。

コンテナの構成は `SystemConfig` に記述し、`system_config!` マクロで定義する。マクロは、`num_of_cpus` と `stack_size` から pCPU ごとのスタックを、`max_vms` と `max_page_tables` からページテーブルの領域を確保する。

```rust
violet::system_config! {
    SYSTEM_CONFIG: SystemConfig<NUM_OF_CONTAINERS> = SystemConfig {
        num_of_cpus: 2,
        stack_size: 0x10000,   // pCPU ごとのスタックの大きさ
        max_vms: 1,            // 作成できる VM の最大数
        max_page_tables: 32,   // ルート以外のページテーブルの数 (1 枚で 2MiB 分)
        num_of_containers: 1,
        container: [
            ContainerConfig { id: 1, num_of_cpus: 2, cores: 0b11, bsp: 0 },
        ],
    }
}
```

## 3. VM の構築（タスク内で実行）

VM の各要素はロックで守られているので、`write()` や `read()` でロックを取ってから操作する。ロックは、ブロックを抜けると解放される。

```rust
pub fn boot_linux() {
    create_virtual_machine();          // 呼んだ pCPU の「現在の VM」になる
    let vm = get_virtual_machine();
    vm.reset();

    /* vCPU：vCPU0 を pCPU1 に対応付け、初期コンテキストを設定 */
    {
        let mut cpu = vm.cpu.write();
        cpu.register(0, 1);
        // JUMP_ADDR = 0x8020_0000, ARG0 = 0 (hartid), ARG1 = 0x8220_0000 (FDT)
    }

    /* ゲストメモリ：GPA → HPA */
    {
        let mut mem = vm.mem.write();
        mem.register(0x8020_0000, 0x9020_0000, 0x1000_0000);
        // パススルー（GPA = HPA）も明示的に登録する
        mem.register(0x00, 0x00, 0x8000_0000);
    }
    vm.mmu_enable();

    /* 仮想デバイス */
    vm.dev.write().register(0x0c00_0000, 0x0400_0000, vplic);

    /* トラップハンドラ */
    vm.trap.write().register_traps(&[ /* タイマ・外部割込み・ecall・ゲストページフォルト */ ]);

    vm.run();
}
```

### 3.1. 注意点

* **登録していない GPA は、ゲストから見えない。** ゲストが使うメモリと MMIO の範囲は、パススルーするものも含めてすべて登録する。登録していない GPA にアクセスすると、`map_guest_page()` は `Err` を返す。そのときの扱い（ゲストに例外を返す、VM を止めるなど）は、ハンドラで決める。
* **外部割込みの完了は、ゲストに任せる。** 外部割込みのハンドラは、物理 PLIC から割込みを取得し、vPLIC に通知し、ゲストに注入する。物理 PLIC への完了はハンドラから送らない。ゲストが vPLIC に完了を書くと、vPLIC が物理 PLIC に送る。
* **ゲストページフォルトのハンドラでは、仮想デバイスを先に引く。** 仮想デバイスの範囲に当たらなかったときだけ、`map_guest_page()` でゲストメモリを写す。
* **ロックを持ったまま VM に入らない。** `vm.run()` は戻らないので、ロックのガードを持ったまま呼ぶと、ロックが解放されない。
* **ハンドラの末尾の `match` には `;` を付ける。** `match vm.dev.write().read(..) { .. }` をブロックの最後の式にすると、ロックのガードが `vm` より長く生きてコンパイルエラーになる（edition 2018）。

## 4. 複数の vCPU を使う（SMP のゲスト）

`proj/qemu_linux_smp` を参照すること。要点は以下の通り。

* コンテナ BSP 側のタスクで VM を作り、全 vCPU を登録する。
* AP 側のタスクは、自分で `set_current_vm_id()` を呼んで、自分の「現在の VM」を設定してから `get_virtual_machine()` を呼ぶ。ほかの pCPU の `vm_id` は設定できない。
* ゲストの SBI HSM の `hart_start` をハンドラで受け、AP 側のタスクを起こす。

## 5. VPG による生成

**VPG** を使うと、TOML 形式の設定ファイルから上記のプロジェクト雛形（`main.rs`、`setup.rs`、`Cargo.toml`、リンカスクリプト等）を生成できる。設定項目は [tools/vpg/CONFIG_SPEC.md](../../../tools/vpg/CONFIG_SPEC.md) を参照すること。
