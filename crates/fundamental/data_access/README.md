# data_access

基于 `data_core` 的类型化友好访问层。

- `TypeHandle<T>`：整体对象 guard、CRUD、批量读取和全类型清除。
- `ObjectReadGuard<T>` / `ObjectWriteGuard<T>`：访问一个整体 `T`（标量、
  `Vec<T>`、`HashSet<T>`、`BTreeMap<K,V>` 或 `HashMap<K,V>`）。
- `KeySchema`：把业务 Key 结构体转换为 `Key8` 的命名转换。
- `ObjectRef` / `ObjectMeta`：稳定引用和小型元数据视图。
- `KeyFilter`：用于查询和清除的单字段或多字段过滤器。
- `DataManager`：类型注册表、`clear_all_data`、以及带过滤的多类型清除。

```rust
use data_access::{ContainerKind, DataManager, Key8, TypeSchema};

let manager = DataManager::new();
let tracks = manager.register::<Vec<i64>>(
    TypeSchema::numbered("tracks", ContainerKind::List),
);

let key = Key8::new([1, 0, 0, 0, 0, 0, 0, 0]);
tracks.insert(key, vec![1, 2, 3]).unwrap();

let rows = tracks.read(key).unwrap();
for value in rows.iter() {
    println!("{value}");
}
```

清除接口：

```rust
tracks.clear_type();
tracks.clear_by_field(0, 1).unwrap();
tracks.clear_by_fields(&[(0, 1), (1, 2)]).unwrap();

let report = manager.clear_all_data();
```

`data_access` 保持类型级 `RwLock` 模型：一个类型就是一个并发单位。长时间读取
应使用 `snapshot_*`；对象 guard 应当短生命周期使用。
