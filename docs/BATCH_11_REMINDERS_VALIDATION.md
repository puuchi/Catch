# 第十一批：R08 截止提醒

日期：2026-11-21。仅使用临时目录、公开脱敏兼容样例及浏览器内存演示数据；未操作真实用户数据。本批 R08 为部分满足，真实 Windows 通知及睡眠验收尚未完成。

## 改动范围

- `crates/catch-core/src/todos.rs`：截止区分日期与 RFC3339；完成日期仍只接受日期。
- `crates/catch-app/src/reminders.rs`、`tests/reminders.rs`：持久提醒身份、稍后/忽略、通知发送结果、主/备份故障及去重。
- `crates/catch-app/src/profile.rs`、`tests/profile_upgrade.rs`：侧文件完整语义校验与第一代拒读屏障；重复模板也拒读精确截止。
- `src-tauri/src/reminders.rs`、`main.rs`、`data_safety.rs`、`Cargo.toml`：Windows toast、IPC、后台检查、恢复重载，与统一托盘联动。
- `frontend/src/components/Reminders.vue`、`DeadlineDialog.vue`、`DatePicker.vue`、`DateField.vue`、`deadline.ts`、`display.ts`、`Todos.vue`、`bridge.ts`、`App.vue`：紧凑入口、提醒列表、日期型时刻、精确输入、本地显示及原待办定位。
- `site/demo/browser.js`：仅 `?scenario=reminders` 启用第二代提醒界面和内存提醒样例；普通第一代演示不调用提醒 API。该样例不发送系统通知、不持久化，不能替代后端验收。

提醒格式与故障策略见 [R08_REMINDERS_DESIGN.md](R08_REMINDERS_DESIGN.md)。统一 companion/tray 的其他业务不计入本批 R08 验收。

## 自动检查

| 实际检查 | 结果 | 范围与边界 |
|---|---|---|
| `cargo test -p catch-core --test deadline -p catch-app --test reminders --test profile_upgrade --locked` | 15 通过 | 截止 1、提醒 6、兼容 8；临时数据与故障磁盘 |
| `cargo clippy -p catch-app --test reminders --locked -- -D warnings` | 通过 | 应用引擎及提醒测试 |
| `cargo check --manifest-path src-tauri/Cargo.toml --locked` | 通过 | R08/统一 companion 接线；当时 companion 有两个 warning，随后修复 |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked` | 21 通过 | 原生尺寸、偏好、启动安全等；不代表 toast 展示 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --locked -- -D warnings` | 通过 | 原生完整工作区，无 warning |
| `npm test`（frontend） | 79 通过 | 包括新增 2 项截止与现有界面契约 |
| `node --test test/reminders.test.ts`（frontend） | 2 通过 | 异步 boot 后启用/加载/卸载；提醒刷新不覆盖设置草稿 |
| `npm run check` / `npm run build`（frontend） | 通过 | Vue 类型及生产构建 |
| `npm run build:site` | 通过 | 真实生产组件隔离演示构建，含原型与提醒样例 |

第一次前端全量检查发现原生日期输入违反仓库既有契约，已换回 DateField 并增加 validity 事件；修复后全量 79 项重新通过。无效草稿不能静默保存旧日期。

## 实际浏览器观察

使用 Browser 技能连接既有浏览器，在独立页面 `http://127.0.0.1:4173/desktop-demo/index.html?scenario=reminders` 操作真实生产 Vue 组件。数据与提醒 IPC 为内存演示，不写本地业务文件。

| 操作 | 实际观察 |
|---|---|
| 冷启动第二代样例，打开底部提醒图标 | 加载 1 条到期待办；显示“系统通知不可用：浏览器隔离演示不发送系统通知” |
| 输入无效日期 `2026-02-30`，点击保存 | 对话框保留并提示“请输入有效的本地日期和时间”，未提交旧日期 |
| 新建 `R08 精确提醒验证`，设置 `2000-01-01 10:30` | 截止徽章显示本地 `1月1日 10:30`，未截取 UTC 日期冒充本地日期 |
| 设置日期型时刻为 `08:45`，等待多次后台刷新后保存、重新展开 | 草稿及重新展开后的值均为 `08:45` |
| 点击 `10分` | 待处理计数移除，列表显示暂无待处理；重新到期由后端测试覆盖，浏览器没有等待十分钟 |
| 点击提醒中的“清点待归还的漂流书” | 提醒模态关闭并定位原待办，焦点落到原待办控件；没有创建同名替代品 |
| 完成该原待办，再打开提醒 | 原事项显示今日已完成；提醒为空，底部计数移除 |

完成复选框的自动化 `check` 因点击后 aria-label 从“完成”变成“撤销完成”而报告定位超时；随后检查真实 DOM 确认事项已经勾选完成，提醒列表也为空。未将该工具错误隐藏为无条件成功。

实测暴露并修复了两项生产初始化问题：Reminders 在异步 boot 前 mounted 时跳过加载，改为监听 enabled 后初始化；accept 收到后台提醒刷新时覆盖编辑中的日期时刻，改为设置展开期间保留草稿。修复后重新构建并复验上述结果。

对应组件回归模拟 enabled 从 false 经第一代到第二代的实际启动过程，并验证订阅卸载；设置测试在编辑期间发送后台事件，再验证实际提交的分钟值为 525。原生托盘菜单更新已移到应用与提醒锁释放之后，避免菜单向 UI 线程调度时与回调竞争应用锁。

证据文件（本地 artifacts，不含真实用户数据）：

- `artifacts/r08-exact-deadline.png`
- `artifacts/r08-notification-fallback.png`
- `artifacts/r08-settings-preserved.png`
- `artifacts/r08-completed-reminder-removed.png`

## 未完成验收

- Windows toast 是否真实展示，以及点击 toast 是否打开原待办；仅已编译 Windows API。
- 系统设置禁用通知后的真实权限分支；浏览器仅观察明确标识的替代提示样例。
- 主窗口收起后的真实提醒与托盘可见性、真实睡眠/唤醒合并、真实应用重启去重。
- 日期/截止修改及删除后的真实桌面交互；后端临时目录测试已覆盖旧 token 失效。
- 真实多屏/DPI/缩放及窄主窗中的提醒对话框布局。

后端重启去重、稍后跨重启、完成/删除/改截止失效、通知失败持久回退、坏文件与写入故障均有通过的测试；这些测试不作为对应实机观察的替代。未生成安装包、推送或发布。
