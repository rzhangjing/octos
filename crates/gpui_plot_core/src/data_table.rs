//! Origin 风格的工作表数据模型。

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::PlotError;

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
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn len(&self) -> usize {
        match self {
            Self::F64(values) => values.len(),
            Self::DateTime(values) => values.len(),
            Self::Text(values) => values.len(),
            Self::Category(values) => values.len(),
        }
    }

    /// 功能：处理 reordered 相关逻辑（`reordered`）。
    /// 输入：`self`、`order`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn reordered(&self, order: &[usize]) -> Self {
        match self {
            Self::F64(values) => Self::F64(
                order
                    .iter()
                    .map(|index| values[*index])
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Self::DateTime(values) => Self::DateTime(
                order
                    .iter()
                    .map(|index| values[*index])
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Self::Text(values) => Self::Text(
                order
                    .iter()
                    .map(|index| values[*index].clone())
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Self::Category(values) => Self::Category(
                order
                    .iter()
                    .map(|index| values[*index].clone())
                    .collect::<Vec<_>>()
                    .into(),
            ),
        }
    }

    /// 功能：拼接（`concat`）。
    /// 输入：`self`、`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为内部实现使用。
    fn concat(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::F64(left), Self::F64(right)) => {
                let mut values = Vec::with_capacity(left.len() + right.len());
                values.extend_from_slice(left);
                values.extend_from_slice(right);
                Some(Self::F64(values.into()))
            }
            (Self::DateTime(left), Self::DateTime(right)) => {
                let mut values = Vec::with_capacity(left.len() + right.len());
                values.extend_from_slice(left);
                values.extend_from_slice(right);
                Some(Self::DateTime(values.into()))
            }
            (Self::Text(left), Self::Text(right)) => {
                let mut values = Vec::with_capacity(left.len() + right.len());
                values.extend(left.iter().cloned());
                values.extend(right.iter().cloned());
                Some(Self::Text(values.into()))
            }
            (Self::Category(left), Self::Category(right)) => {
                let mut values = Vec::with_capacity(left.len() + right.len());
                values.extend(left.iter().cloned());
                values.extend(right.iter().cloned());
                Some(Self::Category(values.into()))
            }
            _ => None,
        }
    }

    /// 是否为空。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 转为浮点数组。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn as_f64(&self) -> Option<&[f64]> {
        match self {
            Self::F64(values) => Some(values),
            _ => None,
        }
    }

    /// 转为文本数组。
    /// 输入：`self`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`name`、`values`、`role`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn f64(name: impl Into<String>, values: impl Into<Arc<[f64]>>, role: ColumnRole) -> Self {
        Self {
            name: name.into(),
            unit: None,
            role,
            values: ColumnValues::F64(values.into()),
        }
    }

    /// 创建文本列。
    /// 输入：`name`、`values`、`role`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`name`、`values`、`role`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`self`、`unit`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            columns: Vec::new(),
            mask: None,
        }
    }

    /// 添加列。
    /// 输入：`self`、`column`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_column(mut self, column: DataColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// 重命名列。
    /// 输入：`self`、`old`、`new`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rename_column(mut self, old: &str, new: impl Into<String>) -> Self {
        if let Some(column) = self.columns.iter_mut().find(|column| column.name == old) {
            column.name = new.into();
        }
        self
    }

    /// 删除指定名称的列。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_column(mut self, name: &str) -> Self {
        self.columns.retain(|column| column.name != name);
        self
    }

    /// 按索引移动列顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_column(&mut self, from: usize, to: usize) -> bool {
        if from >= self.columns.len() || to >= self.columns.len() {
            return false;
        }
        let column = self.columns.remove(from);
        self.columns.insert(to, column);
        true
    }

    /// 按名称移动列顺序。
    /// 输入：`self`、`name`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_column_by_name(&mut self, name: &str, to: usize) -> bool {
        let Some(from) = self.columns.iter().position(|column| column.name == name) else {
            return false;
        };
        self.move_column(from, to)
    }

    /// 按索引移动行顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        let len = self.len();
        if from >= len || to >= len {
            return false;
        }
        for column in &mut self.columns {
            let column_len = column.values.len();
            if from < column_len && to < column_len {
                let mut order = (0..column_len).collect::<Vec<_>>();
                let item = order.remove(from);
                order.insert(to, item);
                column.values = column.values.reordered(&order);
            }
        }
        if let Some(mask) = &mut self.mask {
            let mut values = mask.to_vec();
            if from < values.len() && to < values.len() {
                let item = values.remove(from);
                values.insert(to, item);
                *mask = values.into();
            }
        }
        true
    }

    /// 按索引删除行。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_row(&mut self, index: usize) -> bool {
        let len = self.len();
        if index >= len {
            return false;
        }
        for column in &mut self.columns {
            let column_len = column.values.len();
            if index < column_len {
                let order = (0..column_len)
                    .filter(|candidate| *candidate != index)
                    .collect::<Vec<_>>();
                column.values = column.values.reordered(&order);
            }
        }
        if let Some(mask) = &mut self.mask {
            let mut values = mask.to_vec();
            if index < values.len() {
                values.remove(index);
                *mask = values.into();
            }
        }
        true
    }

    /// 反转行顺序。
    /// 输入：`self`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn reverse_rows(&mut self) {
        for column in &mut self.columns {
            let order = (0..column.values.len()).rev().collect::<Vec<_>>();
            column.values = column.values.reordered(&order);
        }
        if let Some(mask) = &mut self.mask {
            let mut values = mask.to_vec();
            values.reverse();
            *mask = values.into();
        }
    }

    /// 反转列顺序。
    /// 输入：`self`。
    /// 返回：无返回值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn reverse_columns(&mut self) {
        self.columns.reverse();
    }

    /// 按列名顺序创建只包含指定列的新表。
    /// 输入：`self`、`names`。
    /// 返回：返回当前类型实例。
    /// 行为：选择匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn select_columns(&self, names: &[&str]) -> Self {
        let columns = names
            .iter()
            .filter_map(|name| self.column(name).cloned())
            .collect();
        Self {
            name: self.name.clone(),
            columns,
            mask: self.mask.clone(),
        }
    }

    /// 按指定列排序全部列。
    /// 输入：`self`、`name`、`ascending`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn sort_by(mut self, name: &str, ascending: bool) -> Self {
        let Some(column) = self.column(name) else {
            return self;
        };
        let mut order = (0..column.values.len()).collect::<Vec<_>>();
        match &column.values {
            ColumnValues::F64(values) => order.sort_by(|left, right| {
                values[*left]
                    .partial_cmp(&values[*right])
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            ColumnValues::DateTime(values) => {
                order.sort_by_key(|index| values[*index]);
            }
            ColumnValues::Text(values) | ColumnValues::Category(values) => {
                order.sort_by(|left, right| values[*left].cmp(&values[*right]));
            }
        }
        if !ascending {
            order.reverse();
        }
        for column in &mut self.columns {
            column.values = column.values.reordered(&order);
        }
        self
    }

    /// 按行索引创建新的数据表。
    /// 输入：`self`、`indices`。
    /// 返回：返回当前类型实例。
    /// 行为：选择匹配项。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn select_rows(&self, indices: &[usize]) -> Self {
        let rows = self.len();
        let indices = indices
            .iter()
            .copied()
            .filter(|index| *index < rows)
            .collect::<Vec<_>>();
        let mut table = self.clone();
        for column in &mut table.columns {
            column.values = column.values.reordered(&indices);
        }
        table
    }

    /// 取前 n 行。
    /// 输入：`self`、`n`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn head(&self, n: usize) -> Self {
        self.select_rows(&(0..n.min(self.len())).collect::<Vec<_>>())
    }

    /// 取后 n 行。
    /// 输入：`self`、`n`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn tail(&self, n: usize) -> Self {
        let len = self.len();
        let start = len.saturating_sub(n);
        self.select_rows(&(start..len).collect::<Vec<_>>())
    }

    /// 追加另一个表的行；要求列名、顺序与列类型一致。
    /// 输入：`self`、`self`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn concat_rows(&self, other: &Self) -> Result<Self, PlotError> {
        if self.columns.len() != other.columns.len() {
            return Err("column count mismatch".into());
        }
        let mut columns = Vec::with_capacity(self.columns.len());
        for (left, right) in self.columns.iter().zip(&other.columns) {
            if left.name != right.name {
                return Err(PlotError::invalid_data(format!(
                    "column name mismatch: {} vs {}",
                    left.name, right.name
                )));
            }
            let values = left
                .values
                .concat(&right.values)
                .ok_or_else(|| format!("column type mismatch: {}", left.name))?;
            columns.push(DataColumn {
                name: left.name.clone(),
                unit: left.unit.clone(),
                role: left.role,
                values,
            });
        }
        Ok(DataTable {
            name: self.name.clone(),
            columns,
            mask: None,
        })
    }

    /// 将另一个表的列追加到当前表；要求行数一致。
    /// 输入：`self`、`self`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn concat_columns(&self, other: &Self) -> Result<Self, PlotError> {
        if self.len() != other.len() {
            return Err("row count mismatch".into());
        }
        let mut table = self.clone();
        table.columns.extend(other.columns.iter().cloned());
        Ok(table)
    }

    /// 将所有浮点列中的缺失值替换为指定值。
    /// 输入：`self`、`value`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn fill_missing_f64(mut self, value: f64) -> Self {
        for column in &mut self.columns {
            if let ColumnValues::F64(values) = &mut column.values {
                *values = values
                    .iter()
                    .map(|current| if current.is_nan() { value } else { *current })
                    .collect::<Vec<_>>()
                    .into();
            }
        }
        self
    }

    /// 将所有文本/分类列中的空字符串替换为指定值。
    /// 输入：`self`、`value`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn fill_missing_text(mut self, value: impl Into<String>) -> Self {
        let value = value.into();
        for column in &mut self.columns {
            if let ColumnValues::Text(values) | ColumnValues::Category(values) = &mut column.values
            {
                *values = values
                    .iter()
                    .map(|current| {
                        if current.is_empty() {
                            value.clone()
                        } else {
                            current.clone()
                        }
                    })
                    .collect::<Vec<_>>()
                    .into();
            }
        }
        self
    }

    /// 删除存在缺失值的行。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn drop_missing(&self) -> Self {
        let indices = (0..self.len())
            .filter(|index| {
                self.columns.iter().all(|column| match &column.values {
                    ColumnValues::F64(values) => {
                        values.get(*index).is_some_and(|value| value.is_finite())
                    }
                    ColumnValues::DateTime(values) => values.get(*index).is_some(),
                    ColumnValues::Text(values) | ColumnValues::Category(values) => {
                        values.get(*index).is_some_and(|value| !value.is_empty())
                    }
                })
            })
            .collect::<Vec<_>>();
        self.select_rows(&indices)
    }

    /// 添加浮点列。
    /// 输入：`self`、`name`、`values`、`role`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_f64(
        self,
        name: impl Into<String>,
        values: impl Into<Arc<[f64]>>,
        role: ColumnRole,
    ) -> Self {
        self.add_column(DataColumn::f64(name, values, role))
    }

    /// 添加文本列。
    /// 输入：`self`、`name`、`values`、`role`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_text(
        self,
        name: impl Into<String>,
        values: impl Into<Arc<[String]>>,
        role: ColumnRole,
    ) -> Self {
        self.add_column(DataColumn::text(name, values, role))
    }

    /// 按名称查找列。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column(&self, name: &str) -> Option<&DataColumn> {
        self.columns.iter().find(|column| column.name == name)
    }

    /// 按名称可变访问列。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_mut(&mut self, name: &str) -> Option<&mut DataColumn> {
        self.columns.iter_mut().find(|column| column.name == name)
    }

    /// 按索引访问列。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_at(&self, index: usize) -> Option<&DataColumn> {
        self.columns.get(index)
    }

    /// 按索引可变访问列。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_at_mut(&mut self, index: usize) -> Option<&mut DataColumn> {
        self.columns.get_mut(index)
    }

    /// 按名称取得浮点列。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn f64(&self, name: &str) -> Option<&[f64]> {
        self.column(name)?.values.as_f64()
    }

    /// 最大列长度。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn len(&self) -> usize {
        self.columns
            .iter()
            .map(|column| column.values.len())
            .max()
            .unwrap_or(0)
    }

    /// 行数。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn row_count(&self) -> usize {
        self.len()
    }

    /// 列数。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    /// 列名列表。
    /// 输入：`self`。
    /// 返回：返回 `Vec<&str>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_names(&self) -> Vec<&str> {
        self.columns
            .iter()
            .map(|column| column.name.as_str())
            .collect()
    }

    /// 按名称查找列索引。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|column| column.name == name)
    }

    /// 是否为空。
    /// 输入：`self`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 按角色查找第一列。
    /// 输入：`self`、`role`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn column_by_role(&self, role: ColumnRole) -> Option<&DataColumn> {
        self.columns.iter().find(|column| column.role == role)
    }

    /// 设置行掩码。
    /// 输入：`self`、`mask`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn mask(mut self, mask: impl Into<Arc<[bool]>>) -> Self {
        self.mask = Some(mask.into());
        self
    }

    /// 清除行掩码。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：清空对应状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn clear_mask(mut self) -> Self {
        self.mask = None;
        self
    }

    /// 行是否被屏蔽。
    /// 输入：`self`、`index`。
    /// 返回：返回 `bool`。
    /// 行为：判断条件是否成立。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn is_masked(&self, index: usize) -> bool {
        self.mask
            .as_ref()
            .and_then(|mask| mask.get(index))
            .copied()
            .is_some_and(|visible| !visible)
    }

    /// 可见行索引。
    /// 输入：`self`。
    /// 返回：返回 `Vec<usize>`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn visible_indices(&self) -> Vec<usize> {
        match &self.mask {
            Some(mask) => (0..self.len())
                .filter(|index| mask.get(*index).copied().unwrap_or(false))
                .collect(),
            None => (0..self.len()).collect(),
        }
    }

    /// 返回应用掩码后的新表。
    /// 输入：`self`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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

/// 功能：过滤值集合（`filter_values`）。
/// 输入：`values`、`mask`。
/// 返回：返回 `ColumnValues`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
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
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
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
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置 X。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn x(mut self, name: impl Into<String>) -> Self {
        self.x = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn y(mut self, name: impl Into<String>) -> Self {
        self.y = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Z。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn z(mut self, name: impl Into<String>) -> Self {
        self.z = Some(ColumnRef::new(name));
        self
    }

    /// 设置 Y 误差。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_y(mut self, name: impl Into<String>) -> Self {
        self.error_y = Some(ColumnRef::new(name));
        self
    }

    /// 设置 X 误差。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn error_x(mut self, name: impl Into<String>) -> Self {
        self.error_x = Some(ColumnRef::new(name));
        self
    }

    /// 设置标签。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn label(mut self, name: impl Into<String>) -> Self {
        self.label = Some(ColumnRef::new(name));
        self
    }

    /// 设置分组。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn group(mut self, name: impl Into<String>) -> Self {
        self.group = Some(ColumnRef::new(name));
        self
    }

    /// 设置颜色映射。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn color(mut self, name: impl Into<String>) -> Self {
        self.color = Some(ColumnRef::new(name));
        self
    }

    /// 设置尺寸映射。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn size(mut self, name: impl Into<String>) -> Self {
        self.size = Some(ColumnRef::new(name));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `table_columns_and_roles` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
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

    /// 功能：验证 `rename_and_remove_column` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn rename_and_remove_column() {
        let table = DataTable::new("Book1")
            .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 3.0], ColumnRole::Y)
            .rename_column("Y", "Signal")
            .remove_column("X");
        assert!(table.column("X").is_none());
        assert!(table.column("Y").is_none());
        assert!(table.column("Signal").is_some());
    }

    /// 功能：验证 `sort_by_reorders_all_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn sort_by_reorders_all_columns() {
        let table = DataTable::new("Book1")
            .add_f64("X", vec![3.0, 1.0, 2.0], ColumnRole::X)
            .add_text(
                "Label",
                vec!["c".into(), "a".into(), "b".into()],
                ColumnRole::Label,
            );
        let sorted = table.sort_by("X", true);
        assert_eq!(sorted.f64("X"), Some(&[1.0, 2.0, 3.0][..]));
        assert_eq!(
            sorted.column("Label").unwrap().values.as_strings(),
            Some(&["a".to_string(), "b".to_string(), "c".to_string()][..])
        );
    }

    /// 功能：验证 `select_rows_head_and_tail` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn select_rows_head_and_tail() {
        let table = DataTable::new("Book1")
            .add_f64("X", vec![0.0, 1.0, 2.0, 3.0], ColumnRole::X)
            .add_text(
                "Label",
                vec!["a".into(), "b".into(), "c".into(), "d".into()],
                ColumnRole::Label,
            );
        let selected = table.select_rows(&[3, 1]);
        assert_eq!(selected.f64("X"), Some(&[3.0, 1.0][..]));
        assert_eq!(
            selected.column("Label").unwrap().values.as_strings(),
            Some(&["d".to_string(), "b".to_string()][..])
        );
        assert_eq!(table.head(2).f64("X"), Some(&[0.0, 1.0][..]));
        assert_eq!(table.tail(2).f64("X"), Some(&[2.0, 3.0][..]));
    }

    /// 功能：验证 `concat_rows_appends_same_schema` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn concat_rows_appends_same_schema() {
        let left = DataTable::new("Left")
            .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
            .add_text("Label", vec!["a".into(), "b".into()], ColumnRole::Label);
        let right = DataTable::new("Right")
            .add_f64("X", vec![2.0, 3.0], ColumnRole::X)
            .add_text("Label", vec!["c".into(), "d".into()], ColumnRole::Label);
        let combined = left.concat_rows(&right).unwrap();
        assert_eq!(combined.f64("X"), Some(&[0.0, 1.0, 2.0, 3.0][..]));
        assert_eq!(
            combined.column("Label").unwrap().values.as_strings(),
            Some(
                &[
                    "a".to_string(),
                    "b".to_string(),
                    "c".to_string(),
                    "d".to_string()
                ][..]
            )
        );
        let wrong = DataTable::new("Wrong").add_text("X", vec!["a".into()], ColumnRole::X);
        assert!(left.concat_rows(&wrong).is_err());
    }

    /// 功能：验证 `concat_columns_appends_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn concat_columns_appends_columns() {
        let left = DataTable::new("Left").add_f64("X", vec![0.0, 1.0], ColumnRole::X);
        let right = DataTable::new("Right").add_f64("Y", vec![2.0, 3.0], ColumnRole::Y);
        let combined = left.concat_columns(&right).unwrap();
        assert_eq!(combined.columns.len(), 2);
        assert_eq!(combined.f64("X"), Some(&[0.0, 1.0][..]));
        assert_eq!(combined.f64("Y"), Some(&[2.0, 3.0][..]));
        let wrong = DataTable::new("Wrong").add_f64("Z", vec![1.0], ColumnRole::Y);
        assert!(left.concat_columns(&wrong).is_err());
    }

    /// 功能：验证 `fill_missing_replaces_nan_in_float_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn fill_missing_replaces_nan_in_float_columns() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, f64::NAN, 2.0], ColumnRole::X)
            .add_text(
                "Label",
                vec!["a".into(), "b".into(), "c".into()],
                ColumnRole::Label,
            )
            .fill_missing_f64(-1.0);
        assert_eq!(table.f64("X"), Some(&[0.0, -1.0, 2.0][..]));
        assert_eq!(
            table.column("Label").unwrap().values.as_strings(),
            Some(&["a".to_string(), "b".to_string(), "c".to_string()][..])
        );
    }

    /// 功能：验证 `fill_missing_text_replaces_empty_strings` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn fill_missing_text_replaces_empty_strings() {
        let table = DataTable::new("Data")
            .add_text(
                "Label",
                vec!["a".into(), String::new(), "c".into()],
                ColumnRole::Label,
            )
            .fill_missing_text("missing");
        assert_eq!(
            table.column("Label").unwrap().values.as_strings(),
            Some(&["a".to_string(), "missing".to_string(), "c".to_string()][..])
        );
    }

    /// 功能：验证 `drop_missing_removes_incomplete_rows` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn drop_missing_removes_incomplete_rows() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, f64::NAN, 2.0], ColumnRole::X)
            .add_text(
                "Label",
                vec!["a".into(), "b".into(), String::new()],
                ColumnRole::Label,
            )
            .drop_missing();
        assert_eq!(table.len(), 1);
        assert_eq!(table.f64("X"), Some(&[0.0][..]));
        assert_eq!(
            table.column("Label").unwrap().values.as_strings(),
            Some(&["a".to_string()][..])
        );
    }

    /// 功能：验证 `select_columns_keeps_requested_order` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn select_columns_keeps_requested_order() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 3.0], ColumnRole::Y)
            .add_f64("Z", vec![4.0, 5.0], ColumnRole::Y);
        let selected = table.select_columns(&["Z", "X"]);
        assert_eq!(selected.columns.len(), 2);
        assert_eq!(selected.columns[0].name, "Z");
        assert_eq!(selected.columns[1].name, "X");
        assert!(selected.column("Y").is_none());
    }

    /// 功能：验证 `move_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn move_columns() {
        let mut table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 3.0], ColumnRole::Y)
            .add_f64("Z", vec![4.0, 5.0], ColumnRole::Y);
        assert!(table.move_column(2, 0));
        assert_eq!(table.columns[0].name, "Z");
        assert!(table.move_column_by_name("X", 2));
        assert_eq!(table.columns[2].name, "X");
        assert!(!table.move_column(3, 0));
        assert!(!table.move_column_by_name("missing", 0));
    }

    /// 功能：验证 `move_rows` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn move_rows() {
        let mut table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![10.0, 20.0, 30.0], ColumnRole::Y)
            .mask([true, false, true]);
        assert!(table.move_row(2, 0));
        assert_eq!(table.f64("X"), Some(&[2.0, 0.0, 1.0][..]));
        assert_eq!(table.f64("Y"), Some(&[30.0, 10.0, 20.0][..]));
        assert_eq!(table.mask.as_deref(), Some(&[true, true, false][..]));
        assert!(!table.move_row(3, 0));
    }

    /// 功能：验证 `remove_rows` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn remove_rows() {
        let mut table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![10.0, 20.0, 30.0], ColumnRole::Y)
            .mask([true, true, false]);
        assert!(table.remove_row(1));
        assert_eq!(table.f64("X"), Some(&[0.0, 2.0][..]));
        assert_eq!(table.f64("Y"), Some(&[10.0, 30.0][..]));
        assert_eq!(table.mask.as_deref(), Some(&[true, false][..]));
        assert!(!table.remove_row(9));
    }

    /// 功能：验证 `reverse_rows_and_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn reverse_rows_and_columns() {
        let mut table = DataTable::new("Data")
            .add_f64("X", vec![1.0, 2.0, 3.0], ColumnRole::X)
            .add_f64("Y", vec![4.0, 5.0, 6.0], ColumnRole::Y)
            .mask([true, false, false]);
        table.reverse_rows();
        assert_eq!(table.f64("X"), Some(&[3.0, 2.0, 1.0][..]));
        assert_eq!(table.f64("Y"), Some(&[6.0, 5.0, 4.0][..]));
        assert_eq!(table.mask.as_deref(), Some(&[false, false, true][..]));
        table.reverse_columns();
        assert_eq!(table.columns[0].name, "Y");
        assert_eq!(table.columns[1].name, "X");
    }

    /// 功能：验证 `table_shape_and_column_lookup` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn table_shape_and_column_lookup() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![3.0, 4.0, 5.0], ColumnRole::Y);
        assert_eq!(table.row_count(), 3);
        assert_eq!(table.column_count(), 2);
        assert_eq!(table.column_names(), vec!["X", "Y"]);
        assert_eq!(table.column_index("Y"), Some(1));
        assert_eq!(table.column_index("missing"), None);
    }

    /// 功能：验证 `table_column_index_accessors` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn table_column_index_accessors() {
        let mut table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![3.0, 4.0, 5.0], ColumnRole::Y);
        assert_eq!(
            table.column_at(0).map(|column| column.name.as_str()),
            Some("X")
        );
        assert_eq!(
            table.column_at(1).map(|column| column.name.as_str()),
            Some("Y")
        );
        assert!(table.column_at(2).is_none());
        assert!(table.column_at_mut(1).is_some());
        table.column_mut("X").unwrap().role = ColumnRole::Y;
        assert_eq!(table.column("X").unwrap().role, ColumnRole::Y);
        assert!(table.column_mut("missing").is_none());
    }

    /// 功能：验证 `mapping_builds` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn mapping_builds() {
        let mapping = Mapping::new().x("X").y("Y").error_y("SE").group("Group");
        assert_eq!(mapping.x.unwrap().0, "X");
        assert_eq!(mapping.error_y.unwrap().0, "SE");
    }

    /// 功能：验证 `mask_filters_all_columns` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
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
