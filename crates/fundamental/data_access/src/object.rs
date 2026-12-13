//! 整体对象 guard、引用和快照。
//!
//! 提供借用型 guard、稳定 `ObjectRef`、元数据和只读快照。

use std::ops::{Deref, DerefMut};

use data_core::{Key8, ObjectId, RwLockReadGuard, RwLockWriteGuard, TypeData, TypeId};

/// 指向一个类型中某个对象的稳定引用。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ObjectRef {
    /// 对象所属类型。
    pub type_id: TypeId,
    /// 类型内的稳定对象 id。
    pub object_id: ObjectId,
    /// 创建引用时的主键，便于日志和调试。
    pub key: Key8,
}

/// 供通用面板和日志使用的小型元数据视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectMeta {
    /// 对象所属类型。
    pub type_id: TypeId,
    /// 类型内的稳定对象 id。
    pub object_id: ObjectId,
    /// 当前主键；换键后可能和旧 `ObjectRef.key` 不同。
    pub key: Key8,
    /// 当前对象版本，用于乐观更新。
    pub version: u64,
}

/// 对一个整体对象的读访问。
///
/// guard 借用类型的 `RwLock`，因此生命周期必须短于来源 `TypeHandle`，
/// 不能跨长时间计算持有。
pub struct ObjectReadGuard<'a, T> {
    /// 借用的类型读锁。
    guard: RwLockReadGuard<'a, TypeData<T>>,
    /// 被访问对象的稳定 id。
    id: ObjectId,
    /// 被访问对象的主键快照。
    key: Key8,
}

// 实现说明（靠近 guard 实现，文件头只保留用途）：
//
// 读 guard：
//   借用类型读锁；
//   Deref 时按 ObjectId 取对象；
//   读锁期间对象不会被删除。
//
// 写 guard：
//   借用类型写锁；
//   DerefMut 标记 modified；
//   Drop 时统一递增版本。
//
// 快照：
//   拥有型副本；
//   不持有锁；
//   版本取创建时的类型版本。
//
impl<'a, T> ObjectReadGuard<'a, T> {
    pub(crate) fn new(guard: RwLockReadGuard<'a, TypeData<T>>, id: ObjectId, key: Key8) -> Self {
        Self { guard, id, key }
    }

    pub fn object_id(&self) -> ObjectId {
        self.id
    }

    pub fn key(&self) -> Key8 {
        self.key
    }

    pub fn version(&self) -> u64 {
        self.guard.entry_version(self.id).unwrap_or(0)
    }
}

// 读 guard 的 Deref 不复制对象。
// 对象在 guard 持有期间不会被删除。
// guard 不能跨线程发送。
// 需要跨线程时使用 TypeSnapshot。
// ObjectRef 可以长期保存。
// ObjectMeta 适合 UI 列表。
// 批量读取使用 BatchRead，避免每个对象一个 guard。
// 快照版本是类型版本，不是对象版本。

// 读 guard 的 Deref 不复制对象。
// 读锁期间对象不会被删除。
// guard 不能跨线程。
// 跨线程请用快照。
// ObjectRef 可以长期保存。
// ObjectMeta 适合列表展示。
// BatchRead 避免逐对象 guard。
// 快照版本是类型版本。
// 写 guard 只在 DerefMut 后提交版本。
// 只读 get_mut 不改变版本。

impl<T> Deref for ObjectReadGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        // 读 guard 持有期间，其他线程无法删除该对象，因此这里可以安全 expect。
        self.guard
            .get_by_id(self.id)
            .expect("object cannot be removed while its read guard is held")
    }
}

/// 对一个整体对象的写访问。
///
/// 发生可变访问后，guard 析构时会递增对象版本和类型版本，使基于 guard
/// 的修改能被 `update_if` 调用方观察到。
pub struct ObjectWriteGuard<'a, T> {
    /// 借用的类型写锁。
    guard: RwLockWriteGuard<'a, TypeData<T>>,
    /// 被访问对象的稳定 id。
    id: ObjectId,
    /// 被访问对象的主键快照。
    key: Key8,
    /// 是否通过 `DerefMut` 发生过实际修改。
    modified: bool,
}

impl<'a, T> ObjectWriteGuard<'a, T> {
    pub(crate) fn new(guard: RwLockWriteGuard<'a, TypeData<T>>, id: ObjectId, key: Key8) -> Self {
        Self {
            guard,
            id,
            key,
            modified: false,
        }
    }

    pub fn object_id(&self) -> ObjectId {
        self.id
    }

    pub fn key(&self) -> Key8 {
        self.key
    }

    pub fn version(&self) -> u64 {
        self.guard.entry_version(self.id).unwrap_or(0)
    }
}

impl<T> Deref for ObjectWriteGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.guard
            .get_by_id(self.id)
            .expect("object cannot be removed while its write guard is held")
    }
}

impl<T> DerefMut for ObjectWriteGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        // 只要拿到可变引用就认为对象被修改，Drop 时统一提交版本。
        self.modified = true;
        self.guard
            .get_by_id_mut(self.id)
            .expect("object cannot be removed while its write guard is held")
    }
}

impl<T> Drop for ObjectWriteGuard<'_, T> {
    fn drop(&mut self) {
        // 未发生可变访问时不递增版本，避免“只读 get_mut”污染版本号。
        if self.modified {
            self.guard.bump_by_id(self.id);
        }
    }
}

/// 所选对象的不可变、拥有所有权的快照。
#[derive(Clone, Debug)]
pub struct TypeSnapshot<T> {
    /// 按 Key 排序的对象副本。
    entries: Vec<(Key8, T)>,
    /// 创建快照时的类型版本。
    version: u64,
}

impl<T> TypeSnapshot<T> {
    pub(crate) fn new(entries: Vec<(Key8, T)>, version: u64) -> Self {
        Self { entries, version }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Key8, &T)> {
        self.entries.iter().map(|(key, value)| (key, value))
    }

    pub fn get(&self, key: &Key8) -> Option<&T> {
        self.entries
            .iter()
            .find_map(|(candidate, value)| (candidate == key).then_some(value))
    }
}

/// 批量读取结果：找到的对象以及不存在的 Key。
pub struct BatchRead<'a, T> {
    /// 本次找到的对象，保持调用方传入 Key 的顺序。
    pub found: Vec<(Key8, &'a T)>,
    /// 本次没有找到的 Key，顺序同样保持。
    pub missing: Vec<Key8>,
}
