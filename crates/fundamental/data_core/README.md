# data_core

扁平的、按类型划分的内存存储核。

- 每个数据类型一个 `TypeStore<T>`；
- 每个类型一把 `RwLock`；
- 每个对象一个稳定的 `ObjectId`；
- 每个对象一个 8 个 `i64` 的 `Key8`；
- `BTreeMap` 负责前缀/范围扫描，`HashMap` 负责精确查找；
- 对象通过 `Key8` 寻址；不做 pin、淘汰、spill 或 reload。

`data_core` 是低层。大多数应用代码应使用 `data_access`，它提供整体对象
guard、批量读取、命名 Key 和过滤清除。

```rust
use data_core::{ContainerKind, Key8, TypeId, TypeSchema, TypeStore};

let schema = TypeSchema::numbered("tracks", ContainerKind::List);
let store: TypeStore<Vec<i64>> = TypeStore::new(TypeId(1), schema);

store.write().insert(Key8::default(), vec![1, 2, 3]).unwrap();
```
