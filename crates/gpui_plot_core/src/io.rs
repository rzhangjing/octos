//! 文本 / CSV 数据交换。

use std::fmt::Write as _;

use crate::{
    PlotError,
    data_table::{ColumnRole, ColumnValues, DataColumn, DataTable},
    matrix::Matrix,
    project::{Project, Workbook, Worksheet},
};

impl DataTable {
    /// 导出为 CSV 文本。
    /// 输入：`self`。
    /// 返回：返回 `String`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn to_csv(&self) -> String {
        let mut output = String::new();
        output.push_str(
            &self
                .columns
                .iter()
                .map(|column| escape_csv(&column.name))
                .collect::<Vec<_>>()
                .join(","),
        );
        output.push('\n');
        for index in 0..self.len() {
            output.push_str(
                &self
                    .columns
                    .iter()
                    .map(|column| escape_csv(&column_value(column, index)))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            output.push('\n');
        }
        output
    }

    /// 将数据表保存为 CSV 文件。
    /// 输入：`self`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前内容写入目标存储。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn save_csv(&self, path: impl AsRef<std::path::Path>) -> Result<(), PlotError> {
        std::fs::write(path, self.to_csv()).map_err(PlotError::from)
    }

    /// 从 CSV 文本创建工作表；第一列为 X，其余为 Y。
    /// 输入：`name`、`text`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从输入来源构造当前类型。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn from_csv(name: impl Into<String>, text: &str) -> Result<Self, PlotError> {
        let text = text.trim_start_matches('\u{feff}');
        let lines = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>();
        if lines.len() < 2 {
            return Err("CSV requires a header and at least one data row".into());
        }
        let headers = split_csv(lines[0]);
        let rows = lines[1..]
            .iter()
            .map(|line| split_csv(line))
            .collect::<Vec<_>>();
        let width = headers
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0));
        let mut table = DataTable::new(name);
        for column_index in 0..width {
            let header = headers
                .get(column_index)
                .cloned()
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("Column{}", column_index + 1));
            let values = rows
                .iter()
                .map(|row| row.get(column_index).cloned().unwrap_or_default())
                .collect::<Vec<_>>();
            let numeric = values
                .iter()
                .all(|value| value.is_empty() || value.parse::<f64>().is_ok());
            let role = if column_index == 0 {
                ColumnRole::X
            } else if numeric {
                ColumnRole::Y
            } else {
                ColumnRole::Label
            };
            if numeric {
                let numbers = values
                    .iter()
                    .map(|value| value.parse::<f64>().unwrap_or(f64::NAN))
                    .collect::<Vec<_>>();
                table = table.add_column(DataColumn {
                    name: header,
                    unit: None,
                    role,
                    values: ColumnValues::F64(numbers.into()),
                });
            } else {
                table = table.add_column(DataColumn {
                    name: header,
                    unit: None,
                    role,
                    values: ColumnValues::Text(values.into()),
                });
            }
        }
        Ok(table)
    }

    /// 从 CSV 文件加载数据表。
    /// 输入：`name`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从外部来源读取数据并完成构造。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn load_csv(
        name: impl Into<String>,
        path: impl AsRef<std::path::Path>,
    ) -> Result<Self, PlotError> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::from_csv(name, &text)
    }
}

impl Matrix {
    /// 导出矩阵为 CSV（包含行索引与列索引）。
    /// 输入：`self`。
    /// 返回：返回 `String`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn to_csv(&self) -> String {
        let mut output = String::new();
        output.push_str(", ");
        output.push_str(
            &self
                .x
                .iter()
                .map(|value| value.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        );
        output.push('\n');
        for (row, values) in self.z.iter().enumerate() {
            output.push_str(&self.y.get(row).copied().unwrap_or(row as f64).to_string());
            for value in values {
                output.push_str(", ");
                output.push_str(&value.to_string());
            }
            output.push('\n');
        }
        output
    }

    /// 将矩阵保存为 CSV 文件。
    /// 输入：`self`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前内容写入目标存储。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn save_csv(&self, path: impl AsRef<std::path::Path>) -> Result<(), PlotError> {
        std::fs::write(path, self.to_csv()).map_err(PlotError::from)
    }

    /// 从 CSV 文本解析矩阵。
    /// 输入：`text`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从输入来源构造当前类型。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn from_csv(text: &str) -> Result<Self, PlotError> {
        let lines = text
            .trim_start_matches('\u{feff}')
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>();
        if lines.len() < 2 {
            return Err("matrix CSV requires a header and a data row".into());
        }
        let header = split_csv(lines[0]);
        let x = header
            .iter()
            .skip(1)
            .map(|value| value.trim().parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        let mut y = Vec::with_capacity(lines.len() - 1);
        let mut z = Vec::with_capacity(lines.len() - 1);
        for line in &lines[1..] {
            let row = split_csv(line);
            if row.is_empty() {
                continue;
            }
            y.push(
                row[0]
                    .trim()
                    .parse::<f64>()
                    .map_err(|error| error.to_string())?,
            );
            let values = row
                .iter()
                .skip(1)
                .map(|value| value.trim().parse::<f64>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            z.push(values);
        }
        if z.is_empty() {
            return Err("matrix CSV has no data rows".into());
        }
        Ok(Self::with_xy(z, x, y))
    }

    /// 从 CSV 文件加载矩阵。
    /// 输入：`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从外部来源读取数据并完成构造。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn load_csv(path: impl AsRef<std::path::Path>) -> Result<Self, PlotError> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::from_csv(&text)
    }
}

impl Project {
    /// 导出项目中的所有工作表为 CSV 文本包。
    /// 输入：`self`。
    /// 返回：返回 `String`。
    /// 行为：将当前值转换为目标形式。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn to_csv(&self) -> String {
        let mut output = String::new();
        for workbook in &self.workbooks {
            for worksheet in &workbook.worksheets {
                let _ = writeln!(output, "# workbook: {}", workbook.name);
                let _ = writeln!(output, "# worksheet: {}", worksheet.name);
                output.push_str(&worksheet.table.to_csv());
            }
        }
        output
    }

    /// 将项目中的数据工作表保存为 CSV 文本包文件。
    /// 输入：`self`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前内容写入目标存储。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn save_csv(&self, path: impl AsRef<std::path::Path>) -> Result<(), PlotError> {
        std::fs::write(path, self.to_csv()).map_err(PlotError::from)
    }

    /// 从 CSV 文本包文件加载项目。
    /// 输入：`name`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从外部来源读取数据并完成构造。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn load_csv(
        name: impl Into<String>,
        path: impl AsRef<std::path::Path>,
    ) -> Result<Self, PlotError> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::from_csv(name, &text)
    }

    /// 从 CSV 文本包创建工作簿 / 工作表。
    /// 输入：`name`、`text`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从输入来源构造当前类型。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn from_csv(name: impl Into<String>, text: &str) -> Result<Self, PlotError> {
        let mut sections: Vec<(String, String, Vec<String>)> = Vec::new();
        let mut workbook = String::new();
        let mut worksheet = String::new();
        let mut rows = Vec::new();
        let flush = |workbook: &str,
                     worksheet: &str,
                     rows: &mut Vec<String>,
                     sections: &mut Vec<(String, String, Vec<String>)>| {
            if !workbook.is_empty() && !worksheet.is_empty() && !rows.is_empty() {
                sections.push((
                    workbook.to_string(),
                    worksheet.to_string(),
                    std::mem::take(rows),
                ));
            }
        };
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("# workbook: ") {
                flush(&workbook, &worksheet, &mut rows, &mut sections);
                workbook = value.to_string();
            } else if let Some(value) = line.strip_prefix("# worksheet: ") {
                flush(&workbook, &worksheet, &mut rows, &mut sections);
                worksheet = value.to_string();
            } else if !workbook.is_empty() && !worksheet.is_empty() {
                rows.push(line.to_string());
            }
        }
        flush(&workbook, &worksheet, &mut rows, &mut sections);
        let mut project = Project::new(name);
        for (book_name, sheet_name, lines) in sections {
            let table = DataTable::from_csv(&sheet_name, &lines.join("\n"))?;
            let worksheet = Worksheet::with_table(sheet_name, table);
            project = if let Some(last) = project.workbooks.last_mut() {
                if last.name == book_name {
                    last.worksheets.push(worksheet);
                    project
                } else {
                    project.add_workbook(Workbook::new(book_name).add_worksheet(worksheet))
                }
            } else {
                project.add_workbook(Workbook::new(book_name).add_worksheet(worksheet))
            };
        }
        Ok(project)
    }
}

/// 功能：列值（`column_value`）。
/// 输入：`column`、`index`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn column_value(column: &DataColumn, index: usize) -> String {
    match &column.values {
        ColumnValues::F64(values) => values
            .get(index)
            .map(ToString::to_string)
            .unwrap_or_default(),
        ColumnValues::DateTime(values) => values
            .get(index)
            .map(ToString::to_string)
            .unwrap_or_default(),
        ColumnValues::Text(values) | ColumnValues::Category(values) => {
            values.get(index).cloned().unwrap_or_default()
        }
    }
}

/// 功能：拆分CSV（`split_csv`）。
/// 输入：`line`。
/// 返回：返回 `Vec<String>`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn split_csv(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for character in line.chars() {
        match character {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(character),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

/// 功能：处理 escape_csv 相关逻辑（`escape_csv`）。
/// 输入：`value`。
/// 返回：返回 `String`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 功能：验证 `table_csv_roundtrip` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn table_csv_roundtrip() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0, 2.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 4.0, 6.0], ColumnRole::Y)
            .add_text(
                "Label",
                vec!["a".into(), "b".into(), "c".into()],
                ColumnRole::Label,
            );
        let csv = table.to_csv();
        let parsed = DataTable::from_csv("Data", &csv).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed.f64("X"), Some(&[0.0, 1.0, 2.0][..]));
        assert_eq!(parsed.f64("Y"), Some(&[2.0, 4.0, 6.0][..]));
        assert_eq!(
            parsed.column_by_role(ColumnRole::Label).unwrap().name,
            "Label"
        );
    }

    /// 功能：验证 `matrix_csv_has_indices` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn matrix_csv_has_indices() {
        let matrix = Matrix::new(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let csv = matrix.to_csv();
        assert!(csv.starts_with(", 0, 1"));
        assert!(csv.contains("0, 1, 2"));
    }

    /// 功能：验证 `matrix_csv_file_roundtrip` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn matrix_csv_file_roundtrip() {
        let matrix = Matrix::with_xy(
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
            vec![10.0, 20.0],
            vec![30.0, 40.0],
        );
        let path =
            std::env::temp_dir().join(format!("gpui_plot_matrix_{}.csv", std::process::id()));
        matrix.save_csv(&path).unwrap();
        let loaded = Matrix::load_csv(&path).unwrap();
        assert_eq!(loaded.x, vec![10.0, 20.0]);
        assert_eq!(loaded.y, vec![30.0, 40.0]);
        assert_eq!(loaded.z, vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let _ = std::fs::remove_file(&path);
    }

    /// 功能：验证 `table_save_and_load_csv_file` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn table_save_and_load_csv_file() {
        let table = DataTable::new("Data")
            .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
            .add_f64("Y", vec![2.0, 4.0], ColumnRole::Y);
        let path = std::env::temp_dir().join(format!("gpui_plot_table_{}.csv", std::process::id()));
        table.save_csv(&path).unwrap();
        let loaded = DataTable::load_csv("Loaded", &path).unwrap();
        assert_eq!(loaded.f64("X"), Some(&[0.0, 1.0][..]));
        assert_eq!(loaded.f64("Y"), Some(&[2.0, 4.0][..]));
        let _ = std::fs::remove_file(&path);
    }

    /// 功能：验证 `project_csv_roundtrip` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn project_csv_roundtrip() {
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1")
                .add_worksheet(Worksheet::with_table(
                    "Data",
                    DataTable::new("Data")
                        .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                        .add_f64("Y", vec![2.0, 4.0], ColumnRole::Y),
                ))
                .add_worksheet(Worksheet::with_table(
                    "Data2",
                    DataTable::new("Data2")
                        .add_f64("X", vec![3.0, 4.0], ColumnRole::X)
                        .add_f64("Y", vec![6.0, 8.0], ColumnRole::Y),
                )),
        );
        let csv = project.to_csv();
        let parsed = Project::from_csv("Demo", &csv).unwrap();
        assert_eq!(parsed.workbooks.len(), 1);
        assert_eq!(parsed.workbooks[0].worksheets.len(), 2);
        assert_eq!(
            parsed.workbooks[0]
                .worksheet("Data")
                .and_then(|sheet| sheet.table.f64("Y")),
            Some(&[2.0, 4.0][..])
        );
    }

    /// 功能：验证 `project_save_and_load_csv_file` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn project_save_and_load_csv_file() {
        let project = Project::new("FileDemo").add_workbook(
            Workbook::new("Book1").add_worksheet(Worksheet::with_table(
                "Data",
                DataTable::new("Data")
                    .add_f64("X", vec![0.0, 1.0], ColumnRole::X)
                    .add_f64("Y", vec![2.0, 4.0], ColumnRole::Y),
            )),
        );
        let path =
            std::env::temp_dir().join(format!("gpui_plot_project_{}.csv", std::process::id()));
        project.save_csv(&path).unwrap();
        let loaded = Project::load_csv("FileDemo", &path).unwrap();
        assert_eq!(loaded.workbooks.len(), 1);
        assert_eq!(
            loaded.workbooks[0]
                .worksheet("Data")
                .and_then(|sheet| sheet.table.f64("Y")),
            Some(&[2.0, 4.0][..])
        );
        let _ = std::fs::remove_file(&path);
    }
}
