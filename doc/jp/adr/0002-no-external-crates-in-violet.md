# Violet 本体は外部クレートに依存しない

状態: 採用

Violet 本体（`violet/`）は、`core` と `alloc` 以外のクレートに依存しない。ロック（`Mutex`、`RwLock`、割込みを禁止する `IrqMutex`）やメモリアロケータなど、一般には外部クレートを使う部品も自前で実装する。依存するクレートの保守が止まると、Violet をビルドできなくなったり、ツールチェーンを更新できなくなったりするためである。

## Considered Options

- **`spin` クレートでロックを、`linked_list_allocator` クレートで 4KiB を超える確保を実装する**: f700756 で採られていた方法。実装の手間は少ないが、上記の理由で採用しなかった。`spin` は `utils::sync`（`cbe1898`、`f53393c`）、`linked_list_allocator` はページ単位のビットマップによるアロケータ（`kernel/heap/page.rs`、`f34a4f2`）に置き換えた。

## Consequences

- ロックやアロケータの不具合は Violet 自身で直す必要がある。自前の部品にはユニットテストを付ける。
- アドオンとプロジェクトの依存は、この決定の対象外とする。
