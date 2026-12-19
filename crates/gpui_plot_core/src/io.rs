//! 文本 / CSV 数据交换。

use std::fmt::Write as _;

use crate::{
    data_table::{ColumnRole, ColumnValues, DataColumn, DataTable},
    matrix::Matrix,
    project::{Project, Workbook, Worksheet},
};

impl DataTable {
    /// 导出为 CSV 文本。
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

    /// 从 CSV 文本创建工作表；第一列为 X，其余为 Y。
    pub fn from_csv(name: impl Into<String>, text: &str) -> Result<Self, String> {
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
}

impl Matrix {
    /// 导出矩阵为 CSV（包含行索引与列索引）。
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
}

impl Project {
    /// 导出项目中的所有工作表为 CSV 文本包。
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

    /// 从 CSV 文本包创建工作簿 / 工作表。
    pub fn from_csv(name: impl Into<String>, text: &str) -> Result<Self, String> {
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

    #[test]
    fn matrix_csv_has_indices() {
        let matrix = Matrix::new(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let csv = matrix.to_csv();
        assert!(csv.starts_with(", 0, 1"));
        assert!(csv.contains("0, 1, 2"));
    }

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
}
