//! 类型级元数据：容器形态与 8 个 Key 字段含义。
//!
//! 一个类型只允许一种容器形态。

/// 由 `data_access::DataManager` 分配的稳定类型标识。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(
    /// 进程内单调分配的类型编号。
    pub u32,
);

/// 一个类型所存储的容器形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerKind {
    /// 单个值。
    Scalar,
    /// 定长或连续数组，主要按下标访问。
    Array,
    /// 有序、可变长、允许重复的列表。
    List,
    /// 唯一元素的无序集合。
    Set,
    /// 按 key 排序的映射。
    Map,
    /// 无序哈希映射。
    HashMap,
}

/// 8 个关键字段之一的命名角色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IndexRole {
    /// 场景或租户分区。
    Scenario,
    /// 领域或数据集分区。
    Domain,
    /// 对象种类。
    ObjectKind,
    /// 所属单位或责任方。
    Owner,
    /// 实体标识。
    Entity,
    /// 时间桶或时间戳。
    Time,
    /// 空间单元或区域编号。
    Space,
    /// 版本或修订号。
    Revision,
    /// 业务自定义角色。
    #[default]
    Custom,
}

/// 类型 Key schema 中的一个字段。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexField {
    /// 字段在业务语义中的可读名称。
    pub name: String,
    /// 字段的通用角色，供 UI 或查询构造器提示使用。
    pub role: IndexRole,
}

impl IndexField {
    pub fn new(name: impl Into<String>, role: IndexRole) -> Self {
        Self {
            name: name.into(),
            role,
        }
    }
}

/// 一个已注册数据类型的 schema。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeSchema {
    /// 类型的业务名称，用于日志、UI 和调试。
    pub name: String,
    /// 该类型存储的容器形态。
    pub kind: ContainerKind,
    /// 按 Key8 顺序排列的 8 个字段定义。
    pub fields: [IndexField; 8],
    /// 为 true 时 `Key8` 在类型内唯一。核心始终强制唯一；该标志是给未来
    /// 可能允许其它寻址方式的调用方保留的元数据。
    pub unique_key: bool,
}

impl TypeSchema {
    pub fn new(name: impl Into<String>, kind: ContainerKind, fields: [IndexField; 8]) -> Self {
        Self {
            name: name.into(),
            kind,
            fields,
            unique_key: true,
        }
    }

    /// 生成字段名为 `field_N`、角色为 `Custom` 的便捷 schema。
    pub fn numbered(name: impl Into<String>, kind: ContainerKind) -> Self {
        let fields = std::array::from_fn(|index| {
            IndexField::new(format!("field_{index}"), IndexRole::Custom)
        });
        Self::new(name, kind, fields)
    }
}
