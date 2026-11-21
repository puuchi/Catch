# 第二代原生集成检查点

对应 `checkpoint/batch-11`，在 batch-09 业务引擎和 batch-10 生产 Vue 组件上启用第二代产品入口。用户验收尚未进行；Windows 操作结果另见 `COMPANION_NATIVE_VALIDATION.md`。

## 范围与源码

- R06/R21/R19：`src-tauri/src/data_safety.rs` 启用候选升级、完整原件备份和第二代恢复协议；恢复前检查侧文件主件及备件，运行态重载成功前保持维护状态。
- R08：`src-tauri/src/reminders.rs` 接入日期/精确时间提醒、持久去重、稍后处理和系统通知失败的托盘/主窗回退。
- R09/R10/R11/R14/R15/R18：`src-tauri/src/companion.rs` 接入统一浮窗、收集/语录、暂停/切换、休息计划和植物/纯计时；草稿保存后才关闭或退出。动作已提交而侧文件保存失败时发布真实状态并说明部分成功。
- R12：`src-tauri/src/tray.rs` 提供打开、速记、暂停/继续、模式、提醒和退出；继续目标优先所选暂停事项，再按真实时间选择最近暂停事项。
- `main.rs`、`native.rs`、能力清单与 Windows 依赖连接上述入口；`NativeCompanion.vue` 修复应用缩放后宿主尺寸及顶部布局裁切。原生纯计时与面板使用相同的前台事项选择顺序。

## 独立暂存候选检查

暂存源码导出到独立候选目录，依赖通过只读源码外的 node_modules 连接复用；未将本机数据、日志、工具链或生成文件加入提交。

| 实际检查 | 结果 | 本地日志 |
| --- | --- | --- |
| 核心/存储/应用测试 | 185 通过，4 默认忽略 | `artifacts/final-core-test.log` |
| 核心全目标严格 Clippy | 通过，`-D warnings` | `artifacts/final-core-clippy.log` |
| 原生单元测试 | 29 通过；包含侧文件损坏12组合拒写及7项休息回归 | `artifacts/final-native-test.log` |
| 原生全目标严格 Clippy | 通过，`-D warnings` | `artifacts/final-native-clippy.log` |
| 生产前端单元测试 | 88 通过 | `artifacts/final-frontend-test.log` |
| 前端类型检查和主窗/浮窗生产构建 | 通过 | `artifacts/final-frontend-build.log` |
| 前端格式检查 | 通过 | `artifacts/final-frontend-format.log` |
| 站点测试/构建 | 15 通过；构建通过 | `artifacts/final-site-{test,build}.log` |

最终核心测试、原生 release 构建身份与验收文件校验值补录于 `FINAL_ACCEPTANCE_MATRIX.md`。不把旧候选编译或浏览器 mock 当作新原生交互通过。

新增真实临时目录回归验证语录、模式/独立语录开关、休息设置与计划保存重开，以及非法设置/未来版本拒写保原件。原生实测发现并修复两项阻断：休息动作改用可信 `Service::interrupt`，保留 renderer 禁止系统计时命令；主窗展开只等待仍由运行态持有的浮窗完成保存，不被销毁后尚未移除的注册表条目拦截。另以投入片段起点绑定连续提醒，暂停后继续同一事项重新计算连续时长。系统请求关闭浮窗也先走草稿保存。

第一次独立原生检查因新候选未生成前端许可资源而失败；日志保留在 `artifacts/final-native-prerequisite-failure.log`。生成许可资源后已重新执行检查，不把这次前置失败计为业务测试失败或隐藏。

## 数据版本与回退条件

本检查点正式启用 generation2：activity3/session1、growth2、receipts3、marker1/minWriterGeneration2；收集/陪伴和提醒侧文件均为 version1。恢复日志2/finish守卫3；资源事务守卫3，内部协议1或2。第一代来源在独立候选校验和完整备份后升级；未知格式或读取失败停止写入。

batch-01 至 batch-10 的产品入口保持 generation1，不能用于读写本检查点升级后的数据。降级前必须退出所有实例，另存当前完整现场，再将校验过的第一代完整快照恢复到新隔离目录，交兼容旧程序使用。不得混搭单文件、删除守卫或降低版本号。Git 回退仅恢复代码，不恢复数据。外部资料文件内容不在 profile 快照中。

## 交互与限制

Release6 已在 Windows125% / 应用115% 下观察到修复后的完整输入区和保存行、两行草稿重启恢复、Enter 保存及主窗重新打开；使用生产 WebView 和隔离合成数据。普通 Win32 浮窗触发、托盘、真实 IME、系统通知、睡眠和完整多屏/DPI矩阵尚无全面实测证据。具体已观察及未完成场景以原生验证记录和最终矩阵为准。

最终release7已使用交付目录exe完成修复后的短复测：浮窗按钮展开主窗成功；一分钟连续投入提示后安排休息，精确60000ms计划落盘；到期后额外等待28秒仍暂停，累计22:17不变；人工继续保留原ID/currentWork并清除休息计划，新session progress为空；手动暂停后由实际原生悬停打开浮窗并正常退出。普通悬停入口已有观察；无焦点抢占、原生拖动/直接点击、托盘和完整屏幕矩阵仍未验证。stderr仅既有Chromium注销警告1412。日志及详细边界见COMPANION_NATIVE_VALIDATION.md。

最终还通过Windows PowerShell5.1验收脚本真实启动独立v3样例：原生界面编辑工作内容后暂停继续精确保留、历史成果不变；从全部事项重开原matter-a，默认资料写todo-open、“仅此事项”资料仅写原Matter，界面5份有效资料及来源标记与磁盘一致。无CompanionMode覆盖的正常悬停入口与电源退出通过。自动升级前12个v3源文件完整快照与固定样例原始字节/SHA256全部相同。证据见final-native-integration-smoke.json、final-acceptance-startup-backup.log及原生验证记录；其余完整矩阵仍如实保留。
