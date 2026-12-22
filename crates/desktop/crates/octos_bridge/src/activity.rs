//! Agent 动态（供显控面板/HMI 展示的进程内事件流，P5 显控融合）。
//!
//! 桥接层在关键节点记录事件；HMI 每帧读取最近若干条展示，形成"agent 活动 → 显控"的联动。

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Instant;

/// 一条 agent 动态。
#[derive(Clone, Debug)]
pub struct AgentActivity {
    pub at: Instant,
    pub kind: AgentActivityKind,
}

#[derive(Clone, Debug)]
pub enum AgentActivityKind {
    TurnStarted,
    ToolStarted { name: String },
    ToolCompleted { name: String, success: bool },
    Error { message: String },
    TurnFinished { cancelled: bool },
}

impl AgentActivityKind {
    pub fn label(&self) -> String {
        match self {
            Self::TurnStarted => "开始处理请求".to_string(),
            Self::ToolStarted { name } => format!("调用工具 {name}"),
            Self::ToolCompleted { name, success } => {
                format!("工具 {name} {}", if *success { "完成" } else { "失败" })
            }
            Self::Error { message } => format!("错误：{message}"),
            Self::TurnFinished { cancelled } => {
                if *cancelled {
                    "已取消".to_string()
                } else {
                    "完成".to_string()
                }
            }
        }
    }
}

const MAX_ITEMS: usize = 64;

static ACTIVITY: Mutex<VecDeque<AgentActivity>> = Mutex::new(VecDeque::new());

/// 记录一条动态（保留最近 `MAX_ITEMS` 条）。
pub fn record(kind: AgentActivityKind) {
    let mut items = ACTIVITY.lock().expect("activity");
    items.push_back(AgentActivity {
        at: Instant::now(),
        kind,
    });
    while items.len() > MAX_ITEMS {
        items.pop_front();
    }
}

/// 最近的动态（新的在前）。
pub fn recent(limit: usize) -> Vec<AgentActivity> {
    let items = ACTIVITY.lock().expect("activity");
    items.iter().rev().take(limit).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_keep_recent_activity_newest_first() {
        record(AgentActivityKind::TurnStarted);
        record(AgentActivityKind::ToolStarted {
            name: "echo".to_string(),
        });
        let items = recent(2);
        assert_eq!(items.len(), 2);
        assert!(matches!(
            items[0].kind,
            AgentActivityKind::ToolStarted { .. }
        ));
        assert!(matches!(items[1].kind, AgentActivityKind::TurnStarted));
    }
}
