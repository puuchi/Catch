# R06：资料连续性后端阶段验证

2026-11-21。记录 R06 后端和与 R19 第二代保护的接入，不代表前端/原生交互、R21 或整个批次已最终验收。R06/R21 由本轮后续产品入口共同激活 generation2；此前 `checkpoint/batch-04` 只提供 opt-in helper，产品仍有第一代门禁。

## 实现

- 关联待办是共享源，查找包含活动列表与归档，排除已软删除待办；事项保留独立局部列表。有效资料按类型及标准化目标去重，局部有意修改优先，并返回真实 `owner`。首次开始关联事项不复制共享列表。
- 旧副本迁移只移除与待办同 ID、类型、目标和名称完全相同的条目，其他差异保留。活动文档的 `resourceLinksVersion:1` 扩展标记确保只迁移一次，后来新增的局部资料不会在重开时被误删。活动与回收站里的事项快照均参与迁移。
- generation2 中 `attach` 默认写关联待办；`attach-local` 明确仅事项。增改删按实际 owner 选择 revision：共享用 `todos.revision`，局部与 `detach-todo` 用 `tracking.revision`。归档共享源允许资料修改。前端应传显示条目的真实 owner，不把共享资料 ID 当作事项局部 ID。
- `detach-todo` 保留该事项当时有效引用再解除关联；待办软删除或从权威来源消失前，将所有关联活动及回收站快照的有效引用一次性保留再解除关联。共享项单独移除则即时反映到仍关联事项，不通过旧同副本复活。
- 待办/新资料列表维持 32 上限。解绑可保留共享 32 + 局部 32，generation2 事项允许最多 64 个保留引用；之后可移除、重新定位，超过新增上限时拒绝继续附加。不会截断资料；非法或超限候选在写入前失败。
- 不修改历史 sessions、成果或有效计时，不复制、移动或删除磁盘资料源文件。后端 opener 仍按已有 owner/资源 ID 解析目标。

代码：`crates/catch-core/src/resources.rs`、`crates/catch-app/src/resource_service.rs`、应用 `lib.rs` 路由、`crates/catch-storage/src/resources.rs`，以及 tracking/profile 的协作接入。

## 跨文件与旧版屏障

资料保留操作完整构造并校验活动、待办、归档、周期四文件候选。它使用 `catch-finish-pending.json` 的 version3 `resourcesTransaction` 守卫，内含固定四文件的原始 UTF-8 前后像和内部 version1。旧发布版启动最先读取此结束日志，因版本/结构不兼容而拒绝；不能依赖旧版忽略的新文件阻止其写入。

原生最初的 `backup::recover_generation2` 明确区分资源事务与 R19 `profileTransaction`；普通 Service/repository 打开也先恢复已知资源事务，再进入旧 finish 恢复。profile 仅对已验证的 `resourcesTransaction` 允许 v3，不宽泛接受未知日志。恢复先验证完整日志、所有前像、其他事务冲突及第二代屏障，再成套滚动提交；守卫最后移除。再次中断可重开继续，外部第三种内容、损坏候选、未知 v3 或冲突日志停止写入。

写入或删除发生 I/O 错误不报告成功，不发布部分内存状态；已开始不确定事务时阻止后续修改，要求重开恢复。每个文件的原始前像还保存在 `.bak`；完整升级/恢复仍依赖 R19 完整快照，单文件 `.bak` 不替代完整备份。

同时把 `catch-companion.json` 与 `catch-reminders.json` 登记为受管理文件：完整快照本已包含这些普通文件；恢复早期缺这些文件的快照时，现在会移除当前侧文件及其 `.bak`，避免把新速记/提醒状态混入旧业务现场。其他未知当前普通文件继续保留。

## 实际检查

本节来自本轮实际工具执行。未另存这些 R06 命令输出为日志文件，不提供不存在的日志路径；可复现测试保留在对应源码中。

| 命令/检查 | 实际结果与边界 |
| --- | --- |
| `cargo test -p catch-core --locked --test resource_links` | 4 passed：保守迁移/真实 owner、归档及标准化目标、首次开始不复制、64 全量保留及维护限制 |
| `cargo test -p catch-app --locked --test resource_continuity` | 最后执行 7 passed、1 ignored；ignored 为需要独立旧 exe 的测试，已另外运行 |
| `cargo test -p catch-storage --locked --test backup restore_preserves_unknown_current_files_but_removes_absent_managed_files_and_backups` | 1 passed，含 companion/reminders 及各自 `.bak` 的早期快照恢复 |
| `cargo test -p catch-core -p catch-storage -p catch-app --locked` | 中间整套执行 166 passed、0 failed、4 ignored；之后新增两项 64 保留测试已分别通过，不能把中间计数当最终集成计数 |
| 三个 crate 的 `cargo clippy --locked --all-targets -- -D warnings` | 最后屏障校验调整后再次通过；整批最终集成结果另记 |
| 本批修改 `git diff --check` | 通过 |

应用测试实际覆盖 A/B 事项共享增改删、仅事项、共享源归档后修改/打开、错误 owner revision 无写入、共享移除不复活、解绑、待办软/永久删除、回收站保留、64 引用落盘和重开、资料操作不改历史 sessions，以及每个读/写/删除 I/O 边界前后故障。故障后重开验证四文件为完整原状态或完整候选，没有混合状态；未知/损坏日志、外部编辑与多事务冲突验证原始字节不变。

真实进程终止测试使用临时磁盘目录，每个资源写入/删除边界令测试子进程立即退出 73，随后走原生相同的 `backup::recover_generation2` 起始分流，再打开 Service，验证关联已解除、完整资料已保留、守卫消失。没有把异常抛出或单元测试冒充实进程中断。

## 发布版 v3 实际拒写

已在确认无其他 Catch 进程、暂停原生预览时执行；只用临时 `CATCH_DATA_DIR`。使用与 R19b 正向对照相同的已发布 exe：`artifacts/compat-v3/released/catch-next.exe`，其提取/哈希依据见 `artifacts/compat-v3/released-artifacts.json`；R19b 已实际证明该 exe 能读取第一代样例并恢复 running 事项，详见 `BATCH_05_VALIDATION.md`。

```powershell
$env:CATCH_OLD_RELEASE_EXE='C:\code\Catch\artifacts\compat-v3\released\catch-next.exe'
cargo test -p catch-app --locked --test resource_continuity released_v3_refuses_every_resource_transaction_persist_boundary_with_diagnostic -- --ignored --nocapture
```

实际耗时 34.08 秒，1 passed。此样例有 6 个持久化边界，逐个启动旧 exe；每次均断言非零退出、捕获 stderr 包含“结束恢复日志无效”或“无法识别结束回执版本”，并比较旧 exe 运行前后 profile 全部普通文件的原始字节相等。退出 0 会失败，不能将单实例跳过启动当作拒绝。实际输出为 `released v3 refused all 6 resource persist boundaries with version diagnostics and unchanged raw profile bytes`。没有另存此次控制台输出文件。

这 6 个边界是本样例实际发生的写入/删除；不声称每种历史文件存在性组合都恰有相同数量。最终去守卫状态仍由完整第二代回执/成长/活动屏障阻止旧版写入。

## 升级、回退与待验收

版本沿用 R19 第二代：activity3/session1、growth2、receipts3、marker1/minWriterGeneration2；资料关联标记为 activity 扩展 `resourceLinksVersion:1`，资源事务使用上述已知 finish v3 协议。R06/R21 的不兼容产品语义需共同激活，不能把代码回退当作数据恢复。

升级前保留完整第一代原件快照。需要旧版时先退出所有实例，保留当前现场，再恢复兼容的完整第一代快照；不可手改 version、删除守卫或混用单个备份文件。资源事务中断用支持它的第二代程序恢复；遇外部修改/索引损坏必须保留现场，不能忽略失败继续写入。

尚待集成验收：前端真实 owner 和 revision 路由、资料不存在/重新定位的实际界面反馈、归档/回收站与全部恢复入口、原生 generation2 升级/备份/恢复 UI，以及 R21 上下文和其他并行模块整体回归。未测试真实用户数据，未推送、发布安装包或 Release。本文件不宣称 R06 的全部交互验收或整批最终通过。
