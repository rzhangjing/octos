//! 按类型划分的存储：对象 slot map 加主键索引。
//!
//! 一个 `TypeStore<T>` 拥有一个 `RwLock<TypeData<T>>`。因此整个类型就是
//! 并发单位：单对象 CRUD、整容器访问和全类型扫描共享同一把锁，看到同一个
//! 一致版本。

use std::collections::{BTreeMap, HashMap, HashSet};

use parking_lot::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use slotmap::SlotMap;

use crate::{DataError, Key8, TypeId, TypeSchema};

slotmap::new_key_type! {
    /// 类型内一个对象的稳定标识。
    pub struct ObjectId;
}

/// 一个已存储对象。
#[derive(Clone, Debug)]
pub struct Entry<T> {
    /// 对象的 8 字段主键。
    pub key: Key8,
    /// 对象 payload，具体类型由 TypeStore 的泛型参数决定。
    pub value: T,
    /// 对象级版本，用于乐观更新和 guard 提交。
    pub version: u64,
}

/// 一个类型中带索引的内容。
pub struct TypeData<T> {
    /// 真实对象存储；SlotMap 保证删除后 id 不会立即复用。
    slots: SlotMap<ObjectId, Entry<T>>,
    /// 有序主索引，支持前缀、范围和顺序遍历。
    by_key: BTreeMap<Key8, ObjectId>,
    /// 哈希主索引，支持 O(1) 全键定位。
    by_hash: HashMap<Key8, ObjectId>,
    /// 类型级版本，所有对象共享的一次修改计数。
    version: u64,
}

// 实现说明（放在实现附近，避免文件头随代码演进失真）：
//
// 1. 数据布局
//    slots 保存 Entry，是唯一真实数据源；
//    by_key 保存有序索引，服务前缀/范围；
//    by_hash 保存哈希索引，服务全键 O(1)。
//
// 2. 写入顺序
//    先校验 Key，再写 slots，再同步两份索引，最后递增版本。
//    任何一步失败都不应留下部分更新。
//
// 3. 删除顺序
//    从 slots 取出 Entry，再用 Entry.key 清理两份索引。
//    这样即使索引和 Key 不一致，也能定位到对应索引项。
//
// 4. 换键
//    ObjectId 不变，只更新 Entry.key 和两份索引。
//    目标 Key 已存在时返回 DuplicateKey。
//
// 5. 批量插入
//    先完整校验批次内部和已有 Key，再插入。
//    批次为空不改变版本。
//
// 6. 整体替换
//    旧内容全部丢弃，旧 ObjectId 不再有效。
//    调用方持有的 ObjectRef 需要重新获取。
//
// 7. 过滤删除
//    先收集命中的 ObjectId，再逐个删除。
//    存活对象的 ObjectId 保持不变。
//
// 8. 版本
//    新对象版本为 1；
//    成功修改同时递增对象版本和类型版本；
//    只读访问不递增；
//    失败操作在修改前返回。
//
// 9. 复杂度
//    全键 O(1)；前缀 O(log n + k)；
//    插入/删除 O(log n)；过滤删除 O(n + k log n)；
//    全类型清空 O(1)。
//
// 10. 线程
//    类型锁是唯一边界；不同 TypeStore 可并行；
//    不允许在持有同一类型锁时重入。
//
impl<T> TypeData<T> {
    /// 创建一个空类型数据。
    pub fn new() -> Self {
        // `with_key` 让 SlotMap 生成带 generation 的对象 id。
        Self {
            slots: SlotMap::with_key(),
            by_key: BTreeMap::new(),
            by_hash: HashMap::new(),
            version: 0,
        }
    }

    /// 类型中的对象数量。
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// 类型是否为空。
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// 单调递增的类型版本。每次变更递增一次。
    pub fn version(&self) -> u64 {
        self.version
    }

    /// 按主键判断对象是否存在。
    pub fn contains_key(&self, key: &Key8) -> bool {
        self.by_hash.contains_key(key)
    }

    /// 按稳定对象 id 判断是否存在；用于验证 `ObjectRef`。
    pub fn contains_id(&self, id: ObjectId) -> bool {
        self.slots.contains_key(id)
    }

    /// 主键对应的稳定对象 id。
    pub fn id_for_key(&self, key: &Key8) -> Option<ObjectId> {
        self.by_hash.get(key).copied()
    }

    /// 稳定对象 id 当前对应的主键。
    pub fn key_for_id(&self, id: ObjectId) -> Option<Key8> {
        self.slots.get(id).map(|entry| entry.key)
    }

    /// 按主键读取对象 payload。
    pub fn get(&self, key: &Key8) -> Option<&T> {
        // 哈希索引只保存 id，真实值始终从 SlotMap 取，避免两份数据。
        let id = *self.by_hash.get(key)?;
        self.slots.get(id).map(|entry| &entry.value)
    }

    /// 按稳定 id 读取对象 payload。
    pub fn get_by_id(&self, id: ObjectId) -> Option<&T> {
        self.slots.get(id).map(|entry| &entry.value)
    }

    /// 按主键取得可变 payload；不自动递增版本，调用方应使用 `update_by_id`。
    pub fn get_mut(&mut self, key: &Key8) -> Option<&mut T> {
        let id = *self.by_hash.get(key)?;
        self.slots.get_mut(id).map(|entry| &mut entry.value)
    }

    /// 按稳定 id 取得可变 payload；供 write guard 使用。
    pub fn get_by_id_mut(&mut self, id: ObjectId) -> Option<&mut T> {
        self.slots.get_mut(id).map(|entry| &mut entry.value)
    }

    /// 读取对象级版本；对象不存在时返回 `None`。
    pub fn entry_version(&self, id: ObjectId) -> Option<u64> {
        self.slots.get(id).map(|entry| entry.version)
    }

    /// 按主键顺序遍历对象。
    pub fn iter_ordered(&self) -> impl Iterator<Item = (&Key8, &T)> {
        self.by_key
            .iter()
            .filter_map(move |(key, id)| self.slots.get(*id).map(|entry| (key, &entry.value)))
    }

    /// 按 slot 顺序遍历对象，顺序不保证。
    pub fn iter(&self) -> impl Iterator<Item = (&Key8, &T)> {
        self.slots.values().map(|entry| (&entry.key, &entry.value))
    }

    /// 按 slot 顺序进行可变遍历。
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&Key8, &mut T)> {
        self.slots
            .values_mut()
            .map(|entry| (&entry.key, &mut entry.value))
    }

    /// 按主键顺序返回 Key。
    pub fn keys(&self) -> impl Iterator<Item = Key8> + '_ {
        self.by_key.keys().copied()
    }

    /// 按主键顺序返回对象 id。
    pub fn ids(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.by_key.values().copied()
    }

    /// 插入一个对象；Key 必须唯一。
    pub fn insert(&mut self, key: Key8, value: T) -> Result<ObjectId, DataError> {
        // 先检查哈希索引，避免 SlotMap 里留下孤儿对象。
        if self.by_hash.contains_key(&key) {
            return Err(DataError::DuplicateKey);
        }
        // 新对象的对象版本从 1 开始，类型版本随后递增。
        let id = self.slots.insert(Entry {
            key,
            value,
            version: 1,
        });
        self.by_key.insert(key, id);
        self.by_hash.insert(key, id);
        self.version = self.version.wrapping_add(1);
        Ok(id)
    }

    /// 原子插入一批对象：要么所有 Key 都空闲并全部插入，要么完全不改变。
    pub fn insert_many(&mut self, items: Vec<(Key8, T)>) -> Result<Vec<ObjectId>, DataError> {
        // 先完整校验：既要和已有 Key 去重，也要处理批次内部重复。
        let mut seen = HashSet::with_capacity(items.len());
        for (key, _) in &items {
            if self.by_hash.contains_key(key) || !seen.insert(*key) {
                return Err(DataError::DuplicateKey);
            }
        }
        // 校验通过后再真正插入，避免产生半批数据。
        let mut ids = Vec::with_capacity(items.len());
        for (key, value) in items {
            let id = self.slots.insert(Entry {
                key,
                value,
                version: 1,
            });
            self.by_key.insert(key, id);
            self.by_hash.insert(key, id);
            ids.push(id);
        }
        if !ids.is_empty() {
            self.version = self.version.wrapping_add(1);
        }
        Ok(ids)
    }

    /// 替换整个类型的内容；旧对象 id 不再保留。
    pub fn replace_all(&mut self, items: Vec<(Key8, T)>) -> Result<(), DataError> {
        // 整体替换只关心新批次内部的重复；旧内容会被全部丢弃。
        let mut seen = HashSet::with_capacity(items.len());
        for (key, _) in &items {
            if !seen.insert(*key) {
                return Err(DataError::DuplicateKey);
            }
        }
        self.slots.clear();
        self.by_key.clear();
        self.by_hash.clear();
        for (key, value) in items {
            let id = self.slots.insert(Entry {
                key,
                value,
                version: 1,
            });
            self.by_key.insert(key, id);
            self.by_hash.insert(key, id);
        }
        self.version = self.version.wrapping_add(1);
        Ok(())
    }

    /// 按 Key 删除一个对象。
    pub fn remove(&mut self, key: &Key8) -> Option<T> {
        let id = *self.by_hash.get(key)?;
        self.remove_by_id(id)
    }

    /// 按 id 删除一个对象。
    pub fn remove_by_id(&mut self, id: ObjectId) -> Option<T> {
        let removed = self.remove_by_id_inner(id);
        if removed.is_some() {
            self.version = self.version.wrapping_add(1);
        }
        removed
    }

    fn remove_by_id_inner(&mut self, id: ObjectId) -> Option<T> {
        // 三份结构必须在同一个临界区内同步删除。
        let entry = self.slots.remove(id)?;
        self.by_key.remove(&entry.key);
        self.by_hash.remove(&entry.key);
        Some(entry.value)
    }

    /// 删除所有对象；返回删除数量。
    pub fn clear(&mut self) -> usize {
        let removed = self.slots.len();
        self.slots.clear();
        self.by_key.clear();
        self.by_hash.clear();
        if removed > 0 {
            self.version = self.version.wrapping_add(1);
        }
        removed
    }

    /// 删除所有 `keep` 返回 false 的对象。
    ///
    /// 存活对象的 id 保持不变。
    pub fn retain<F>(&mut self, mut keep: F) -> usize
    where
        F: FnMut(&Key8, &T) -> bool,
    {
        // 先收集待删除 id，避免在遍历 SlotMap 时同时修改它。
        let remove: Vec<ObjectId> = self
            .slots
            .iter()
            .filter_map(|(id, entry)| {
                if keep(&entry.key, &entry.value) {
                    None
                } else {
                    Some(id)
                }
            })
            .collect();
        let removed = remove.len();
        for id in remove {
            self.remove_by_id_inner(id);
        }
        if removed > 0 {
            self.version = self.version.wrapping_add(1);
        }
        removed
    }

    /// 在不改变对象 id 的前提下更换主键。
    pub fn rekey(&mut self, old: &Key8, new: Key8) -> Result<(), DataError> {
        // 同键直接成功；换键不能覆盖已有对象。
        if old == &new {
            return Ok(());
        }
        if self.by_hash.contains_key(&new) {
            return Err(DataError::DuplicateKey);
        }
        let id = *self.by_hash.get(old).ok_or(DataError::KeyNotFound)?;
        let entry = self.slots.get_mut(id).ok_or(DataError::StaleObject)?;
        let old_key = entry.key;
        entry.key = new;
        self.by_key.remove(&old_key);
        self.by_hash.remove(&old_key);
        self.by_key.insert(new, id);
        self.by_hash.insert(new, id);
        self.version = self.version.wrapping_add(1);
        Ok(())
    }

    /// 修改一个对象，同时递增对象版本和类型版本。
    pub fn update_by_id<R>(&mut self, id: ObjectId, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        // 对象版本和类型版本同时递增：前者服务乐观更新，后者服务类型快照。
        let entry = self.slots.get_mut(id)?;
        let result = f(&mut entry.value);
        entry.version = entry.version.wrapping_add(1);
        self.version = self.version.wrapping_add(1);
        Some(result)
    }

    /// 在基于 guard 的修改之后递增对象版本。
    pub fn bump_by_id(&mut self, id: ObjectId) {
        if let Some(entry) = self.slots.get_mut(id) {
            entry.version = entry.version.wrapping_add(1);
            self.version = self.version.wrapping_add(1);
        }
    }

    /// 替换一个对象的值并递增版本。
    pub fn set_by_id(&mut self, id: ObjectId, value: T) -> Result<(), DataError> {
        let entry = self.slots.get_mut(id).ok_or(DataError::StaleObject)?;
        entry.value = value;
        entry.version = entry.version.wrapping_add(1);
        self.version = self.version.wrapping_add(1);
        Ok(())
    }

    /// 返回 Key 以 `prefix` 开头的对象 id，按主键顺序排列。
    pub fn ids_with_prefix(&self, prefix: &[i64]) -> Vec<ObjectId> {
        let Some((lo, hi)) = Key8::prefix_range(prefix) else {
            return Vec::new();
        };
        self.by_key.range(lo..=hi).map(|(_, id)| *id).collect()
    }
}

impl<T> Default for TypeData<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// 一个类型的存储及其锁。
pub struct TypeStore<T> {
    /// 注册时分配的类型标识。
    id: TypeId,
    /// 不可变的类型元数据。
    schema: TypeSchema,
    /// 整个类型共用的一把读写锁。
    data: RwLock<TypeData<T>>,
}

// TypeStore 是并发边界：read/write 直接暴露 parking_lot guard。
// 调用方应在 guard 内完成一次逻辑操作，尽快释放。
// len/version 会短暂获取读锁，适合状态展示，不适合紧循环。
// id/schema 不取锁，因为注册后不可变。
// 不要在同一线程重入同一 TypeStore 的写锁。
// 不同 TypeStore 之间没有共享锁，可并行。
// 清除/替换会改变类型版本，下游缓存应据此失效。
// 整体替换后旧 ObjectId 失效。
// 过滤删除保留存活对象的 ObjectId。
// 批量插入失败时不产生部分数据。
// 对象版本用于 update_if，类型版本用于快照/缓存。
// 所有读方法在锁内不会修改索引。

// 存储层只做内存读写，不负责持久化。
// 类型锁是唯一的并发边界。
// 读锁允许并发读，写锁阻塞整个类型。
// 不要在持锁期间执行外部 I/O。
// 不要在回调中重入同一类型。
// 批量操作应尽量合并锁。
// 全类型清空应使用 clear。
// 过滤删除应使用受限过滤器。
// 对象版本和类型版本含义不同。
// 对象版本用于 update_if。
// 类型版本用于快照和缓存失效。
// 整体替换会改变所有对象 id。
// 普通删除不会影响其它对象。
// 换键保留对象 id。
// 索引必须与 SlotMap 同步。
// 前缀查询依赖 BTreeMap 顺序。
// 全键查询依赖 HashMap。
// 删除时先取 Entry 再清理索引。
// 插入失败不会留下孤儿对象。
// 批量插入先校验后写入。
// 空批次不改变版本。
// 过滤删除保留存活对象 id。
// 版本递增发生在成功修改之后。
// 只读访问不改变版本。
// len/version 会短暂加锁。
// id/schema 不取锁。
// read/write 暴露底层 guard。
// 调用方应尽快释放 guard。
// 不同 TypeStore 可以并行。
// 类型之间没有共享锁。
// 清除后下游缓存应失效。
// 替换后旧 ObjectRef 失效。
// 删除后 ObjectRef 返回 Stale。
// 测试应覆盖索引同步。
// 测试应覆盖版本语义。
// 测试应覆盖批量原子性。
// 测试应覆盖换键。
// 测试应覆盖过滤删除。
// 测试应覆盖整体替换。
// 实现变更后同步更新本节说明。

impl<T> TypeStore<T> {
    /// 创建一个带类型标识和 schema 的空 store。
    pub fn new(id: TypeId, schema: TypeSchema) -> Self {
        Self {
            id,
            schema,
            data: RwLock::new(TypeData::new()),
        }
    }

    /// 返回类型标识。
    pub fn id(&self) -> TypeId {
        self.id
    }

    /// 返回不可变 schema。
    pub fn schema(&self) -> &TypeSchema {
        &self.schema
    }

    /// 获取类型读锁；调用方应尽量缩短持有时间。
    pub fn read(&self) -> RwLockReadGuard<'_, TypeData<T>> {
        self.data.read()
    }

    /// 获取类型写锁；会阻塞该类型的所有读写。
    pub fn write(&self) -> RwLockWriteGuard<'_, TypeData<T>> {
        self.data.write()
    }

    /// 读取对象数量；内部短暂获取读锁。
    pub fn len(&self) -> usize {
        self.data.read().len()
    }

    /// 判断类型是否为空；内部短暂获取读锁。
    pub fn is_empty(&self) -> bool {
        self.data.read().is_empty()
    }

    /// 读取类型版本；内部短暂获取读锁。
    pub fn version(&self) -> u64 {
        self.data.read().version()
    }
}

#[cfg(test)]
mod tests {
    use super::{TypeData, TypeStore};
    use crate::{ContainerKind, DataError, Key8, TypeId, TypeSchema};

    fn key(value: i64) -> Key8 {
        Key8::new([value, 0, 0, 0, 0, 0, 0, 0])
    }

    // 测试 `insert_get_remove_round_trip`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn insert_get_remove_round_trip() {
        let mut data = TypeData::new();
        let id = data.insert(key(1), "one").unwrap();
        assert_eq!(data.get(&key(1)), Some(&"one"));
        assert_eq!(data.get_by_id(id), Some(&"one"));
        assert_eq!(data.remove(&key(1)), Some("one"));
        assert!(data.is_empty());
        assert_eq!(data.version(), 2);
    }

    // 测试 `insert_many_is_all_or_nothing`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn insert_many_is_all_or_nothing() {
        let mut data = TypeData::new();
        data.insert(key(1), "one").unwrap();
        let result = data.insert_many(vec![(key(2), "two"), (key(1), "again")]);
        assert_eq!(result, Err(DataError::DuplicateKey));
        assert_eq!(data.len(), 1);
        assert!(!data.contains_key(&key(2)));
    }

    // 测试 `replace_all_preserves_no_old_ids`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn replace_all_preserves_no_old_ids() {
        let mut data = TypeData::new();
        let old = data.insert(key(1), "one").unwrap();
        data.replace_all(vec![(key(2), "two")]).unwrap();
        assert!(!data.contains_id(old));
        assert_eq!(data.get(&key(2)), Some(&"two"));
    }

    // 测试 `retain_keeps_surviving_ids`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn retain_keeps_surviving_ids() {
        let mut data = TypeData::new();
        let kept = data.insert(key(1), 10).unwrap();
        data.insert(key(2), 20).unwrap();
        assert_eq!(data.retain(|_, value| *value == 10), 1);
        assert!(data.contains_id(kept));
        assert_eq!(data.len(), 1);
    }

    // 测试 `prefix_index_is_ordered`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn prefix_index_is_ordered() {
        let mut data = TypeData::new();
        data.insert(Key8::new([1, 5, 0, 0, 0, 0, 0, 0]), ())
            .unwrap();
        data.insert(Key8::new([1, 2, 0, 0, 0, 0, 0, 0]), ())
            .unwrap();
        data.insert(Key8::new([2, 0, 0, 0, 0, 0, 0, 0]), ())
            .unwrap();
        let ids = data.ids_with_prefix(&[1]);
        assert_eq!(ids.len(), 2);
        assert_eq!(data.get(&Key8::new([1, 2, 0, 0, 0, 0, 0, 0])), Some(&()));
    }

    // 测试 `rekey_moves_both_indexes`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn rekey_moves_both_indexes() {
        let mut data = TypeData::new();
        let id = data.insert(key(1), 1).unwrap();
        data.rekey(&key(1), key(2)).unwrap();
        assert!(!data.contains_key(&key(1)));
        assert_eq!(data.id_for_key(&key(2)), Some(id));
        assert_eq!(data.get(&key(2)), Some(&1));
    }

    // 测试 `store_exposes_type_metadata`：检查公开行为是否符合预期。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    // 断言失败时优先检查存储布局、索引同步和版本语义。
    #[test]
    fn store_exposes_type_metadata() {
        let schema = TypeSchema::numbered("demo", ContainerKind::Scalar);
        let store: TypeStore<i64> = TypeStore::new(TypeId(7), schema.clone());
        assert_eq!(store.id(), TypeId(7));
        assert_eq!(store.schema(), &schema);
        store.write().insert(key(1), 1).unwrap();
        assert_eq!(store.len(), 1);
    }
}
