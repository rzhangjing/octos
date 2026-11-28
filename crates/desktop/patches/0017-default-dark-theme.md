# 0017：默认主题改为深色

## 现象

启动后界面是白色系（One Light）。原因是 zed 默认 `theme.mode = "system"`，跟随操作系统外观；本机系统是浅色。

## 改动

| 位置 | 改动 |
| --- | --- |
| `assets/settings/default.json` | `theme.mode`: `"system"` → **`"dark"`**（`light`/`dark` 两个主题名保留为 One Light / One Dark） |
| `%APPDATA%\ewfuse\settings.json`（用户配置，非仓库） | 该文件由 zed 首次写入时带上了 `"mode": "system"`，会覆盖默认值；已改为 `"mode": "dark"` |

## 为什么两处都要改

- `default.json` 是**产品默认值**，决定新装/重置后的外观；
- 用户配置文件优先级更高，已有 profile 不会被默认值影响，所以当前这套用户数据需要单独改一次。

## 验证

- 修改后无需重启：zed 会热加载 settings，窗口立即切成深色（截图 `docs/dark-default.png`）；
- 新 profile（删掉 `%APPDATA%\ewfuse\settings.json`）启动应为深色；
- `default.json` 仍能被解析（应用正常启动，无 panic）。

## 备注

主题名仍是 zed 的 One Dark / One Light。若要换配色（如 Ayu Dark / Gruvbox Dark），改
`theme.dark` 的值即可，列表见 `assets/themes/`。
