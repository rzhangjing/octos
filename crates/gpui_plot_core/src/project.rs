//! Origin 风格的 Project / Workbook / MatrixBook 容器。

use crate::{PageLayout, PlotError, data_table::DataTable, image::ImageData, matrix::Matrix};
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
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            table: DataTable::new(""),
        }
    }

    /// 使用已有数据表创建工作表。
    /// 输入：`name`、`table`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn with_table(name: impl Into<String>, table: DataTable) -> Self {
        Self {
            name: name.into(),
            table,
        }
    }

    /// 重命名工作表。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rename(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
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
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            worksheets: Vec::new(),
        }
    }

    /// 添加工作表。
    /// 输入：`self`、`sheet`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_worksheet(mut self, sheet: Worksheet) -> Self {
        self.worksheets.push(sheet);
        self
    }

    /// 删除指定名称的工作表。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_worksheet(mut self, name: &str) -> Self {
        self.worksheets.retain(|sheet| sheet.name != name);
        self
    }

    /// 移动工作表顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_worksheet(&mut self, from: usize, to: usize) -> bool {
        move_item(&mut self.worksheets, from, to)
    }

    /// 按名称查找工作表。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn worksheet(&self, name: &str) -> Option<&Worksheet> {
        self.worksheets.iter().find(|sheet| sheet.name == name)
    }

    /// 按名称可变访问工作表。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn worksheet_mut(&mut self, name: &str) -> Option<&mut Worksheet> {
        self.worksheets.iter_mut().find(|sheet| sheet.name == name)
    }

    /// 重命名工作簿。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rename(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// 工作表数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn worksheet_count(&self) -> usize {
        self.worksheets.len()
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
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            matrices: Vec::new(),
        }
    }

    /// 添加矩阵。
    /// 输入：`self`、`matrix`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_matrix(mut self, matrix: Matrix) -> Self {
        self.matrices.push(matrix);
        self
    }

    /// 重命名矩阵页。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rename(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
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
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            sheets: Vec::new(),
        }
    }

    /// 添加矩阵页。
    /// 输入：`self`、`sheet`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_sheet(mut self, sheet: MatrixSheet) -> Self {
        self.sheets.push(sheet);
        self
    }

    /// 删除指定名称的矩阵页。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_sheet(mut self, name: &str) -> Self {
        self.sheets.retain(|sheet| sheet.name != name);
        self
    }

    /// 移动矩阵页顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_sheet(&mut self, from: usize, to: usize) -> bool {
        move_item(&mut self.sheets, from, to)
    }

    /// 按名称查找矩阵页。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn sheet(&self, name: &str) -> Option<&MatrixSheet> {
        self.sheets.iter().find(|sheet| sheet.name == name)
    }

    /// 按名称可变访问矩阵页。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn sheet_mut(&mut self, name: &str) -> Option<&mut MatrixSheet> {
        self.sheets.iter_mut().find(|sheet| sheet.name == name)
    }

    /// 重命名矩阵簿。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rename(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// 矩阵页数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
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
    /// 页面布局。
    #[serde(default)]
    pub pages: Vec<PageLayout>,
}

/// 功能：移动图元（`move_item`）。
/// 输入：`items`、`from`、`to`。
/// 返回：返回 `bool`。
/// 行为：执行函数名对应的处理并返回结果。
/// 约束：调用方需保证输入满足函数签名和上下文约束。
/// 用途：作为内部实现使用。
fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

impl Project {
    /// 创建项目。
    /// 输入：`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            workbooks: Vec::new(),
            matrices: Vec::new(),
            images: Vec::new(),
            pages: Vec::new(),
        }
    }

    /// 重命名项目。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn rename(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// 序列化为 JSON。
    /// 输入：`self`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前值转换为目标形式。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn to_json(&self) -> Result<String, PlotError> {
        serde_json::to_string(self).map_err(PlotError::from)
    }

    /// 从 JSON 反序列化。
    /// 输入：`text`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从输入来源构造当前类型。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn from_json(text: &str) -> Result<Self, PlotError> {
        serde_json::from_str(text).map_err(PlotError::from)
    }

    /// 将 Project 保存为 JSON 文件。
    /// 输入：`self`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：将当前内容写入目标存储。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn save_json(&self, path: impl AsRef<std::path::Path>) -> Result<(), PlotError> {
        std::fs::write(path, self.to_json()?).map_err(PlotError::from)
    }

    /// 从 JSON 文件加载 Project。
    /// 输入：`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：从外部来源读取数据并完成构造。
    /// 约束：失败时通过 PlotError 返回错误，调用方需要处理。
    /// 用途：作为公开接口使用。
    pub fn load_json(path: impl AsRef<std::path::Path>) -> Result<Self, PlotError> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        Self::from_json(&text)
    }

    /// 添加工作簿。
    /// 输入：`self`、`workbook`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_workbook(mut self, workbook: Workbook) -> Self {
        self.workbooks.push(workbook);
        self
    }

    /// 删除指定名称的工作簿。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_workbook(mut self, name: &str) -> Self {
        self.workbooks.retain(|workbook| workbook.name != name);
        self
    }

    /// 添加矩阵簿。
    /// 输入：`self`、`book`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_matrix_book(mut self, book: MatrixBook) -> Self {
        self.matrices.push(book);
        self
    }

    /// 删除指定名称的矩阵簿。
    /// 输入：`self`、`name`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_matrix_book(mut self, name: &str) -> Self {
        self.matrices.retain(|book| book.name != name);
        self
    }

    /// 添加图像。
    /// 输入：`self`、`image`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_image(mut self, image: ImageData) -> Self {
        self.images.push(image);
        self
    }

    /// 图像列表。
    /// 输入：`self`。
    /// 返回：返回 `&[ImageData]`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn images(&self) -> &[ImageData] {
        &self.images
    }

    /// 按索引访问图像。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn image(&self, index: usize) -> Option<&ImageData> {
        self.images.get(index)
    }

    /// 按索引可变访问图像。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn image_mut(&mut self, index: usize) -> Option<&mut ImageData> {
        self.images.get_mut(index)
    }

    /// 清除全部图像。
    /// 输入：`self`。
    /// 返回：无返回值。
    /// 行为：清空对应状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn clear_images(&mut self) {
        self.images.clear();
    }

    /// 添加页面布局。
    /// 输入：`self`、`page`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn add_page(mut self, page: PageLayout) -> Self {
        self.pages.push(page);
        self
    }

    /// 页面布局列表。
    /// 输入：`self`。
    /// 返回：返回 `&[PageLayout]`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn pages(&self) -> &[PageLayout] {
        &self.pages
    }

    /// 按索引访问页面布局。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn page(&self, index: usize) -> Option<&PageLayout> {
        self.pages.get(index)
    }

    /// 按索引可变访问页面布局。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn page_mut(&mut self, index: usize) -> Option<&mut PageLayout> {
        self.pages.get_mut(index)
    }

    /// 删除指定索引的页面布局。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_page(&mut self, index: usize) -> Option<PageLayout> {
        if index < self.pages.len() {
            Some(self.pages.remove(index))
        } else {
            None
        }
    }

    /// 清除全部页面布局。
    /// 输入：`self`。
    /// 返回：无返回值。
    /// 行为：清空对应状态。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn clear_pages(&mut self) {
        self.pages.clear();
    }

    /// 按名称查找页面布局。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn page_by_name(&self, name: &str) -> Option<&PageLayout> {
        self.pages
            .iter()
            .find(|page| page.name.as_deref() == Some(name))
    }

    /// 按名称可变访问页面布局。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn page_mut_by_name(&mut self, name: &str) -> Option<&mut PageLayout> {
        self.pages
            .iter_mut()
            .find(|page| page.name.as_deref() == Some(name))
    }

    /// 按名称删除页面布局。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_page_by_name(&mut self, name: &str) -> Option<PageLayout> {
        let index = self
            .pages
            .iter()
            .position(|page| page.name.as_deref() == Some(name))?;
        Some(self.pages.remove(index))
    }

    /// 移动工作簿顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_workbook(&mut self, from: usize, to: usize) -> bool {
        move_item(&mut self.workbooks, from, to)
    }

    /// 移动矩阵簿顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_matrix_book(&mut self, from: usize, to: usize) -> bool {
        move_item(&mut self.matrices, from, to)
    }

    /// 移动图像顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_image(&mut self, from: usize, to: usize) -> bool {
        move_item(&mut self.images, from, to)
    }

    /// 移动页面布局顺序。
    /// 输入：`self`、`from`、`to`。
    /// 返回：返回 `bool`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn move_page(&mut self, from: usize, to: usize) -> bool {
        move_item(&mut self.pages, from, to)
    }

    /// 按名称查找工作簿。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn workbook(&self, name: &str) -> Option<&Workbook> {
        self.workbooks.iter().find(|book| book.name == name)
    }

    /// 按名称可变访问工作簿。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn workbook_mut(&mut self, name: &str) -> Option<&mut Workbook> {
        self.workbooks.iter_mut().find(|book| book.name == name)
    }

    /// 按名称查找矩阵簿。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn matrix_book(&self, name: &str) -> Option<&MatrixBook> {
        self.matrices.iter().find(|book| book.name == name)
    }

    /// 按名称可变访问矩阵簿。
    /// 输入：`self`、`name`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn matrix_book_mut(&mut self, name: &str) -> Option<&mut MatrixBook> {
        self.matrices.iter_mut().find(|book| book.name == name)
    }

    /// 删除指定索引的图像。
    /// 输入：`self`、`index`。
    /// 返回：返回可选值。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn remove_image(&mut self, index: usize) -> Option<ImageData> {
        if index < self.images.len() {
            Some(self.images.remove(index))
        } else {
            None
        }
    }

    /// 工作簿数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn workbook_count(&self) -> usize {
        self.workbooks.len()
    }

    /// 矩阵簿数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn matrix_book_count(&self) -> usize {
        self.matrices.len()
    }

    /// 图像数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn image_count(&self) -> usize {
        self.images.len()
    }

    /// 页面布局数量。
    /// 输入：`self`。
    /// 返回：返回 `usize`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 约束：调用方需保证输入满足函数签名和上下文约束。
    /// 用途：作为公开接口使用。
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_table::ColumnRole;
    use crate::{NormalizedRect, PageLayout, Template};
    use ecolor::Color32;

    /// 功能：验证 `project_contains_workbook_and_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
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

    /// 功能：验证 `project_json_roundtrip_with_images` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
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

    /// 功能：验证 `remove_workbook_worksheet_and_matrix` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn remove_workbook_worksheet_and_matrix() {
        let project = Project::new("Demo")
            .add_workbook(
                Workbook::new("Book1")
                    .add_worksheet(Worksheet::new("A"))
                    .add_worksheet(Worksheet::new("B")),
            )
            .add_matrix_book(
                MatrixBook::new("Matrix1")
                    .add_sheet(MatrixSheet::new("M1"))
                    .add_sheet(MatrixSheet::new("M2")),
            )
            .remove_workbook("Book1")
            .remove_matrix_book("Matrix1");
        assert!(project.workbooks.is_empty());
        assert!(project.matrices.is_empty());
        let project = Project::new("Demo").add_workbook(
            Workbook::new("Book1")
                .add_worksheet(Worksheet::new("A"))
                .add_worksheet(Worksheet::new("B"))
                .remove_worksheet("A"),
        );
        assert_eq!(project.workbooks[0].worksheets.len(), 1);
        let project = Project::new("Demo").add_matrix_book(
            MatrixBook::new("Matrix1")
                .add_sheet(MatrixSheet::new("M1"))
                .add_sheet(MatrixSheet::new("M2"))
                .remove_sheet("M1"),
        );
        assert_eq!(project.matrices[0].sheets.len(), 1);
    }

    /// 功能：验证 `project_save_and_load_file` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn project_save_and_load_file() {
        let project = Project::new("FileDemo").add_workbook(Workbook::new("Book1"));
        let path =
            std::env::temp_dir().join(format!("gpui_plot_project_{}.json", std::process::id()));
        project.save_json(&path).unwrap();
        let loaded = Project::load_json(&path).unwrap();
        assert_eq!(loaded.name, "FileDemo");
        assert_eq!(loaded.workbooks.len(), 1);
        let _ = std::fs::remove_file(&path);
    }

    /// 功能：验证 `mutable_project_accessors_and_image_removal` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn mutable_project_accessors_and_image_removal() {
        let mut project = Project::new("Demo")
            .add_workbook(Workbook::new("Book1").add_worksheet(Worksheet::new("A")))
            .add_matrix_book(MatrixBook::new("Matrix1").add_sheet(MatrixSheet::new("M1")))
            .add_image(ImageData::new(1, 1, [Color32::from_rgb(1, 2, 3)]));
        assert!(
            project
                .workbook_mut("Book1")
                .and_then(|book| book.worksheet_mut("A"))
                .is_some()
        );
        assert!(
            project
                .matrix_book_mut("Matrix1")
                .and_then(|book| book.sheet_mut("M1"))
                .is_some()
        );
        assert_eq!(project.images().len(), 1);
        assert_eq!(project.image(0).unwrap().width, 1);
        assert!(project.image_mut(0).is_some());
        assert!(project.remove_image(0).is_some());
        assert!(project.images.is_empty());
        assert!(project.remove_image(9).is_none());
        project = project.add_image(ImageData::new(1, 1, [Color32::from_rgb(4, 5, 6)]));
        project.clear_images();
        assert!(project.images().is_empty());
    }

    /// 功能：验证 `project_pages_are_persisted` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn project_pages_are_persisted() {
        let page = PageLayout {
            name: Some("Page 1".into()),
            template: Some(Template::FourPanel),
            layers: vec![NormalizedRect::new(0.0, 0.0, 0.5, 1.0)],
            layer_ids: vec!["layer-a".into()],
            visible: vec![true],
            page_size: Some([800.0, 600.0]),
        };
        let mut project = Project::new("Demo").add_page(page.clone());
        assert_eq!(project.pages().len(), 1);
        assert_eq!(project.page(0), Some(&page));
        assert!(project.page_mut(0).is_some());
        let loaded = Project::from_json(&project.to_json().unwrap()).unwrap();
        assert_eq!(loaded.pages, vec![page.clone()]);
        assert_eq!(project.remove_page(0), Some(page.clone()));
        assert!(project.pages().is_empty());
        project.clear_pages();
        assert!(project.page(0).is_none());
        let legacy = r#"{"name":"Legacy","workbooks":[],"matrices":[],"images":[]}"#;
        assert!(Project::from_json(legacy).unwrap().pages.is_empty());
        project = project.add_page(page);
        assert!(project.page_by_name("Page 1").is_some());
        assert!(project.page_mut_by_name("Page 1").is_some());
        assert!(project.remove_page_by_name("Page 1").is_some());
        assert!(project.pages().is_empty());
    }

    /// 功能：验证 `reorder_containers` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn reorder_containers() {
        let mut book = Workbook::new("Book")
            .add_worksheet(Worksheet::new("A"))
            .add_worksheet(Worksheet::new("B"));
        assert!(book.move_worksheet(1, 0));
        assert_eq!(book.worksheets[0].name, "B");
        assert!(!book.move_worksheet(9, 0));

        let mut matrix_book = MatrixBook::new("Matrix")
            .add_sheet(MatrixSheet::new("A"))
            .add_sheet(MatrixSheet::new("B"));
        assert!(matrix_book.move_sheet(1, 0));
        assert_eq!(matrix_book.sheets[0].name, "B");
        assert!(!matrix_book.move_sheet(0, 9));

        let page = |name: &str| PageLayout {
            name: Some(name.into()),
            template: None,
            layers: vec![],
            layer_ids: vec![],
            visible: vec![],
            page_size: None,
        };
        let mut project = Project::new("Demo")
            .add_workbook(Workbook::new("A"))
            .add_workbook(Workbook::new("B"))
            .add_matrix_book(MatrixBook::new("M1"))
            .add_matrix_book(MatrixBook::new("M2"))
            .add_image(ImageData::new(1, 1, [Color32::from_rgb(1, 2, 3)]))
            .add_image(ImageData::new(
                2,
                1,
                [Color32::from_rgb(4, 5, 6), Color32::from_rgb(7, 8, 9)],
            ))
            .add_page(page("P1"))
            .add_page(page("P2"));
        assert!(project.move_workbook(1, 0));
        assert_eq!(project.workbooks[0].name, "B");
        assert!(project.move_matrix_book(1, 0));
        assert_eq!(project.matrices[0].name, "M2");
        assert!(project.move_image(1, 0));
        assert_eq!(project.images[0].width, 2);
        assert!(project.move_page(1, 0));
        assert_eq!(project.pages[0].name.as_deref(), Some("P2"));
        assert!(!project.move_page(0, 99));
    }

    /// 功能：验证 `rename_project_containers` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn rename_project_containers() {
        let project = Project::new("Project")
            .rename("Renamed")
            .add_workbook(
                Workbook::new("Book")
                    .rename("Book2")
                    .add_worksheet(Worksheet::new("Sheet").rename("Sheet2")),
            )
            .add_matrix_book(
                MatrixBook::new("Matrix")
                    .rename("Matrix2")
                    .add_sheet(MatrixSheet::new("Page").rename("Page2")),
            );
        assert_eq!(project.name, "Renamed");
        assert_eq!(project.workbooks[0].name, "Book2");
        assert_eq!(project.workbooks[0].worksheets[0].name, "Sheet2");
        assert_eq!(project.matrices[0].name, "Matrix2");
        assert_eq!(project.matrices[0].sheets[0].name, "Page2");
    }

    /// 功能：验证 `container_counts` 测试场景。
    /// 输入：无。
    /// 返回：无返回值。
    /// 行为：构造测试场景并断言结果符合预期。
    /// 约束：断言失败表示对应回归。
    /// 用途：仅测试构建使用。
    #[test]
    fn container_counts() {
        let book = Workbook::new("Book")
            .add_worksheet(Worksheet::new("A"))
            .add_worksheet(Worksheet::new("B"));
        let matrix_book = MatrixBook::new("Matrix")
            .add_sheet(MatrixSheet::new("A"))
            .add_sheet(MatrixSheet::new("B"));
        assert_eq!(book.worksheet_count(), 2);
        assert_eq!(matrix_book.sheet_count(), 2);
        let page = PageLayout {
            name: None,
            template: None,
            layers: vec![],
            layer_ids: vec![],
            visible: vec![],
            page_size: None,
        };
        let project = Project::new("Demo")
            .add_workbook(book)
            .add_matrix_book(matrix_book)
            .add_image(ImageData::new(1, 1, [Color32::from_rgb(1, 2, 3)]))
            .add_page(page);
        assert_eq!(project.workbook_count(), 1);
        assert_eq!(project.matrix_book_count(), 1);
        assert_eq!(project.image_count(), 1);
        assert_eq!(project.page_count(), 1);
    }
}
