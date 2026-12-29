# pCPU が実行する VM は、その pCPU 自身の vm_id だけで持つ

状態: 採用

各 pCPU が実行する VM の ID は、その pCPU の `Rv64` 構造体（`sscratch` から引く）の `vm_id` だけで持つ。`vm_id` を書くのはその pCPU 自身だけである（`create_virtual_machine()`、`set_current_vm_id()`、`VirtualMachine::run()`）。ほかの pCPU の割り当てを書き込む手段は用意しない。

理由は 2 つある。

1. 同じ情報を 2 か所で管理すると、片方だけが更新されて食い違い、不具合の原因になる。
2. コンテナの分離のため、ある pCPU から、ほかのコンテナの pCPU の情報を読み書きできる仕組みを作らない。

## Considered Options

- **全 pCPU 分の割り当て表 `cpu2vm[pCPU]` を共有メモリに持つ**: f700756 で採られていた方法。BSP が `finalize_virtual_machine()` で AP の分も書き込める。ほかの pCPU の情報を書き換えられるため採用しなかった。
- **コアの `vm_id` と共有の割り当て表を併用する**: 表で割り当て（予定）を、`vm_id` で実行中の VM を持つ。管理する場所が 2 か所になるため採用しなかった。

トラップのたびに VM を探すコストは、どの案でもほとんど変わらない（どれも数サイクルの差）。

## Consequences

- AP は、BSP から VM の ID を受け取り、自分で `set_current_vm_id()` を呼ぶ（例: `proj/qemu_linux_smp` の `LINUX_VM_ID`）。
- 経緯: `e942556`、`e2a1611`。
