//! 查询条件。
//!
//! [`Query`] 是纯粹的「值对象」：所有条件之间是「与」关系，未设置的条件表示
//! 不限制。它本身不做任何 IO，真正的 SQL 拼装在 `store::filter_clause` 中完成，
//! 参数一律走占位符绑定（不存在字符串拼接注入）。

use time::OffsetDateTime;

/// 查询条件，所有条件之间是「与」关系。
///
/// 默认值（[`Query::default`]）表示「不限条件、取 0 条」；
/// 通常用 [`Query::new`] 得到「最新在前、取 100 条」的常用组合，
/// 再用各个构建器方法逐步收窄。
#[derive(Clone, Debug, Default)]
pub struct Query {
    /// 操作人 ID（精确匹配）。
    pub user_id: Option<String>,
    /// 动作名（精确匹配）。
    pub action: Option<String>,
    /// 关键字：动作、对象、详情、操作人（模糊匹配）。
    ///
    /// 匹配是大小写不敏感的 SQL `LIKE`，并会转义 `%`、`_` 与 `\`，
    /// 因此用户输入不会被当成通配符。
    pub keyword: Option<String>,
    /// 起始时间（含）。
    pub from: Option<OffsetDateTime>,
    /// 结束时间（含）。
    pub to: Option<OffsetDateTime>,
    /// 返回条数，默认 100，最大 1000。
    ///
    /// 实际生效值由存储层夹取到 `1..=1000`；设为 0 会得到 1 条而不是报错。
    pub limit: usize,
    /// 游标：返回发生时间早于该时刻的记录（上一页最后一条的时间）。
    ///
    /// 单位为微秒的 Unix 时间戳；`None` 表示从最新一条开始。
    /// 由 [`Query::before`] 负责填充，翻页时不要手工传这个字段。
    pub before_us: Option<i64>,
}

impl Query {
    /// 默认条件：最新在前，取 100 条。
    ///
    /// 这是分页浏览的起点；后续用构建器方法追加过滤条件。
    pub fn new() -> Self {
        Self {
            limit: 100,
            ..Self::default()
        }
    }

    /// 只看某个操作人。
    ///
    /// 入参先按 `Into<String>` 转换，调用方可以直接传 `&str` 或 `String`。
    #[must_use]
    pub fn user(mut self, user_id: impl Into<String>) -> Self {
        self.user_id = Some(user_id.into());
        self
    }

    /// 只看某个动作。
    ///
    /// 精确匹配，不做模糊或大小写折叠。
    #[must_use]
    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// 关键字模糊匹配。
    ///
    /// 匹配范围是动作、对象、详情、操作人四个字段，任一命中即算命中；
    /// 特殊字符会被转义，因此可以安全地接受用户输入。
    #[must_use]
    pub fn keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keyword = Some(keyword.into());
        self
    }

    /// 时间范围（含两端）。
    ///
    /// `from` 与 `to` 都会包含在结果里；传反了不会报错，只会查不到数据。
    #[must_use]
    pub fn time_range(mut self, from: OffsetDateTime, to: OffsetDateTime) -> Self {
        self.from = Some(from);
        self.to = Some(to);
        self
    }

    /// 返回条数（会自动限制在 `1..=1000`）。
    ///
    /// 这里只记录调用方的意图，夹取发生在存储层，
    /// 便于将来调整上限而不必改动调用方代码。
    #[must_use]
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }

    /// 从某条记录之前继续取（翻页），传入上一页最后一条的 `occurred_at`。
    ///
    /// 使用「严格小于」而非 `offset`，这样即使翻页期间有新记录写入，
    /// 也不会出现重复行或漏行。
    #[must_use]
    pub fn before(mut self, occurred_at: OffsetDateTime) -> Self {
        self.before_us = Some(to_micros(occurred_at));
        self
    }
}

/// 把带时区的时间点转成微秒级 Unix 时间戳（数据库里的存储格式）。
///
/// 溢出时退化为 0（`unwrap_or_default`），与存储层的容错策略保持一致。
fn to_micros(at: OffsetDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000).unwrap_or_default()
}
