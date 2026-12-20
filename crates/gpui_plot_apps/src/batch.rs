//! 批处理任务与执行器。

use crate::helpers::*;
use crate::prelude::*;

/// 批处理任务。
pub struct BatchJob {
    /// 任务名称。
    pub name: String,
    /// 项目。
    pub project: Project,
    /// 要执行的 App ID。
    pub apps: Vec<String>,
}

impl BatchJob {
    /// 创建批处理任务。
    /// 输入：`name`、`project`、`apps`。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new(
        name: impl Into<String>,
        project: Project,
        apps: impl IntoIterator<Item = String>,
    ) -> Self {
        Self {
            name: name.into(),
            project,
            apps: apps.into_iter().collect(),
        }
    }
}

/// 批处理结果。
#[derive(Clone, Debug)]
pub struct BatchResult {
    /// 任务名称。
    pub name: String,
    /// 各 App 结果。
    pub results: Vec<AppResult>,
    /// 失败信息。
    pub error: Option<PlotError>,
}

impl BatchResult {
    /// 将批处理结果导出为 CSV 行（不含表头）。
    /// 输入：`self`。
    /// 返回：返回 `String`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn to_csv(&self) -> String {
        let mut output = String::new();
        for result in &self.results {
            output.push_str(&format!(
                "{},{},{},{}\n",
                escape_csv(&self.name),
                escape_csv(&result.app_id),
                escape_csv(&result.title),
                escape_csv(&result.text),
            ));
        }
        if let Some(error) = &self.error {
            output.push_str(&format!(
                "{},,,{}\n",
                escape_csv(&self.name),
                escape_csv(&error.to_string())
            ));
        }
        output
    }

    /// 将批处理结果序列化为 JSON。
    /// 输入：`self`。
    /// 返回：返回 `String`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn to_json(&self) -> String {
        let results = self
            .results
            .iter()
            .map(|result| {
                format!(
                    "{{\"app_id\":\"{}\",\"title\":\"{}\",\"text\":\"{}\"}}",
                    escape_json(&result.app_id),
                    escape_json(&result.title),
                    escape_json(&result.text)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let error = match &self.error {
            Some(error) => format!("\"{}\"", escape_json(&error.to_string())),
            None => "null".to_string(),
        };
        format!(
            "{{\"name\":\"{}\",\"results\":[{}],\"error\":{}}}",
            escape_json(&self.name),
            results,
            error
        )
    }
}

/// 批处理执行器。
#[derive(Default)]
pub struct BatchRunner {
    jobs: Vec<BatchJob>,
}

impl BatchRunner {
    /// 创建批处理执行器。
    /// 输入：无。
    /// 返回：返回当前类型实例。
    /// 行为：使用默认字段配置构造当前类型。
    /// 用途：作为公开接口使用。
    pub fn new() -> Self {
        Self::default()
    }

    /// 添加任务。
    /// 输入：`self`、`job`。
    /// 返回：返回当前类型实例。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn add_job(mut self, job: BatchJob) -> Self {
        self.jobs.push(job);
        self
    }

    /// 执行所有任务。
    /// 输入：`self`、`registry`。
    /// 返回：返回 `Vec<BatchResult>`。
    /// 行为：读取项目输入，执行对应分析并向上下文写入结果。
    /// 用途：作为公开接口使用。
    pub fn run(&mut self, registry: &mut AppRegistry) -> Vec<BatchResult> {
        self.jobs
            .iter()
            .map(|job| {
                let mut context = AppRunContext::new(job.project.clone());
                let mut error = None;
                for app in &job.apps {
                    if let Err(err) = registry.run(app, &mut context) {
                        error = Some(err);
                        break;
                    }
                }
                BatchResult {
                    name: job.name.clone(),
                    results: context.results,
                    error,
                }
            })
            .collect()
    }

    /// 执行所有任务并导出为 CSV。
    /// 输入：`self`、`registry`。
    /// 返回：返回 `String`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn run_to_csv(&mut self, registry: &mut AppRegistry) -> String {
        let mut output = String::from("job,app_id,title,text\n");
        for result in self.run(registry) {
            output.push_str(&result.to_csv());
        }
        output
    }

    /// 执行所有任务并将结果写入 CSV 文件。
    /// 输入：`self`、`registry`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn run_to_csv_file(
        &mut self,
        registry: &mut AppRegistry,
        path: impl AsRef<std::path::Path>,
    ) -> Result<(), PlotError> {
        std::fs::write(path, self.run_to_csv(registry)).map_err(PlotError::from)
    }

    /// 执行所有任务并导出 JSON。
    /// 输入：`self`、`registry`。
    /// 返回：返回 `String`。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn run_to_json(&mut self, registry: &mut AppRegistry) -> String {
        let jobs = self
            .run(registry)
            .iter()
            .map(BatchResult::to_json)
            .collect::<Vec<_>>()
            .join(",");
        format!("[{jobs}]")
    }

    /// 执行所有任务并写入 JSON 文件。
    /// 输入：`self`、`registry`、`path`。
    /// 返回：成功时返回结果，失败时返回 PlotError。
    /// 行为：执行函数名对应的处理并返回结果。
    /// 用途：作为公开接口使用。
    pub fn run_to_json_file(
        &mut self,
        registry: &mut AppRegistry,
        path: impl AsRef<std::path::Path>,
    ) -> Result<(), PlotError> {
        std::fs::write(path, self.run_to_json(registry)).map_err(PlotError::from)
    }
}
