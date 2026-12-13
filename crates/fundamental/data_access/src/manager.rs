//! 类型注册表与全类型操作。
//!
//! 分配 `TypeId`，保存类型擦除接口，并提供全量/多类型清除。

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use data_core::{DataError, Key8, KeyFilter, ObjectId, TypeId, TypeSchema, TypeStore};
use parking_lot::RwLock;

use crate::handle::TypeHandle;
use crate::object::{ObjectMeta, ObjectRef};

/// 一次全类型清除删除的对象数量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeClear {
    /// 被清除的类型。
    pub type_id: TypeId,
    /// 本次删除的对象数量。
    pub removed: usize,
    /// 清除完成后的类型版本。
    pub version: u64,
}

/// 清除多个类型后的汇总结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClearReport {
    /// 所有类型合计删除的对象数量。
    pub total: usize,
    /// 每个类型各自的清除结果。
    pub per_type: Vec<TypeClear>,
}

/// 注册表需要的对象安全操作。
trait TypeApi: Send + Sync {
    /// 返回类型标识。
    fn id(&self) -> TypeId;
    /// 返回不可变 schema。
    fn schema(&self) -> &TypeSchema;
    /// 返回对象数量。
    fn len(&self) -> usize;
    /// 返回类型版本。
    fn version(&self) -> u64;
    /// 清空该类型并返回结果。
    fn clear_all(&self) -> TypeClear;
    /// 按过滤器清除该类型。
    fn clear_where(&self, filter: &KeyFilter) -> Result<usize, DataError>;
    /// 按对象 id 判断是否存在。
    fn contains_id(&self, id: ObjectId) -> bool;
    /// 读取对象元数据。
    fn object_meta(&self, object: ObjectRef) -> Result<ObjectMeta, DataError>;
}

struct StoreApi<T> {
    /// 被擦除类型的具体 store。
    store: Arc<TypeStore<T>>,
}

impl<T: Send + Sync + 'static> TypeApi for StoreApi<T> {
    fn id(&self) -> TypeId {
        self.store.id()
    }

    fn schema(&self) -> &TypeSchema {
        self.store.schema()
    }

    fn len(&self) -> usize {
        self.store.len()
    }

    fn version(&self) -> u64 {
        self.store.version()
    }

    fn clear_all(&self) -> TypeClear {
        let mut data = self.store.write();
        let removed = data.clear();
        TypeClear {
            type_id: self.id(),
            removed,
            version: data.version(),
        }
    }

    fn clear_where(&self, filter: &KeyFilter) -> Result<usize, DataError> {
        filter.validate(true)?;
        let mut data = self.store.write();
        Ok(data.retain(|key, _| !filter.matches(key)))
    }

    fn contains_id(&self, id: ObjectId) -> bool {
        self.store.read().contains_id(id)
    }

    fn object_meta(&self, object: ObjectRef) -> Result<ObjectMeta, DataError> {
        if object.type_id != self.id() {
            return Err(DataError::SchemaMismatch);
        }
        let data = self.store.read();
        let version = data
            .entry_version(object.object_id)
            .ok_or(DataError::StaleObject)?;
        let key = data
            .key_for_id(object.object_id)
            .ok_or(DataError::StaleObject)?;
        Ok(ObjectMeta {
            type_id: self.id(),
            object_id: object.object_id,
            key,
            version,
        })
    }
}

/// 进程内所有数据类型的注册表。
pub struct DataManager {
    /// 下一个可分配的类型编号。
    next_id: AtomicU32,
    /// TypeId 到类型擦除接口的映射。
    types: RwLock<HashMap<TypeId, Arc<dyn TypeApi>>>,
}

// 实现说明（靠近实现，避免头部说明漂移）：
//
// 注册：
//   TypeId 由原子计数器分配；
//   注册表只保存类型擦除接口；
//   业务句柄由 register 直接返回；
//   注册不预分配对象。
//
// 查询：
//   len/version/schema 按 TypeId 查找；
//   查找时短暂持有注册表读锁；
//   返回后不再持有注册表锁。
//
// 清除：
//   单类型清除走 TypeApi；
//   多类型清除先校验目标唯一性；
//   再按 TypeId 升序解析全部类型；
//   最后逐个执行，避免缺失类型导致部分清除；
//   每个类型内部原子，跨类型不是全局事务。
//
// 全量清除：
//   保留注册表和 schema；
//   只清空对象；
//   报告每个类型的删除数量和版本。
//
// 错误：
//   未知 TypeId -> TypeNotFound；
//   重复目标 -> DuplicateTypeTarget；
//   空过滤器 -> UnrestrictedClear。
//
// 线程：
//   注册表使用 RwLock；
//   类型存储各自使用自己的锁；
//   清除顺序固定，降低死锁风险。
//
// 观测：
//   使用 ClearReport 记录 removed/version；
//   下游可用版本做缓存失效；
//   全量清除后所有参与类型版本变化。
//
impl DataManager {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU32::new(1),
            types: RwLock::new(HashMap::new()),
        }
    }

    /// 注册一个数据类型并返回其类型化 handle。
    pub fn register<T: Send + Sync + 'static>(&self, schema: TypeSchema) -> TypeHandle<T> {
        // 注册只分配 id 并建立类型擦除适配器，不预分配对象。
        let raw = self.next_id.fetch_add(1, Ordering::Relaxed);
        let type_id = TypeId(raw);
        let store = Arc::new(TypeStore::new(type_id, schema));
        let api: Arc<dyn TypeApi> = Arc::new(StoreApi {
            store: Arc::clone(&store),
        });
        self.types.write().insert(type_id, api);
        TypeHandle::from_store(store)
    }

    pub fn type_ids(&self) -> Vec<TypeId> {
        let mut ids: Vec<_> = self.types.read().keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    pub fn schema(&self, type_id: TypeId) -> Result<TypeSchema, DataError> {
        self.types
            .read()
            .get(&type_id)
            .map(|api| api.schema().clone())
            .ok_or(DataError::TypeNotFound(type_id))
    }

    pub fn len(&self, type_id: TypeId) -> Result<usize, DataError> {
        self.types
            .read()
            .get(&type_id)
            .map(|api| api.len())
            .ok_or(DataError::TypeNotFound(type_id))
    }

    pub fn version(&self, type_id: TypeId) -> Result<u64, DataError> {
        self.types
            .read()
            .get(&type_id)
            .map(|api| api.version())
            .ok_or(DataError::TypeNotFound(type_id))
    }

    /// 清除所有已注册类型，保留类型注册表。
    pub fn clear_all_data(&self) -> ClearReport {
        // 先快照注册表并按 TypeId 排序，避免长时间持有注册表锁。
        let apis: Vec<_> = {
            let types = self.types.read();
            let mut items: Vec<_> = types
                .iter()
                .map(|(id, api)| (*id, Arc::clone(api)))
                .collect();
            items.sort_unstable_by_key(|(id, _)| *id);
            items
        };
        // 每个类型独立加锁清除；注册表本身保持不变。
        let mut report = ClearReport::default();
        for (_, api) in apis {
            let cleared = api.clear_all();
            report.total += cleared.removed;
            report.per_type.push(cleared);
        }
        report
    }

    fn api_for(&self, type_id: TypeId) -> Result<Arc<dyn TypeApi>, DataError> {
        self.types
            .read()
            .get(&type_id)
            .cloned()
            .ok_or(DataError::TypeNotFound(type_id))
    }

    pub fn clear_type_by_id(&self, type_id: TypeId) -> Result<usize, DataError> {
        // 先克隆出 Arc，随后释放注册表读锁，再执行类型清除。
        let api = self
            .types
            .read()
            .get(&type_id)
            .cloned()
            .ok_or(DataError::TypeNotFound(type_id))?;
        Ok(api.clear_all().removed)
    }

    pub fn clear_where(&self, type_id: TypeId, filter: &KeyFilter) -> Result<usize, DataError> {
        filter.validate(true)?;
        self.api_for(type_id)?.clear_where(filter)
    }

    /// 清除多个类型，每个类型使用自己的过滤器。
    ///
    /// 目标按 `TypeId` 顺序执行，重复的 TypeId 会被拒绝。
    /// 每个类型的清除各自原子；整个批次不是跨类型的全局事务。
    pub fn clear_where_many(
        &self,
        targets: &[(TypeId, KeyFilter)],
    ) -> Result<ClearReport, DataError> {
        // 先校验每个过滤器和 TypeId 唯一性，再解析具体类型。
        let mut seen = std::collections::HashSet::new();
        for (type_id, filter) in targets {
            filter.validate(true)?;
            if !seen.insert(*type_id) {
                return Err(DataError::DuplicateTypeTarget);
            }
        }
        let mut ordered: Vec<_> = targets
            .iter()
            .map(|(type_id, filter)| (*type_id, filter.clone()))
            .collect();
        ordered.sort_unstable_by_key(|(type_id, _)| *type_id);

        // 先解析所有类型再修改，避免缺失 TypeId 导致只清除了一半的批次。
        let apis: Vec<_> = ordered
            .iter()
            .map(|(type_id, _)| self.api_for(*type_id))
            .collect::<Result<_, _>>()?;

        let mut report = ClearReport::default();
        for ((type_id, filter), api) in ordered.into_iter().zip(apis) {
            let removed = api.clear_where(&filter)?;
            let version = api.version();
            report.total += removed;
            report.per_type.push(TypeClear {
                type_id,
                removed,
                version,
            });
        }
        Ok(report)
    }

    /// 用同一个共享过滤器清除多个类型。
    ///
    /// 这里假设所选类型对 `filter` 使用的字段含义相同；含义不同时请使用
    /// [`Self::clear_where_many`]。
    pub fn clear_where_types(
        &self,
        types: &[TypeId],
        filter: &KeyFilter,
    ) -> Result<ClearReport, DataError> {
        filter.validate(true)?;
        let mut seen = std::collections::HashSet::new();
        for type_id in types {
            if !seen.insert(*type_id) {
                return Err(DataError::DuplicateTypeTarget);
            }
        }
        let mut ordered = types.to_vec();
        ordered.sort_unstable();

        let apis: Vec<_> = ordered
            .iter()
            .map(|type_id| self.api_for(*type_id))
            .collect::<Result<_, _>>()?;

        let mut report = ClearReport::default();
        for (type_id, api) in ordered.into_iter().zip(apis) {
            let removed = api.clear_where(filter)?;
            let version = api.version();
            report.total += removed;
            report.per_type.push(TypeClear {
                type_id,
                removed,
                version,
            });
        }
        Ok(report)
    }

    pub fn object_meta(&self, object: ObjectRef) -> Result<ObjectMeta, DataError> {
        self.types
            .read()
            .get(&object.type_id)
            .cloned()
            .ok_or(DataError::TypeNotFound(object.type_id))?
            .object_meta(object)
    }

    pub fn contains(&self, type_id: TypeId, object_id: ObjectId) -> Result<bool, DataError> {
        self.types
            .read()
            .get(&type_id)
            .map(|api| api.contains_id(object_id))
            .ok_or(DataError::TypeNotFound(type_id))
    }
}

// DataManager 默认从空注册表开始。
// TypeId 从 1 开始分配，0 不使用。
// 注册表本身不持有对象数据。
// 类型擦除接口只暴露清除和元数据。
// 业务读写仍应使用具体 TypeHandle。
// 多类型清除按 TypeId 升序。
// 清除前会先解析所有目标类型。
// 类型缺失不会留下部分清除。
// 重复 TypeId 返回 DuplicateTypeTarget。
// 空过滤器返回 UnrestrictedClear。
// clear_all_data 保留注册表。
// 单类型清除只影响该类型。
// 版本查询用于缓存失效。
// schema 查询返回克隆，调用方不能修改内部元数据。
// len 查询会短暂持有类型读锁。
// contains 按 ObjectId 判断。
// object_meta 需要类型和对象都存在。
// 清除报告包含每个类型的版本。
// 清除报告不保证跨类型原子。
// 注册不会自动删除旧类型。
// 当前没有 remove_type。
// 类型生命周期由进程管理。
// 注册顺序不影响清除顺序。
// 清除顺序固定可降低死锁风险。
// 清除方法返回 Result，便于上层处理。
// 全量清除可用于重新加载场景。
// 评估任务应在清除前完成快照。
// 下游缓存应同时记录 TypeId 和 version。
// 多类型清除失败时可能已清除前面的类型。
// 需要严格原子性时应在更高层做版本化。

// 注册表默认空。
// TypeId 从 1 开始分配。
// 注册表不持有 payload。
// 类型擦除接口只做清除和元数据。
// 业务读写使用 TypeHandle。
// 多类型清除按 TypeId 升序。
// 清除前先解析所有目标。
// 类型缺失不会部分清除。
// 重复目标返回错误。
// 空过滤器返回错误。
// clear_all_data 保留注册表。
// 单类型清除只影响该类型。
// 版本可用于缓存失效。
// schema 返回克隆。
// len 会短暂加锁。
// contains 按 ObjectId 判断。
// object_meta 需要类型和对象存在。
// 清除报告包含每个类型的版本。
// 清除报告不保证跨类型原子。
// 注册不会删除旧类型。
// 当前没有 remove_type。
// 类型生命周期由进程管理。
// 注册顺序不影响清除顺序。
// 固定清除顺序降低死锁风险。
// 全量清除用于重新加载场景。

impl Default for DataManager {
    fn default() -> Self {
        Self::new()
    }
}

/// 为持有 Key 且需要整体对象引用的调用方提供的便捷函数。
pub fn object_ref(handle_type: TypeId, object_id: ObjectId, key: Key8) -> ObjectRef {
    ObjectRef {
        type_id: handle_type,
        object_id,
        key,
    }
}
