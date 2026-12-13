//! 对一个已注册类型的类型化访问。
//!
//! 提供单对象 CRUD、批量读写、全类型遍历/快照和过滤清除。
//! 所有操作共用该类型的一把 `RwLock`。

use std::ops::ControlFlow;
use std::sync::Arc;

use data_core::{DataError, Key8, KeyFilter, ObjectId, TypeId, TypeSchema, TypeStore};

use crate::object::{
    BatchRead, ObjectMeta, ObjectReadGuard, ObjectRef, ObjectWriteGuard, TypeSnapshot,
};

/// 一个 [`TypeStore`] 的类型化外观。
///
/// handle 克隆代价很低。底层 store 是并发单位：每次读写和每个全类型操作
/// 都经过它的那一把 `RwLock`。
pub struct TypeHandle<T> {
    /// 共享的类型存储；克隆 handle 只增加一次 Arc 引用。
    store: Arc<TypeStore<T>>,
}

// handle 克隆只增加 Arc 引用，不复制数据。
// 克隆适合短时间传给渲染或查询函数。
// 不要把 handle 和它产生的 guard 一起长期保存。
// guard 的生命周期受 borrow checker 约束。
// 批量方法应复用同一个 handle。
// 错误类型统一为 DataError，调用方可用 ? 传播。
// 回调内不要再次访问同一 handle。
// 只读元数据方法尽量在锁外完成。
// 清除方法会改变类型版本。
// 快照方法会复制 payload，需注意内存成本。
// bulk_replace 会丢弃旧 ObjectId。
// rekey 不改变 ObjectId，只改变主键索引。
// clear_contents 保留对象，只重置内容。
// update_if 失败不修改数据。
// read_many 的 found 顺序与输入一致。
// missing 中保留未找到的 Key。
// snapshot_keys 会跳过不存在的 Key。
// query_keys 受 limit 限制。
// 前缀查询按主键顺序返回。
// for_each 在回调 Break 时停止。
// try_for_each 的 ? 会释放 guard 后返回。
// 写入 guard 只在 DerefMut 后递增版本。
// 只读调用 get_mut 不改版本。
// 删除后 ObjectRef 返回 StaleObject。
// 类型不匹配的 ObjectRef 返回 SchemaMismatch。
// 整体替换后 ObjectRef 失效。

// handle 只增加 Arc 引用，不复制数据。
// 克隆适合短时间传递。
// 不要把 handle 与 guard 长期一起保存。
// 批量操作应复用同一个 handle。
// guard 生命周期由 borrow checker 保证。
// 回调内不能重入同一 handle。
// 错误统一用 DataError 传播。
// 元数据方法尽量短锁。
// 清除方法会改变类型版本。
// 快照会复制 payload。
// bulk_replace 丢弃旧 id。
// rekey 保留 ObjectId。
// clear_contents 保留对象。
// update_if 失败不修改。
// read_many 保持输入顺序。
// missing 保存未找到的 Key。
// snapshot_keys 跳过缺失 Key。
// query_keys 受 limit 限制。
// for_each 支持 Break。
// try_for_each 支持错误传播。

impl<T> Clone for TypeHandle<T> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
        }
    }
}

impl<T> TypeHandle<T> {
    pub(crate) fn from_store(store: Arc<TypeStore<T>>) -> Self {
        Self { store }
    }

    /// 返回类型标识。
    pub fn id(&self) -> TypeId {
        self.store.id()
    }

    /// 返回类型 schema；用于 UI 展示字段含义。
    pub fn schema(&self) -> &TypeSchema {
        self.store.schema()
    }

    /// 返回对象数量；会短暂获取类型读锁。
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// 判断类型是否为空。
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// 返回类型版本，可用于缓存失效判断。
    pub fn version(&self) -> u64 {
        self.store.version()
    }
}

// 实现说明（靠近实现，文件头只保留用途）：
//
// 单对象：
//   read 先拿读锁再查 id；
//   write 直接拿写锁；
//   update 在写锁内执行闭包并递增版本；
//   update_if 在同一写锁内比较版本，避免 TOCTOU。
//
// 批量：
//   read_many 只加一次读锁，返回借用切片；
//   update_many 先校验所有 Key，再执行闭包；
//   缺失 Key 不产生部分更新。
//
// 全类型：
//   for_each 适合短遍历；
//   try_for_each 支持错误传播；
//   query_keys 先取 Key，再批量读；
//   snapshot_* 在锁内复制，随后无锁。
//
// 清除：
//   clear_contents 只重置 payload；
//   clear_type 删除全部对象；
//   clear_where 要求受限过滤器；
//   clear_by_fields 是便捷封装。
//
// 版本：
//   新对象版本为 1；
//   成功修改递增；
//   只读访问不递增；
//   写 guard 只在 DerefMut 后提交版本。
//
// 错误：
//   缺 Key -> KeyNotFound；
//   缺 id -> StaleObject；
//   类型不符 -> SchemaMismatch；
//   版本过期 -> VersionConflict。
//
// 锁：
//   所有方法只操作当前类型；
//   不提供跨类型事务；
//   回调内不能再次调用同一个 handle。
//
// 性能：
//   百万行对象应一次 guard 读完；
//   不要逐条 read；
//   批量 API 比为每个对象加锁更划算。
//
impl<T: Send + Sync + 'static> TypeHandle<T> {
    /// 插入一个整体对象；Key 已存在时失败。
    pub fn insert(&self, key: Key8, value: T) -> Result<ObjectId, DataError> {
        self.store.write().insert(key, value)
    }

    /// 插入一个对象并返回其稳定引用。
    pub fn insert_ref(&self, key: Key8, value: T) -> Result<ObjectRef, DataError> {
        // 先走正常插入路径，成功后再组装稳定引用。
        let object_id = self.insert(key, value)?;
        Ok(ObjectRef {
            type_id: self.id(),
            object_id,
            key,
        })
    }

    /// 读取一个整体对象；guard 解引用为 `T`。
    pub fn read(&self, key: Key8) -> Result<ObjectReadGuard<'_, T>, DataError> {
        // 读锁和索引查询在同一个临界区内完成，避免查到 id 后对象被删除。
        let guard = self.store.read();
        let id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        Ok(ObjectReadGuard::new(guard, id, key))
    }

    /// [`Self::read`] 的别名。
    pub fn get(&self, key: Key8) -> Result<ObjectReadGuard<'_, T>, DataError> {
        self.read(key)
    }

    /// 通过稳定引用读取一个整体对象。
    pub fn read_ref(&self, object: &ObjectRef) -> Result<ObjectReadGuard<'_, T>, DataError> {
        if object.type_id != self.id() {
            return Err(DataError::SchemaMismatch);
        }
        // ObjectRef 可能来自旧版本，必须重新确认对象 id 仍然存在。
        let guard = self.store.read();
        if !guard.contains_id(object.object_id) {
            return Err(DataError::StaleObject);
        }
        let key = guard
            .key_for_id(object.object_id)
            .ok_or(DataError::StaleObject)?;
        Ok(ObjectReadGuard::new(guard, object.object_id, key))
    }

    /// 写入一个整体对象；通过 guard 修改会递增版本。
    pub fn write(&self, key: Key8) -> Result<ObjectWriteGuard<'_, T>, DataError> {
        // 写锁会阻塞整个类型；调用方应保持 guard 短生命周期。
        let guard = self.store.write();
        let id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        Ok(ObjectWriteGuard::new(guard, id, key))
    }

    /// [`Self::write`] 的别名。
    pub fn get_mut(&self, key: Key8) -> Result<ObjectWriteGuard<'_, T>, DataError> {
        self.write(key)
    }

    /// 从 store 中复制出一个对象。
    pub fn read_cloned(&self, key: Key8) -> Result<T, DataError>
    where
        T: Clone,
    {
        Ok(self.read(key)?.clone())
    }

    /// 修改一个整体对象。
    pub fn update<R>(&self, key: Key8, f: impl FnOnce(&mut T) -> R) -> Result<R, DataError> {
        // 写锁内完成“查 id -> 修改 -> 版本递增”，外部看不到中间状态。
        let mut guard = self.store.write();
        let id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        guard.update_by_id(id, f).ok_or(DataError::StaleObject)
    }

    /// 仅在当前版本匹配时修改一个对象。
    pub fn update_if<R>(
        &self,
        key: Key8,
        expected_version: u64,
        f: impl FnOnce(&mut T) -> R,
    ) -> Result<R, DataError> {
        let mut guard = self.store.write();
        let id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        // 版本检查必须和修改在同一把写锁内完成，避免 TOCTOU。
        if guard.entry_version(id) != Some(expected_version) {
            return Err(DataError::VersionConflict);
        }
        guard.update_by_id(id, f).ok_or(DataError::StaleObject)
    }

    /// 替换一个整体对象的值。
    pub fn replace(&self, key: Key8, value: T) -> Result<(), DataError> {
        // 整体替换保留对象 id，只递增对象版本和类型版本。
        let mut guard = self.store.write();
        let id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        guard.set_by_id(id, value)
    }

    /// 清空一个对象的容器内容，保留对象本身。
    pub fn clear_contents(&self, key: Key8) -> Result<(), DataError>
    where
        T: Default,
    {
        self.replace(key, T::default())
    }

    /// 删除一个对象；返回是否真的删除了对象。
    pub fn remove(&self, key: Key8) -> Result<bool, DataError> {
        let mut guard = self.store.write();
        Ok(guard.remove(&key).is_some())
    }

    /// 判断 Key 是否存在。
    pub fn contains(&self, key: Key8) -> bool {
        self.store.read().contains_key(&key)
    }

    /// 更换对象主键；对象 id 保持不变。
    pub fn rekey(&self, old: Key8, new: Key8) -> Result<(), DataError> {
        self.store.write().rekey(&old, new)
    }

    /// 对一个整体对象做快照。
    pub fn snapshot(&self, key: Key8) -> Result<Arc<T>, DataError>
    where
        T: Clone,
    {
        Ok(Arc::new(self.read_cloned(key)?))
    }

    /// 在一把类型写锁下修改多个对象。
    ///
    /// 所有 Key 先校验，再执行任何回调；缺失 Key 不会留下部分更新的批次。
    pub fn update_many<F>(&self, keys: &[Key8], mut f: F) -> Result<usize, DataError>
    where
        F: FnMut(Key8, &mut T),
    {
        let mut guard = self.store.write();
        // 先全部查 id；任何一个缺失都不会执行回调。
        let ids: Vec<_> = keys
            .iter()
            .map(|key| guard.id_for_key(key).ok_or(DataError::KeyNotFound))
            .collect::<Result<Vec<_>, _>>()?;
        for (key, id) in keys.iter().zip(ids) {
            guard.update_by_id(id, |value| f(*key, value));
        }
        Ok(keys.len())
    }

    /// 在一把类型读锁下读取多个对象。
    pub fn read_many<R>(&self, keys: &[Key8], f: impl FnOnce(BatchRead<'_, T>) -> R) -> R {
        // 一次读锁覆盖整批 Key，避免逐条加锁。
        let guard = self.store.read();
        let mut found = Vec::with_capacity(keys.len());
        let mut missing = Vec::new();
        for key in keys {
            match guard.id_for_key(key) {
                Some(id) => {
                    if let Some(value) = guard.get_by_id(id) {
                        found.push((*key, value));
                    } else {
                        missing.push(*key);
                    }
                }
                None => missing.push(*key),
            }
        }
        f(BatchRead { found, missing })
    }

    /// 按 Key 顺序遍历所有对象，直到回调要求停止。
    pub fn for_each<F>(&self, mut f: F)
    where
        F: FnMut(&Key8, &T) -> ControlFlow<()>,
    {
        // 迭代器按主键顺序返回；回调返回 Break 时立即停止并释放读锁。
        let guard = self.store.read();
        for (key, value) in guard.iter_ordered() {
            if f(key, value).is_break() {
                break;
            }
        }
    }

    /// 可失败的全类型遍历，支持可选的提前返回值。
    pub fn try_for_each<R, F>(&self, mut f: F) -> Result<Option<R>, DataError>
    where
        F: FnMut(&Key8, &T) -> Result<ControlFlow<R>, DataError>,
    {
        // `?` 在锁内向外传播回调错误；guard 随后自动释放，不会死锁。
        let guard = self.store.read();
        for (key, value) in guard.iter_ordered() {
            if let ControlFlow::Break(result) = f(key, value)? {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }

    /// 返回匹配过滤器的 Key，按 Key 顺序排列，受 `limit` 限制
    /// （`usize::MAX` 表示实际上不限制）。
    pub fn query_keys(&self, filter: &KeyFilter, limit: usize) -> Result<Vec<Key8>, DataError> {
        filter.validate(false)?;
        if limit == 0 {
            return Ok(Vec::new());
        }
        // 有前导等值字段时走 BTree 前缀；否则退化为有序扫描。
        let guard = self.store.read();
        let mut keys = Vec::new();

        if let Some(prefix) = filter.leading_eq_prefix() {
            if prefix.len() == 8 {
                if let Some(id) = guard.id_for_key(&Key8(prefix.try_into().expect("eight fields")))
                {
                    if let Some(key) = guard.key_for_id(id) {
                        if filter.matches(&key) {
                            keys.push(key);
                        }
                    }
                }
                return Ok(keys);
            }
            for id in guard.ids_with_prefix(&prefix) {
                if keys.len() >= limit {
                    break;
                }
                if let Some(key) = guard.key_for_id(id) {
                    if filter.matches(&key) {
                        keys.push(key);
                    }
                }
            }
            return Ok(keys);
        }

        for (key, _) in guard.iter_ordered() {
            if keys.len() >= limit {
                break;
            }
            if filter.matches(key) {
                keys.push(*key);
            }
        }
        Ok(keys)
    }

    /// 按主键顺序返回 Key。
    pub fn keys(&self) -> Vec<Key8> {
        // 返回主键快照；调用方随后可以安全地释放锁。
        self.store.read().keys().collect()
    }

    /// 快照所选对象；缺失的 Key 会被跳过。
    pub fn snapshot_keys(&self, keys: &[Key8]) -> Result<Arc<TypeSnapshot<T>>, DataError>
    where
        T: Clone,
    {
        // 快照在单次读锁内完成复制，版本号取自同一临界区。
        let guard = self.store.read();
        let mut entries = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(value) = guard.get(key) {
                entries.push((*key, value.clone()));
            }
        }
        Ok(Arc::new(TypeSnapshot::new(entries, guard.version())))
    }

    /// 快照所有对象。
    pub fn snapshot_all(&self) -> Arc<TypeSnapshot<T>>
    where
        T: Clone,
    {
        let guard = self.store.read();
        let entries = guard
            .iter_ordered()
            .map(|(key, value)| (*key, value.clone()))
            .collect();
        Arc::new(TypeSnapshot::new(entries, guard.version()))
    }

    /// 快照匹配过滤器的对象。
    pub fn snapshot_query(
        &self,
        filter: &KeyFilter,
        limit: usize,
    ) -> Result<Arc<TypeSnapshot<T>>, DataError>
    where
        T: Clone,
    {
        let keys = self.query_keys(filter, limit)?;
        self.snapshot_keys(&keys)
    }

    /// 为一个已存在对象生成引用。
    pub fn object_ref(&self, key: Key8) -> Result<ObjectRef, DataError> {
        // 引用同时保存 Key 和 ObjectId，便于日志和重新解析。
        let guard = self.store.read();
        let object_id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        Ok(ObjectRef {
            type_id: self.id(),
            object_id,
            key,
        })
    }

    pub fn object_meta(&self, key: Key8) -> Result<ObjectMeta, DataError> {
        // 元数据读取不复制 payload，适合 UI 列表。
        let guard = self.store.read();
        let object_id = guard.id_for_key(&key).ok_or(DataError::KeyNotFound)?;
        let version = guard
            .entry_version(object_id)
            .ok_or(DataError::StaleObject)?;
        Ok(ObjectMeta {
            type_id: self.id(),
            object_id,
            key,
            version,
        })
    }

    /// 删除此类型下的所有对象。
    pub fn clear_type(&self) -> usize {
        // 一次写锁内换空 TypeData，返回删除数量。
        self.store.write().clear()
    }

    /// 删除 Key 匹配 `filter` 的对象。
    pub fn clear_where(&self, filter: &KeyFilter) -> Result<usize, DataError> {
        filter.validate(true)?;
        Ok(self.store.write().retain(|key, _| !filter.matches(key)))
    }

    /// 删除某个 Key 字段等于 `value` 的对象。
    pub fn clear_by_field(&self, field: usize, value: i64) -> Result<usize, DataError> {
        self.clear_where(&KeyFilter::new().eq(field, value))
    }

    /// 删除多个 Key 字段同时等于对应值的对象。
    pub fn clear_by_fields(&self, fields: &[(usize, i64)]) -> Result<usize, DataError> {
        // 逐字段 AND 组合；重复字段会在 validate 阶段报冲突。
        let mut filter = KeyFilter::new();
        for (field, value) in fields {
            filter = filter.eq(*field, *value);
        }
        self.clear_where(&filter)
    }

    /// 插入一批对象；要么所有 Key 都空闲并全部插入，要么完全不改变。
    pub fn bulk_insert(&self, items: Vec<(Key8, T)>) -> Result<Vec<ObjectId>, DataError> {
        // 批量插入的原子性由底层 TypeData::insert_many 保证。
        self.store.write().insert_many(items)
    }

    /// 替换此类型的所有对象；旧对象 id 失效。
    pub fn bulk_replace(&self, items: Vec<(Key8, T)>) -> Result<(), DataError> {
        // 整体替换会丢弃所有旧对象 id，调用方需重新获取引用。
        self.store.write().replace_all(items)
    }
}
