//! Origin 风格的工作表数据模型。

use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// 列在 Origin 中的角色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColumnRole {
    /// X 数据。
    X,
    /// Y 数据。
    #[default]
    Y,
    /// Z 数据。
    Z,
    /// X 误差。
    ErrorX,
    /// Y 误差。
    ErrorY,
    /// 标签。
    Label,
    /// 分组。
    Group,
    /// 不参与绘图。
    Ignore,
}

/// 列值。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ColumnValues {
    /// 浮点列。
    F64(Arc<[f64]>),
    /// 日期时间列，保存为毫秒时间戳。
    DateTime(Arc<[i64]>),
    /// 文本列。
    Text(Arc<[String]>),
    /// 分类列。
    Category(Arc<[String]>),
}

impl ColumnValues {
    /// 列长度。
    pub fn len(&self) -> usize {
        match self {
            Self::F64(values) => values.len(),
            Self::DateTime(values) => values.len(),
            Self::Text(values) => values.len(),
            Self::Category(values) => values.len(),
        }
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 转为浮点数组。
    pub fn as_f64(&self) -> Option<&[f64]> {
        match self {
            Self::F64(values) => Some(values),
            _ => None,
        }
    }

    /// 转为文本数组。
    pub fn as_strings(&self) -> Option<&[String]> {
        match self {
            Self::Text(values) | Self::Category(values) => Some(values),
            _ => None,
        }
    }
}

/// 数据表中的一列。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DataColumn {
    /// 列名。
    pub name: String,
    /// 单位。
    pub unit: Option<String>,
    /// 列角色。
    pub role: ColumnRole,
    /// 列值。
    pub values: ColumnValues,
}

impl DataColumn {
    /// 创建浮点列。
    pub fn f64(name: impl Into<String>, values: impl Into<Arc<[f64]>>, role: ColumnRole) -> Self {
        Self {
            name: name.into(),
            unit: None,
            role,
            values: ColumnValues::F64(values.into()),
        }
    }

    /// 创建文本列。
    pub fn text(
        name: impl Into<String>,
        values: impl Into<Arc<[String]>>,
        role: ColumnRole,
    ) -> Self {
        Self {
            name: name.into(),
            unit: None,
            role,
            values: ColumnValues::Text(values.into()),
        }
    }

    /// 创建分类列。
    pub fn category(
        name: impl Into<String>,
        values: impl Into<Arc<[String]>>,
        role: ColumnRole,
    ) -> Self {
        Self {
            name: name.into(),
            unit: None,
            role,
            values: ColumnValues::Category(values.into()),
        }
    }

    /// 设置单位。
    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }
}

/// Origin 风格的工作表。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DataTable {
    /// 工作表名称。
    pub name: String,
    /// 列集合。
    pub columns: Vec<DataColumn>,
    /// 行掩码；true 为可见，false 为屏蔽。
    pub mask: Option<Arc<[bool]>>,
}

impl DataTable {
    /// 创建空工作表。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            columns: Vec::new(),
            mask: None,
        }
    }

    /// 添加列。
    pub fn add_column(mut self, column: DataColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// 添加浮点列。
    pub fn add_f64(
        self,
        name: impl Into<String>,
        values: impl Into<Arc<[f64]>>,
        role: ColumnRole,
    ) -> Self {
        self.add_column(DataColumn::f64(name, values, role))
    }

    /// 添加文本列。
    pub fn add_text(
        self,
        name: impl Into<String>,
        values: impl Into<Arc<[String]>>,
        role: ColumnRole,
    ) -> Self {
        self.add_column(DataColumn::text(name, values, role))
    }

    /// 按名称查找列。
    pub fn column(&self, name: &str) -> Option<&DataColumn> {
        self.columns.iter().find(|column| column.name == name)
    }

    /// 按名称取得浮点列。
    pub fn f64(&self, name: &str) -> Option<&[f64]> {
        self.column(name)?.values.as_f64()
    }

    /// 最大列长度。
    pub fn len(&self) -> usize {
        self.columns
            .iter()
            .map(|column| column.values.len())
            .max()
            .unwrap_or(0)
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 按角色查找第一列。
    pub fn column_by_role(&self, role: ColumnRole) -> Option<&DataColumn> {
        self.columns.iter().find(|column| column.role == role)
    }

    /// 设置行掩码。
    pub fn mask(mut self, mask: impl Into<Arc<[bool]>>) -> Self {
        self.mask = Some(mask.into());
        self
    }

    /// 清除行掩码。
    pub fn clear_mask(mut self) -> Self {
        self.mask = None;
        self
    }

    /// 行是否被屏蔽。
    pub fn is_masked(&self, index: usize) -> bool {
        self.mask
            .as_ref()
            .and_then(|mask| mask.get(index))
            .copied()
            .is_some_and(|visible| !visible)
    }

    /// 可见行索引。
    pub fn visible_indices(&self) -> Vec<usize> {
        match &self.mask {
            Some(mask) => (0..self.len())
                .filter(|index| mask.get(*index).copied().unwrap_or(false))
                .collect(),
            None => (0..self.len()).collect(),
        }
    }

    /// 返回应用掩码后的新表。
    pub fn filtered_by_mask(&self) -> Self {
        let Some(mask) = &self.mask else {
            return self.clone();
        };
        let columns = self
            .columns
            .iter()
            .map(|column| DataColumn {
                name: column.name.clone(),
                unit: column.unit.clone(),
                role: column.role,
                values: filter_values(&column.values, mask),
            })
            .collect();
        Self {
            name: self.name.clone(),
            columns,
            mask: None,
        }
    }
}

fn filter_values(values: &ColumnValues, mask: &[bool]) -> ColumnValues {
    let keep = |index: usize| mask.get(index).copied().unwrap_or(false);
    match values {
        ColumnValues::F64(values) => ColumnValues::F64(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| keep(*index))
                .map(|(_, value)| *value)
                .collect::<Vec<_>>()
                .into(),
        ),
        ColumnValues::DateTime(values) => ColumnValues::DateTime(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| keep(*index))
                .map(|(_, value)| *value)
                .collect::<Vec<_>>()
                .into(),
        ),
        ColumnValues::Text(values) => ColumnValues::Text(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| keep(*index))
                .map(|(_, value)| value.clone())
                .collect::<Vec<_>>()
                .into(),
        ),
        ColumnValues::Category(values) => ColumnValues::Category(
            values
                .iter()
                .enumerate()
                .filter(|(index, _)| keep(*index))
                .map(|(_, value)| value.clone())
                .collect::<Vec<_>>()
                .into(),
        ),
    }
}

/// 数据列引用。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ColumnRef(pub String);

impl ColumnRef {
    /// 创建列引用。
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}

/// 数据图字段映射。
#[derive(Clone, Debug, Default)]
pub struct Mapping {
    /// X 列。
    pub x: Option<ColumnRef>,
    /// Y 列。
    pub y: Option<ColumnRef>,
    /// Z 列。
    pub z: Option<ColumnRef>,
    /// X 误差列。
    pub error_x: Option<ColumnRef>,
    /// Y 误差列。
    pub error_y: Option<ColumnRef>,
    /// 标签列。
    pub label: Option<ColumnRef>,
    /// 分组列。
    pub group: Option<ColumnRef>,
    /// 颜色映射列。
    pub color: Option<ColumnRef>,
    /// 尺寸映射列。
    pub size: Option<ColumnRef>,
}

impl Mapping {
    /// 创建空映射。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置 X。
    pub fn x(mut self, name: impl Into<String>) -> Self {
        self.x = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y。
    pub fn y(mut self, name: impl Into<String>) -> Self {
        self.y = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Z。
    pub fn z(mut self, name: impl Into<String>) -> Self {
        self.z = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y 误差。
    pub fn error_y(mut self, name: impl Into<String>) -> Self {
        self.error_y = Some(ColumnRef::new(name));
        self
    }

    /// 设置 X 误差。
    pub fn error_x(mut self, name: impl Into<String>) -> Self {
        self.error_x = Some(ColumnRef::new(name));
        self
    }

    /// 设置标签。
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.label = Some(ColumnRef::new(name));
        self
    }

    /// 设置分组。
    pub fn group(mut self, name: impl Into<String>) -> Self {
        self.group = Some(ColumnRef::new(name));
        self
    }

    /// 设置颜色映射。
    pub fn color(mut self, name: impl Into<String>) -> Self {
        self.color = Some(ColumnRef::new(name));
        self
    }

    /// 设置尺寸映射。
    pub fn size(mut self, name: impl Into<String>) -> Self {
        self.size = Some(ColumnRef::new(name));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_columns_and_roles() {
        let table = DataTable::new("Book1")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![3.0, 4.0, 5.0], ColumnRole::Y)
            .add_f64("SE", vec![0.1, 0.2, 0.3], ColumnRole::ErrorY)
            .add_text(
                "Label",
                vec!["a".into(), "b".into(), "c".into()],
                ColumnRole::Label,
            );
        assert_eq!(table.len(), 3);
        assert_eq!(table.f64("Y"), Some(&[3.0, 4.0, 5.0][..]));
        assert_eq!(table.column_by_role(ColumnRole::ErrorY).unwrap().name, "SE");
        assert_eq!(table.column("Label").unwrap().values.len(), 3);
    }

    #[test]
    fn mapping_builds() {
        let mapping = Mapping::new().x("X").y("Y").error_y("SE").group("Group");
        assert_eq!(mapping.x.unwrap().0, "X");
        assert_eq!(mapping.error_y.unwrap().0, "SE");
    }

    #[test]
    fn mask_filters_all_columns() {
        let table = DataTable::new("Book1")
            .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![10.0, 20.0, 30.0, 40.0], ColumnRole::Y)
            .mask([true, false, true, false]);
        let filtered = table.filtered_by_mask();
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered.f64("X"), Some(&[0.0, 2.0][..]));
        assert_eq!(filtered.f64("Y"), Some(&[10.0, 30.0][..]));
        assert_eq!(table.visible_indices(), vec![0, 2]);
        assert!(table.is_masked(1));
        assert!(!table.is_masked(0));
    }
}
