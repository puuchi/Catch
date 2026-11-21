# R19b：第二代格式兼容屏障

2026-11-21。本批为 R19 的数据格式升级前置工作，对应计划检查点 `checkpoint/batch-04`，只交付 core/storage/app 的兼容 helper 和测试，不包含 R06/R21 的业务字段和行为。helper 为 opt-in；该检查点产品原生入口仍使用第一代门禁和第一代业务格式，不自动启用 generation2。

## 实现与版本

保留第一代 API 和新建文档的默认版本，增加独立的 `profile::{preflight_generation2, prepare_generation2}` 与 `backup::{commit_generation2, recover_generation2}`。后续 R06/R21 连续性批次再由原生入口显式接入；本检查点不激活。

| 文件/协议 | 第一代 | 第二代 |
| --- | --- | --- |
| `activity-log.json` | 读 1/2，规范写 2 | 读 1/2/3；升级后写 3，`sessionVersion` 仍为 1 |
| `catch-growth.json` | 1 | 升级后 2 |
| `catch-finish-receipts.json` | 旧数组或 2 | 升级后 3；压缩和后续结束事务均保留 3 |
| `catch-profile-format.json` | version 1 / minWriterGeneration 1 | version 1 / minWriterGeneration 2 |
| `catch-restore-pending.json` | version 1 | version 2 |
| 升级中的 `catch-finish-pending.json` | 普通结束日志 1/2 | 临时守卫 version 3，含完整 `profileTransaction` 恢复索引 |
| 完整备份 manifest | version 1 | 仍为 1；元数据按来源记录 writerGeneration 1/2 |

待办、归档、周期、UI 现场及偏好未因本批改变业务格式。第二代活动/成长/回执必须与 marker 成套存在；缺失屏障、混合版本、未知未来版本均拒绝，不能把坏文件当作空数据。后续普通活动、成长、回执操作及重开不会把新版本降回旧版本。

旧发布版启动时先恢复结束事务，再打开回执、成长和其他仓库。因此仅添加旧版不认识的 marker 或新恢复日志不足以阻止旧版先写数据。本实现先生成并校验完整 before/after 暂存，再把完整恢复索引作为结束日志 v3 守卫写入正式目录。这是首次修改正式 profile 文件；其后发布自身 v2 恢复日志，再替换各文件。自身日志先移除，守卫最后移除；若回滚来源含原有结束日志，则最后原样还原该日志。只有守卫已发布而自身日志尚未发布时，也能从守卫独立恢复。

工作区另有待后续集成的原生改动：在恢复前先拒绝未知未来 marker，避免让恢复机制先动未来数据；候选恢复和偏好校验在脱离正式目录的内存副本进行；首次替换前创建完整原件备份；恢复入口接受 writerGeneration 1/2 的完整备份，将旧备份先校验升级到第二代候选，再成套提交；备份元数据取来源实际 generation。这些原生改动留在工作区，不属于本检查点交付或原生验收结果。

检查点主要代码：`crates/catch-app/src/profile.rs`、`crates/catch-storage/src/backup.rs`、`crates/catch-storage/src/finish/receipts.rs`、core/storage 的活动与成长版本校验。`src-tauri/src/data_safety.rs` 的第二代集成属于工作区后续批次。

保持产品第一代门禁是有意的阶段约束：如果先交付已经接纳第二代格式的原生检查点，再增加 R06/R21 的不兼容语义，该旧本地检查点可能误认兼容，需要再次提升代际。当前检查点原生门禁仍能直接拒绝后续完整第二代 profile；helper 接纳能力不能代替产品启用状态。

## 实际自动检查

| 检查 | 实际结果 | 日志/依据 |
| --- | --- | --- |
| `cargo test -p catch-core -p catch-storage -p catch-app --locked` | 149 passed、0 failed、3 ignored | `artifacts/batch05-core-test.log`，已观察到全部测试及 doc-test 结束 |
| 上述三个 crate 的 `cargo clippy --locked --all-targets -- -D warnings` | 通过 | `artifacts/batch05-core-clippy.log` |
| 工作区将来原生集成测试，不计入本检查点 | 21 passed、0 failed | `artifacts/batch05-native-test.log` |
| 工作区将来原生集成 Clippy，不计入本检查点 | 通过 | `artifacts/batch05-native-clippy.log` |
| 修改文件 `git diff --check` | 通过 | 本轮工具输出；没有另存日志文件 |

三个默认 ignored 项分别是手工性能样例、需要 Windows symlink 权限的测试，以及需显式指定已发布旧 exe 的测试。旧 exe 测试已另外实际执行，见下一节；默认套件中的 ignored 不能计为通过。Windows junction 拒绝测试实际通过。

测试覆盖：

- 空 profile 完整生成四个第二代屏障；来自 v3 的合成样例升级后逐项保留 ID、历史、有效用时、资料、待办、植物、偏好、草稿和未知普通文件，原始输入字节不变；二次准备字节幂等。
- 每个新屏障分别缺失或降为旧版本时拒绝；第一代 preflight 拒绝完整第二代数据；未来活动、成长、回执版本拒绝且保留原件/备份。
- 升级每个持久化边界错误注入及真实测试子进程退出后，恢复到完整候选；第一代恢复 API 在守卫有效期间拒绝且不写数据。
- 候选损坏则完整回滚，每个回滚边界再次中断后仍能继续；原件损坏、外部第三种内容、新文件、缺守卫及不匹配索引拒绝且不覆盖现场；原有结束日志字节可恢复。
- 新格式普通命令、成长观察、回执压缩/多次提交和重开不降版本。

工作区将来原生集成的单元测试另观察到：future marker 在任何恢复日志处理前阻止写入、启动失败保留全部原件、启动备份先于升级且重复启动幂等。这是后续集成的预验证，不计为本检查点已启用或已验收原生第二代行为。

## 实际发布版 v3 exe 验证

执行对象为从 GitHub v3.0.0 安装包提取的发布版 `artifacts/compat-v3/released/catch-next.exe`，不是本次源码重编译版本。安装包和 exe 校验信息见 `artifacts/compat-v3/released-artifacts.json`；exe SHA-256 为 `0c64b2ff32b8cbfac126007f050d489446328a36e179363e228c08717514bd92`。该元信息文件中的早期“尚未启动”安全记录仅描述提取时状态；本节记录其后实际启动的测试。

实际命令（PowerShell，工具链目录按本机现有隔离环境）：

```powershell
$env:CARGO_HOME='C:\code\Catch\artifacts\toolchains\cargo'
$env:RUSTUP_HOME='C:\code\Catch\artifacts\toolchains\rustup'
$env:PATH="$env:CARGO_HOME\bin;$env:PATH"
$env:CATCH_OLD_RELEASE_EXE='C:\code\Catch\artifacts\compat-v3\released\catch-next.exe'
cargo test -p catch-storage --locked --lib released_v3_refuses_every_generation2_boundary_without_changing_profile -- --ignored --nocapture
```

此命令已运行完成，耗时 61.92 秒，1 passed、0 failed。没有另存该次命令的日志文件；以下为本轮工具输出的观察记录，不是补造的日志产物。可复现的断言保留在 `crates/catch-storage/src/backup.rs` 同名 opt-in 测试中。

先确认没有其他 Catch 进程，并暂停其他隔离预览，避免单实例插件把启动请求转发给其他进程。正向对照使用每次新建的临时 `CATCH_DATA_DIR` 和 v3 合成 profile：同一旧 exe 保持运行，并实际把 `matter-running` 从 running 恢复为 paused。观察到读取和恢复后，仅对该测试启动的进程执行控制终止；这是测试控制终止，不是正常退出验收。

随后对升级提交回调中的 14 个 active/final 持久化边界逐次启动旧 exe。每次均断言：

- 进程在超时前非零退出；退出 0 明确判为失败，不能当作单实例跳过后的拒绝证据。
- 捕获的 stderr 包含“结束恢复日志无效”或“无法识别结束回执版本”，证明来自旧读取器实际格式拒绝，不能用运行环境崩溃代替。
- 启动前后 `read_profile` 所含全部普通 profile 文件的原始字节相等；自身恢复日志和暂存目录按该 API 契约不计入业务 profile 比较。

观察到测试输出：正向控制读取样例并暂停 running 事项；`released v3 refused 14 active/final boundaries with unchanged profile bytes`。全部断言通过。该矩阵覆盖守卫独存、守卫和自身日志同时存在、逐文件替换、自身日志已移除、最终守卫已移除的状态。测试全部使用临时合成数据，未读取或破坏正式 profile。

## 回退与恢复

本检查点产品仍使用第一代格式，回退不涉及本批自动生成的第二代产品数据。对于 helper 测试或后续启用第二代后生成的 profile，第一代检查点及发布版 v3 不能直接写入；Git 回退只恢复代码，不恢复数据。需要旧版时先退出 Catch，保留完整现状，再恢复兼容的、经校验的第一代完整原件快照，并使用相应兼容程序。不能混搭单个 `.bak` 或只降低 version/marker。后续第二代程序恢复第一代备份时会再次生成完整第二代候选，这不等于生成可供旧版直接使用的 profile。

若升级/恢复中断，使用支持第二代的程序完成 guarded recovery；不要删除守卫或日志。候选损坏且完整 before 可验证时回滚；原件损坏、第三方修改或索引冲突时停止并保留暂存与现场，不能覆盖后继续。自动备份轮换保护各格式代最早完整快照和手工/恢复前快照，单文件 `.bak` 不替代完整快照。

## 待补与限制

- 排除原生第二代集成的暂存区独立候选已完成原生测试：20 passed、0 failed（`artifacts/batch05-candidate-native-test.log`）；原生 release 构建通过（`artifacts/batch05-candidate-release-gen1.log`）。先前含工作区集成的 `batch05-candidate-release.log` 不作为本检查点构建证据。
- 原生 generation2 UI 的实际升级、备份信息、重开及恢复现场操作属于后续 R06/R21 连续性批次，尚未验收，本文件不报通过。
- 真实旧 exe 矩阵验证的是上述合成 v3 样例和升级边界；未覆盖所有历史用户数据、全部磁盘故障、所有业务事务组合或多程序恶意并发。第一代 checkpoint 的拒绝证据来自原 API/测试，未声称逐边界运行其独立旧 exe。
- v2 Electron 旧目录自动迁移、更早版本、R06/R21 数据语义、真实多屏/DPI 与真实中文输入法不属于本批验收。没有推送、发布安装包或 GitHub Release。
