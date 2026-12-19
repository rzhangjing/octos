//! Origin 风格的 Project / Workbook / MatrixBook 容器。

use crate::{data_table::DataTable, image::ImageData, matrix::Matrix};
use serde::{Deserialize, Serialize};

/// 工作表。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Worksheet {
    /// 名称。
    pub name: String,
    /// 数据表。
    pub table: DataTable,
}

impl Worksheet {
    /// 创建工作表。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            table: DataTable::new(""),
        }
    }

    /// 使用已有数据表创建工作表。
    pub fn with_table(name: impl Into<String>, table: DataTable) -> Self {
        Self {
            name: name.into(),
            table,
        }
    }
}

/// 工作簿。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workbook {
    /// 名称。
    pub name: String,
    /// 工作表列表。
    pub worksheets: Vec<Worksheet>,
}

impl Workbook {
    /// 创建工作簿。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            worksheets: Vec::new(),
        }
    }

    /// 添加工作表。
    pub fn add_worksheet(mut self, sheet: Worksheet) -> Self {
        self.worksheets.push(sheet);
        self
    }

    /// 按名称查找工作表。
    pub fn worksheet(&self, name: &str) -> Option<&Worksheet> {
        self.worksheets.iter().find(|sheet| sheet.name == name)
    }
}

/// 矩阵页。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatrixSheet {
    /// 名称。
    pub name: String,
    /// 矩阵对象。
    pub matrices: Vec<Matrix>,
}

impl MatrixSheet {
    /// 创建矩阵页。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            matrices: Vec::new(),
        }
    }

    /// 添加矩阵。
    pub fn add_matrix(mut self, matrix: Matrix) -> Self {
        self.matrices.push(matrix);
        self
    }
}

/// 矩阵簿。
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MatrixBook {
    /// 名称。
    pub name: String,
    /// 矩阵页列表。
    pub sheets: Vec<MatrixSheet>,
}

impl MatrixBook {
    /// 创建矩阵簿。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            sheets: Vec::new(),
        }
    }

    /// 添加矩阵页。
    pub fn add_sheet(mut self, sheet: MatrixSheet) -> Self {
        self.sheets.push(sheet);
        self
    }

    /// 按名称查找矩阵页。
    pub fn sheet(&self, name: &str) -> Option<&MatrixSheet> {
        self.sheets.iter().find(|sheet| sheet.name == name)
    }
}

/// 项目。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Project {
    /// 名称。
    pub name: String,
    /// 工作簿。
    pub workbooks: Vec<Workbook>,
    /// 矩阵簿。
    pub matrices: Vec<MatrixBook>,
    /// 图像。
    pub images: Vec<ImageData>,
}

impl Project {
    /// 创建项目。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            workbooks: Vec::new(),
            matrices: Vec::new(),
            images: Vec::new(),
        }
    }

    /// 序列化为 JSON。
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    /// 从 JSON 反序列化。
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| error.to_string())
    }

    /// 添加工作簿。
    pub fn add_workbook(mut self, workbook: Workbook) -> Self {
        self.workbooks.push(workbook);
        self
    }

    /// 添加矩阵簿。
    pub fn add_matrix_book(mut self, book: MatrixBook) -> Self {
        self.matrices.push(book);
        self
    }

    /// 添加图像。
    pub fn add_image(mut self, image: ImageData) -> Self {
        self.images.push(image);
        self
    }

    /// 按名称查找工作簿。
    pub fn workbook(&self, name: &str) -> Option<&Workbook> {
        self.workbooks.iter().find(|book| book.name == name)
    }

    /// 按名称查找矩阵簿。
    pub fn matrix_book(&self, name: &str) -> Option<&MatrixBook> {
        self.matrices.iter().find(|book| book.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_table::ColumnRole;
    use ecolor::Color32;

    #[test]
    fn project_contains_workbook_and_matrix() {
        let table = DataTable::new("Data").add_f64("X", vec![0.0, 1.0], ColumnRole::X);
        let project = Project::new("Demo")
            .add_workbook(
                Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
            )
            .add_matrix_book(MatrixBook::new("Matrix1").add_sheet(
                MatrixSheet::new("MSheet1").add_matrix(Matrix::new(vec![vec![1.0, 2.0]])),
            ));

        assert!(project.workbook("Book1").is_some());
        assert!(
            project
                .workbook("Book1")
                .unwrap()
                .worksheet("Data")
                .is_some()
        );
        assert!(project.matrix_book("Matrix1").is_some());
    }

    #[test]
    fn project_json_roundtrip_with_images() {
        let table = DataTable::new("Data").add_f64("X", vec![0.0, 1.0], ColumnRole::X);
        let project = Project::new("Demo")
            .add_workbook(
                Workbook::new("Book1").add_worksheet(Worksheet::with_table("Data", table)),
            )
            .add_matrix_book(MatrixBook::new("Matrix1").add_sheet(
                MatrixSheet::new("MSheet1").add_matrix(Matrix::new(vec![vec![1.0, 2.0]])),
            ))
            .add_image(ImageData::new(1, 1, [Color32::from_rgb(1, 2, 3)]));
        let json = project.to_json().unwrap();
        let parsed = Project::from_json(&json).unwrap();
        assert_eq!(parsed.name, "Demo");
        assert_eq!(parsed.workbooks.len(), 1);
        assert_eq!(parsed.matrices.len(), 1);
        assert_eq!(parsed.images.len(), 1);
        assert_eq!(
            parsed.images[0].pixel(0, 0),
            Some(Color32::from_rgb(1, 2, 3))
        );
    }
}
