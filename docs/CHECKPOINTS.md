# 本地检查点

执行方式更新：2026-11-21。用户授权当前功能分支本地提交与 `checkpoint/batch-XX` 标签；不推送、不合并、不发布。后续原型沿用现有视觉，由实现者自测后推进，最终统一用户验收。

每批提交前检查 diff，只提交源码、脱敏固定样例、必要工具和文档；日志、构建产物、工具链和个人数据留在忽略目录。Git 回退不恢复数据；任何业务格式变化须先通过 R19 保护。

| 检查点 | 需求 / 内容 | 验证与限制 | 数据版本 / 回退条件 |
| --- | --- | --- | --- |
| `checkpoint/batch-01` / `f46aa4b9cc689074498e68109b6dd7ddc76b654d` | 合并整理此前已验证但未提交的 R01/R02/R03/R04/R05；R19 仅安全设计；含需求基线、覆盖盘点与原型源文件 | 见 BATCH_01_VALIDATION、BATCH_02_VALIDATION；提交前重跑前端、演示、核心测试。多DPI、跨屏等缺口保留；不是R01–R05全部用户验收通过 | 活动日志读1/2、写2，sessionVersion1；周期/成长/UI版本1，回执旧数组读、写2；待办/归档无版本数组。仅偏好增加uiScale，未变更业务格式。退出程序后可回退源码；旧程序忽略uiScale并恢复其自身透明度行为，原样降级未实测。严禁混搭业务文件；需要数据回退时恢复整套兼容备份，R19功能尚待实施 |

每阶段后续记录提交全号、检查命令与结果、界面观察、限制和格式变化。提交内文档以本地标签定位本批，后续批次补全前批实际提交号，避免自引用提交号。

### checkpoint/batch-02 — R19 第一代完整备份与恢复

提交 `1b680efe15baf1e003b3d95324b6f9fee833086a`。核心135通过/2忽略、原生20、前端37、演示12通过；类型、格式、Clippy、演示和最终release构建通过。原生备份、恢复原窗口重载、导出15文件SHA256零失败及打开隔离目录已操作。范围、历史失败与未验证项见 BATCH_03_VALIDATION.md。

保留第一代业务格式；新增profile marker1/minWriterGeneration1、manifest1、恢复日志1。支持v3合成样例与当前基线候选升级，不承诺v2/覆盖安装。程序回退须先正常退出；数据回退须保护现目录并恢复整套兼容备份。后续第二代数据及未完成事务不能由本检查点读取，必须先使用兼容新版恢复完成或恢复第一代完整快照；Git回退不能完成这一工作。

### checkpoint/batch-03 — R22 / R23 / R26 / R27

提交 `a4ebd16350809a19757a3127b225996c08160b81`。暂存内容独立候选类型/41项测试/前端及原生release构建通过；浏览器分层Esc/焦点/草稿、原生Esc收起与重建历史详情已观察。真实IME、原生失败注入及全部失效入口组合未验收。详见 BATCH_04_VALIDATION.md。

业务格式仍为generation1，UI增加可选归档/回收站筛选字段，不改变记录含义。退出后可回退代码；数据回退需整套兼容备份。不能用本检查点读写后续generation2或未完成的新事务。

## 最终验收交付目标

R01–R27 分别列出实现、自动测试、界面验证和用户验收状态，提供隔离测试入口和可复现样例；用户暂未逐阶段体验不等于用户验收通过。保留已确认可用部分，反馈按需求编号局部修复。

### checkpoint/batch-04 — R19 第二代兼容前置

提交 `be390bf`。只增加 opt-in helper；产品原生仍为 generation1。核心149通过/3默认忽略、Clippy通过；独立暂存候选原生20通过及release构建通过。发布版v3 exe正向控制及14个升级边界拒写实测通过，详见BATCH_05_VALIDATION。

格式读写与回退条件见该验证记录：本检查点产品读写generation1；helper可生成generation2，必须四屏障成套。后续R06/R21合批启用。第一代产品拒绝generation2；回退代码不恢复数据，必须退出程序、保护现状并恢复整套兼容备份。

### checkpoint/batch-05 — R20 全部事项

提交 `dd17088`。独立暂存候选45项前端测试、类型/构建、原生release通过；生产Vue浏览器跨日期找回/原ID重开已观察，原生此入口尚未实测。详见BATCH_06_VALIDATION。产品generation1，UI新增可选列表现场字段；退出可回退代码，数据恢复须完整兼容备份。

## checkpoint/batch-06 — R13 基础统计

已实现，独立暂存候选48项前端测试、类型/生产构建通过；浏览器7/30天计算、窄窗150%滚动与定位实际观察通过。原生该入口、真实多DPI和用户验收待进行。数据generation1，UI仅可选统计现场字段；详见BATCH_07_VALIDATION.md。

## checkpoint/batch-07 — R07 / R24

批量选择/恢复/永久删除及普通删除短暂撤销已实现。独立候选前端59、站点15通过，类型/生产构建通过。浏览器批量/筛选清选/混合恢复/确认取消/只删除所选已观察；原生完整矩阵、周期待办永久删除及用户验收待进行。业务generation1；详见BATCH_08_VALIDATION.md。

## checkpoint/batch-08 — R17 / R23 / R25 / R26

当前范围本地搜索、原ID定位、Ctrl+F和Esc层级、可选UI搜索现场已实现。独立候选64项前端测试与类型/生产构建通过；浏览器查询复用、来源、历史/归档/回收定位已观察。R17收集箱搜索待接入；原生搜索重建、真实IME和用户验收待进行。业务generation1；详见BATCH_09_VALIDATION.md。

## checkpoint/batch-09 — 第二代业务引擎

R06/R21及提醒/收集/陪伴侧文件引擎已冻结，独立暂存候选183通过/4默认忽略，严格Clippy通过。产品原生仍generation1；后续同批启用generation2。业务兼容范围、回退和未验证项详见BATCH_12_CONTINUITY_CHECKPOINT.md；原生新版未算本检查点，用户验收待进行。

## checkpoint/batch-10 — 连续性/陪伴前端

生产Vue第二代分支与统一浮窗组件已接，独立候选88项前端、15项站点、类型/双入口构建/站点构建/格式通过。产品原生仍generation1，新功能由下一批激活并实测；用户验收待进行。字段与回退见BATCH_13_FRONTEND_CHECKPOINT.md，提醒Browser mock见BATCH_11。

## 检查点完整提交索引

`checkpoint/batch-11` 启用第二代原生产品入口；其验证、格式与回退条件见 BATCH_14_NATIVE_CHECKPOINT.md。核心185通过/4默认忽略，原生29、前端88、站点15通过；两套Rust严格Clippy与前端类型/格式通过。Windows实际操作与系统限制单列于 COMPANION_NATIVE_VALIDATION.md，用户验收待统一进行。数据从generation1完整备份后升级为generation2；回退必须退出程序并恢复整套旧版兼容数据，不能混搭 `.bak` 或只回退Git。

| 检查点 | 完整提交 | 产品数据门禁 |
| --- | --- | --- |
| `checkpoint/batch-01` | `f46aa4b9cc689074498e68109b6dd7ddc76b654d` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-02` | `1b680efe15baf1e003b3d95324b6f9fee833086a` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-03` | `a4ebd16350809a19757a3127b225996c08160b81` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-04` | `be390bf8536175da91a247e98a7643a065d545e4` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-05` | `dd17088c426e524c204ba1bbc100fef70be7db5e` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-06` | `81871dd8559d7fc84579e7c95ad895a1d11f9828` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-07` | `1179482c3e29df976a2abca404cfd245c3f90966` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-08` | `c63e9016d08e4ba80dd94e88f7eb35c73f720c3a` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-09` | `79a5727bba707d671bf8bc77640403302971feb6` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-10` | `228c97207e1ea994b095b7ec4dfd1d72e780d54c` | generation1；显式测试helper另见对应批次 |
| `checkpoint/batch-11` | `99a5f7f5ea797963ca2fa471aa52b3e0ad55dd15` | generation2；降级必须先恢复整套第一代兼容快照 |

## checkpoint/batch-12 — R01–R27验收交付记录

仅整理README、当前/历史覆盖说明、最终27行验收表、升级/恢复指南、Windows原生实测记录和隔离启动脚本。脚本支持新建合成profile及指定同一验收profile重开；已验证Windows PowerShell5.1兼容、拒绝非验收路径、已有实例时在创建数据前拒绝。验收表编号完整且本地文档链接检查通过，提交前diff检查通过。无需因文档变更重复编译未变更的产品源码。

本检查点仍读写generation2，不变更数据格式。exe与batch-11源码一致，核心185/原生29/前端88/站点15及release结果未混算；最终Windows休息/主窗展开复测通过，真实toast、托盘完整菜单、IME、跨屏/DPI、R06/R21完整原生矩阵等缺口仍保留。完整本批提交号由 `git rev-parse 'checkpoint/batch-12^{}'` 读取，同时写入本机交付目录 `artifacts/acceptance-build/manifest.json`，避免文档自引用提交号。

用户验收全部待统一进行。仅文档/脚本的程序回退可在退出后进行；若同时回退到第一代产品，必须另存当前现场并恢复整套第一代兼容快照，Git回退不能恢复数据。没有推送、合并、生成安装包或Release。
