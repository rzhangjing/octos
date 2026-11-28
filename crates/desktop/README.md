# ewfuse desktop

基于 Zed（zed@f126950）换底的桌面工作台。构建说明与阶段计划见
[docs/PORT-PLAN.md](docs/PORT-PLAN.md)。

## 构建

    cd crates/desktop
    cargo build -p ewfuse          # 产物 target/debug/ewfuse.exe（改名后）

## 目录

  * crates/   Zed 原树（逐字节 vendor，偏离全部在 patches/）
  * ssets/   Zed 资源（图标 / 字体 / 主题 / 键位 / 默认设置）
  * patches/  对上游的全部补丁
  * scripts/  endor-zed.ps1（重建）与 check-octos-untouched.ps1

## 许可

GPL-3.0-or-later，见 LICENSE-GPL / COPYING；归属与修改说明见 NOTICE。