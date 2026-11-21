# 第二批：R02 / R04 实现与验证

日期：2026-11-20。用户确认复用真实 Vue 组件的修订原型后实施，沿用功能分支 `feat/requirements-baseline-audit`。保留既有标题栏、导航、图标、颜色、卡片和操作方式，没有整体 UI 重设计。

## 实现范围

| 编号 | 实际改动 | 文件 |
| --- | --- | --- |
| R02 | 窗口设置增加可记忆的 100% / 115% / 130% / 150% 界面大小，默认 115%；成功保存后才应用，失败保留原值；窗口最小尺寸随应用及系统缩放调整，并限制在当前工作区内 | `frontend/src/{models.ts,ui-scale.ts,store.ts,App.vue}`、`components/Settings.vue`、`src-tauri/src/{main.rs,preferences.rs}` |
| R02 | 菜单、日历、时间输入、成长面板及提示位置换算为应用缩放后的坐标；移动和系统 DPI 变化请求重新报告布局；短窗允许滚动，不再因窄窗将关键文字自动缩至 8px | `frontend/src/components/{ActionMenu,CalendarDialog,TimeField}.vue`、`tooltip.ts`、`style.css` |
| R04 | 原图标工具栏允许换行；数量角标固定位置；中英文长名称换行，解除按钮保宽；完整名称和路径提示、明确解除关联不删除原资料 | `frontend/src/components/Todos.vue`、`style.css` |
| 同步 | 演示宿主增加偏好字段；原型直接使用当前生产组件，不再重复注入缩放；补偏好保存、失败和并发测试 | `site/demo/browser.js`、`docs/prototypes/{prototype-frame.js,prototype-bridge.js,README.md}`、`frontend/test/preferences.test.ts` |

100% 指沿用原有 CSS 基准，body 为 12px，各控件仍保留各自原字号，并非所有文字统一 12px。115% 的 body 等效为 13.8 CSS px。应用缩放由 Catch 偏好控制；浏览器缩放在界面验证中保持 100%；Windows 缩放由操作系统控制。本次原生实测为 Windows 125%，三者分别处理。拉大窗口不会自动改变字号。

## 实际执行

| 检查 | 结果 / 证据 |
| --- | --- |
| `npm.cmd --prefix frontend run check`、`test`、`format:check` | 类型通过，37 项测试通过，格式通过；`artifacts/batch2-frontend-format.log` |
| `npm.cmd test`、`npm.cmd run build:site` | 演示 12 项测试通过，构建通过；`artifacts/batch2-site-{test,build}.log` |
| `node docs/prototypes/build.cjs` | 通过；`artifacts/batch2-prototype-build.log` |
| 独立 Tauri `cargo test`、fmt、Clippy `-D warnings` | 18 项通过，格式和 Clippy 通过；`artifacts/batch2-native-{test,clippy}.log`；含旧偏好、未知档位、非法保存和工作区尺寸保护 |
| `tools/desktop.ps1 -Action build` | release 可执行文件构建通过；`artifacts/batch2-release-build.log`；未生成安装器 |
| 核心 Rust 工作区 | 本批未修改核心逻辑，未重跑；上一批 112 通过、1 项原有忽略不能算本批新执行结果 |

本地可执行文件：`artifacts/tauri-next-target/release/catch-next.exe`。SHA256：`0A629ABBEBE60BA1580EE9A23BA5E0B4CCEBE66B9EA03BE38A5B99EB1F711930`。

## 实际界面观察

- 生产组件演示，432 × 634 CSS 视口、应用 150%：设置面板、待办操作菜单、重复弹窗、嵌套日历及成长面板均观察在视口内。截图 `artifacts/batch2-ui/production-scale-150.png` 已查看，保留原视觉和图标操作。未成功观察 tooltip 显示，不能把坐标修复当作 tooltip 实测通过。
- 隔离压力样例通过原型宿主运行当前生产组件：260 × 510、应用 150%、12 份中英文长名资料和展开备注；解除操作后数量 12 → 11。该尺寸低于原生 150% 最小尺寸，仅是额外压力观察；接入后原型两侧均导入当前源码，不能作为原始布局的前后差异证据。
- 原生 release 使用临时合成 profile，路径记录于 `artifacts/batch2-native-profile.txt`，没有读取真实用户 profile。旧偏好缺少 uiScale，启动采用 115%；12 份合成资料、标题、备注正常恢复。设置 150% 成功落盘，窗口自动拓宽；正常退出再启动，150%、标题、备注及 12 份资料均保留。Windows DPR 为 1.25，重启后报告内区约 406 × 519 CSS、原生尺寸 506 × 648 物理像素。验证结束已正常退出。
- 浏览器旧原型 URL 曾记录 `MutationObserver.observe` 参数错误，源码搜索未发现该调用，来源未确认；新建独立生产演示页后错误日志为空。这只能证明新页本次加载未记录错误。
- 原生首次退出 stderr 记录 Chromium `Failed to unregister class Chrome_WidgetWin_0 ... 1412`；进程退出、随后重启恢复成功，记为本次观察到的非阻断退出警告。日志保存在 `artifacts/batch2-native-{stdout,stderr}.log` 及 restart 对应文件。

## 升级与剩余验收

仅增加可选偏好字段 `uiScale`，不修改待办、事项、投入或资料数据格式。缺失或未知的已存档位按 115% 读取，不因该字段主动重写原偏好文件；显式保存时验证档位并通过既有安全写路径落盘。旧前端未传字段时保留当前设置。旧版本忽略新增偏好，无法提供缩放功能；本批未执行旧可执行文件降级实测。R01 的旧透明度归零仍遵循上一批行为。坏偏好读取不当作空数据。

R02/R04 实现已交付，但覆盖表保留“部分满足”：1080p/2K/4K、多屏、Windows 100%/150%/200% 与跨屏尚未实机验证；原生收起后 WebView 重建、真实磁盘写失败界面也未实测。失败和恢复的单元测试不能替代这些观察。R19 完整备份/迁移/恢复仍仅方案，下一批先实现并验证 R19，再进入 R06/R21 数据格式变化。

只读交叉检查未发现阻断本批的实质缺陷。初次显示后才报告并矫正最小尺寸，可能短暂扩宽，未验收完全无闪变；原生尺寸调整与布局报告失败注入未执行，现有 reportLayout 的 catch 不展示此类失败，仍是故障反馈缺口。

未推送、未发布安装器或 Release。
