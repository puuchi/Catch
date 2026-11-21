# 第二代业务引擎检查点

`checkpoint/batch-09` 将 R06/R21 的业务语义与 R08/R11/R14/R15/R18 的完整侧文件结构一起冻结。它只提交 core/storage/app 引擎、协议及测试；原生产品仍沿用上一检查点的generation1入口，前端启用与原生generation2激活另批验证。

R06共享资料、解绑保留与R21独立currentWork都依赖新代际：活动3、成长2、回执3、profile marker1/minWriterGeneration2。新companion/reminders侧文件各version1，坏读/未知版本停止，存在孤立备份时不创建空文件。第一代预校验拒绝第二代字段/侧文件/精确截止。升级支持本轮v3合成样例与当前第一代数据；不承诺v2跨目录自动迁移或覆盖安装。

## 实际验证

从暂存区导出的独立候选执行 `cargo test --workspace --locked`：183 passed、0 failed、4 ignored；`cargo clippy --workspace --all-targets --locked -- -D warnings`通过。日志为忽略目录的 `artifacts/batch10-candidate-{test,clippy}.log`。本批不修改原生入口，没有把工作区新原生release构建当作本检查点的交付。

4项默认忽略是性能、Windows symlink权限、已发布旧exe矩阵等需显式环境的测试。已实际单跑的旧exe证据见BATCH_05与BATCH_10；默认忽略不计为通过。

- R06：真实owner、归档共享、仅事项、精确旧副本一次迁移、软删除/解绑保留活动及垃圾箱引用；共享32+局部32可保留64、不截断。四文件资源事务每持久化边界前后故障和真实子进程退出恢复。发布版v3另实跑6边界拒写/字节不变，见BATCH_10。
- R21：独立工作内容、显式空、UTF16上限、普通恢复不写成果/不计暂停；按事项UI草稿优先迁移，消费匹配的旧session草稿，陌生草稿保留。原始完整快照保护迁移前字节。
- R11：同一事务生成Todo并记录原note.todoId，重复/并发不造替代Todo；投入状态与历史字节保持，不重开Service。长文不截断收集原文，通过sourceNoteId关联；五文件内部资源事务v2故障/子进程恢复测试通过。
- R08：日期与精确截止、持久去重、稍后与失效、睡眠合并通知候选、保存失败保留；只读预恢复门禁校验所有已存在侧文件与bak，合法升级守卫的混合边界交由完整事务验证。

## 读写与回退

此检查点产品仍读写generation1；引擎显式支持generation2及已知资源事务内部v1/v2。后续激活后，checkpoint/batch-08及更早产品不能直接读写第二代数据。代码回退不恢复数据：退出Catch、完整保护现状，再恢复经校验的整套第一代快照；不得删除守卫、混搭文件或手改version。完整备份包含收集/草稿/语录/休息及提醒侧文件，外部资料文件内容仍不在引用备份内。

原生升级/恢复、R06/R21实际界面、浮窗/托盘、系统通知、真实IME/DPI以及用户最终验收仍需后续批次。本检查点没有声明这些通过。
