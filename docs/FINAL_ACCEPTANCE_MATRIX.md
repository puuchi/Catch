# R01–R27 验收矩阵

更新：2026-11-21。记录本地候选实现与阶段验证，实际构建身份和最终汇总见文末。需求权威为 [CURRENT_REQUIREMENTS.md](CURRENT_REQUIREMENTS.md)。基线为 `main` / `0ba4f238472dc10bbbba7094289eda6f596e9c01`，实施分支 `feat/requirements-baseline-audit`。

## 阅读口径

- “已实现”只说明当前源码有对应路径，不表示该行全部场景已验收。
- 自动测试、浏览器界面观察、Windows 原生观察分别记录；mock 界面不证明原生存储或系统通知。
- 历史批次结果只证明该批候选，不等于最终集成候选重复通过。最终构建、哈希与全量计数单独记录。
- 用户验收全部待统一进行；本轮原型确认不等于最终产品验收。
- DPI、多屏、真实 IME 或系统通知未实测属于验证缺口，不据此将已有实现写成“未实现”。R16 是范围排除约束。

## 逐项覆盖

| 编号 / 需求 | 实现情况 | 已执行自动验证 | 已观察界面及剩余验证 | 用户验收 |
| --- | --- | --- | --- | --- |
| R01 主面板固定不透明 | 已实现。新旧偏好归零、主面板实色；植物外围透明独立保留 | 偏好读取/保存、坏 JSON/写失败原件保护通过；[B01](BATCH_01_VALIDATION.md) | B01 原生观察旧透明度 100→0、重启一致与置顶入口；植物透明边缘未作完整观察 | 待统一 |
| R02 字号/缩放/窗口适配 | 已实现。100/115/130/150%，默认 115%，最小尺寸、换行和弹层坐标随应用缩放/DPI处理，窗口变大不直接放大文字 | `ui-scale`/偏好/原生尺寸测试通过；[B02](BATCH_02_VALIDATION.md) | B02 生产组件窄窗/150%、Windows DPR1.25、150%保存重启已观察；1080p/2K/4K、系统100/150/200%、跨屏未完成矩阵 | 待统一 |
| R03 网页地址校验 | 已实现。先地址后默认名，仅 http/https，错误贴近字段，失败保留输入 | Rust/TS共用27组样例、资料校验测试通过；[B01](BATCH_01_VALIDATION.md) | 浏览器 mock 三入口非法协议/缺主机/合法空名等已操作；所有原生入口和真实写失败矩阵未补齐 | 待统一 |
| R04 新建待办资料布局 | 已实现。数量稳定、工具栏换行、长名受控显示、解除按钮保宽，保留原视觉 | 类型、构建及UI契约通过；[B02](BATCH_02_VALIDATION.md) | 12资料/长中英文/备注/窄窗150%压力和12→11解除已观察；原生125%DPI、150%重启保留资料已观察；完整多屏矩阵未测 | 待统一 |
| R05 重复规则异常输入 | 已实现。失焦/提交双校验、原文草稿、范围1–3650及1–31；不静默钳制 | 数字异常/三入口/月底规则、持久草稿测试通过；[B01](BATCH_01_VALIDATION.md) | 浏览器新建/转换/编辑均已观察；原生-1.5错误、进程重启草稿恢复、改2创建已观察；其余原生输入组合未测 | 待统一 |
| R06 资料关联连续性 | 已实现第二代路径。默认待办共享、仅此事项、真实owner、去重、归档共享、解除/删除保留引用与重新定位 | core `resource_links`、app `resource_continuity`、逐I/O故障/实进程中断/旧v3拒写通过；前端 `resource-links` 回归通过；[B10](BATCH_10_DATA_VALIDATION.md) | 最终PS5脚本启动的生产原生界面已重开原matter-a；默认新增写原todo-open、仅此事项新增只写原Matter，5份有效资料/来源标记已观察并核对磁盘。编辑/移除、归档/解绑/回收、缺文件/重新定位完整矩阵待测 | 待统一 |
| R07 时间轴/回收站批量操作 | 已实现。显式选择、Shift、当前范围全选、跨日ID去重、混合恢复/永久删除、部分失败反馈 | `batch`/`batch-components`及站点批量测试通过；[B08](BATCH_08_VALIDATION.md) | 浏览器 mock 连选/全选/筛选清选、混合恢复、确认取消、只删除所选已观察；周期待办永久删除及全原生矩阵待测 | 待统一 |
| R08 截止提醒 | 已实现第二代路径。日期/精确时间、Windows toast、持久去重、合并、稍后、失效判断、统一托盘回退 | 引擎6项、deadline/profile15项定向、Reminders组件2项、native21项及严格Clippy通过；[B11](BATCH_11_REMINDERS_VALIDATION.md) | **浏览器内存mock**已观察输入校验/本地显示/回退/08:45草稿/稍后/打开原待办/完成撤销；真实toast、权限、收起、睡眠和重启待原生实测 | 待统一 |
| R09 浮窗切换 | 已实现统一 `CompactCompanion` 与原生桥接。显式切换入口、最多3条可见、滚动、原ID切换；原生本体仍可开主窗 | `companion`基础交互/时间测试与native编译通过；统一组件演示存在；前端独立候选88项通过 | release6 实际悬停已开面板，继续原ID及暂停已观察；多/无任务、切换其他事项、重复点击、滚轮不切换和拖动待测 | 待统一 |
| R10 浮窗状态/用时 | 已实现。本次/累计、两行标题、运行/暂停/休息文字、无任务空态与边缘布局 | 长时长格式及计时基础测试通过；统一组件/native编译通过 | release6 实际悬停两次打开并显示状态/时间，Windows125%+应用115%面板完整已复验；不抢焦点、长名/长时长、四角和无任务待测 | 待统一 |
| R11 快速收集/回顾 | 已实现。主窗入口、统一浮窗速记、草稿、原文记录、编辑/删除/恢复/转原Todo、去向标识与原ID重试 | `companion-state`、`companion-panel`异步输入及丢回复回归通过；companion存储/转换/故障测试随独立第二代候选183项通过 | release5/6 生产WebView中文多行输入、退出保存、重启精确恢复、Enter保存一条且清稿已观察；release5裁切失败已由release6复验修复。连续收集、外点/失败及真实中文IME未完整验证 | 待统一 |
| R12 系统托盘/退出 | 已实现托盘、动态暂停/继续目标、选择暂停优先再最近暂停、速记、退出保存及确认；主窗仅在托盘已注册时隐藏右下退出；托盘失败保留入口并提示 | native编译/原退出安全测试通过；目标与菜单最新状态仍需原生观察 | 原生托盘操作、休息目标、保存失败阻止退出待实测；Windows是否放入折叠区由系统控制 | 待统一 |
| R13 基础统计 | 已实现。周期有效投入、自然日日均、每日/事项分布、原详情定位和今天未结束提示 | `statistics`3项、跨日/修正/删除恢复回归通过；[B07](BATCH_07_VALIDATION.md) | 浏览器 mock 7/30天对账、360×560/150%滚动和原详情定位已观察；原生该入口待补矩阵 | 待统一 |
| R14 自定义语录 | 已实现。增改删/启停/总开关、空内容不塞内置语录、统一浮窗次级展示与主动换句 | 语录同ID重试和保存期间新输入保护组件回归通过；真实临时目录语录增改删/启停及独立模式开关逐步保存重开通过 | release6 同面板查看/换句已观察；编辑持久重建、与速记/切换的全部冲突场景待测 | 待统一 |
| R15 定时休息 | 已实现。连续投入提醒、手动休息、持久单计划、结束提示/人工继续、状态变更取消旧计划；未提供自动继续 | 原生7项定向回归通过：真实Service休息入口、renderer保护、到点仅通知/去重、失效取消、旧事件拒绝、新连续片段重算；FileDisk重开及暂停时间排除通过 | 最终release7 一分钟投入提醒→休息落盘→逾期28秒仍暂停且用时不增→人工继续原ID/清计划/保留上下文已实际通过；托盘、重复安排、睡眠/锁屏及休息期间重启仍待测 | 待统一 |
| R16 子任务排除 | 已遵守。本轮未引入子任务、一级步骤、父子状态、计划内外分析；既有投入“下一步”不是子任务 | 范围及diff审查；无需新增业务测试证明一个不存在的功能 | 不进入产品功能验收；保持排除约束 | 待统一核对范围 |
| R17 本地搜索 | 已实现。待办/备注/归档/事项名/历史进展及收集记录；来源标识、原ID定位，回收范围显式 | `search`范围/同名/跨日/归档/回收与新增收集记录搜索测试通过；[B09](BATCH_09_VALIDATION.md) | B09浏览器 mock 已观察主列表及历史定位；收集箱搜索当前已接，原生新增收集范围与删除恢复待测 | 待统一 |
| R18 植物保留/简化 | 已实现植物/纯计时变体；纯计时隐藏植物与成长展示，语录独立开关，不阻断核心计时 | 时间格式及基础前端回归通过；第二代独立候选183项和侧文件变体持久化测试通过 | 当前原生纯计时下开主窗/速记/切换/状态/退出能力对等待实测；不扩养成奖励 | 待统一 |
| R19 升级/备份/恢复 | 已实现v3支持范围内自动完整备份、第二代屏障、失败恢复、导出/恢复/目录入口、受管侧文件保护；不承诺所有历史版本或安装器覆盖链 | [B03](BATCH_03_VALIDATION.md)/[B05](BATCH_05_VALIDATION.md)/[B10](BATCH_10_DATA_VALIDATION.md)：v3脱敏样例、幂等、故障、进程终止、真实旧v3 14+6边界拒写均有证据；最新侧文件恢复前门禁单测及原生12组合定向通过 | B03原生备份/导出15文件哈希/同窗恢复已观察；最终exe经验收脚本启动后，12个v3源文件自动快照与原样例逐字节/SHA256一致、随后升级gen2已验证。当前gen2整套恢复UI仍待测；覆盖安装、v2、真实磁盘满/断电未验证 | 待统一 |
| R20 全部事项/重新开始 | 已实现。正在做内稳定入口、筛选/实际投入排序/名称搜索、原ID继续/重开，独立于关联待办完成状态 | `all-matters`4项及core跟踪模型回归通过；[B06](BATCH_06_VALIDATION.md) | 浏览器 mock 360×560/150%跨日找回/原ID重开且总数不增已观察；最终gen2原生从全部事项重开原matter-a并操作共享/局部资料已观察；全部筛选与缩放组合待测 | 待统一 |
| R21 暂停恢复工作上下文 | 已实现第二代 `currentWork` 与历史progress分离；草稿优先/显式清空、A/B隔离、恢复/重开、下一步只记明确成果，计时不含暂停 | core `current_work`5项、profile迁移、前端Current8项/session回归通过；支持每入口共用原生权威命令 | 最终PS5原生界面实际编辑工作内容→继续/暂停/继续，UI与currentWork精确一致，旧成果不变/新progress为空；浮窗及休息恢复也已观察。编辑后A/B切换、跨日及全部入口仍待测 | 待统一 |
| R22 Esc分层收起 | 已实现统一捕获/层级、IME保护、自动重复过滤、忙碌防重入、保存失败保窗与草稿 | `keyboard`、草稿/窗口session测试通过；[B04](BATCH_04_VALIDATION.md) | 浏览器嵌套日历/长按/菜单/草稿已观察；原生设置→收起→重建已观察；新增浮窗、真实IME与原生失败注入待测 | 待统一 |
| R23 恢复主窗现场 | 已实现页面/滚动/筛选/选择/编辑草稿；隐藏列表不覆写滚动值，危险确认和失效批选不恢复 | UI session、搜索/全部事项/收集编辑字段及相关前端回归通过；[B04](BATCH_04_VALIDATION.md)/[B09](BATCH_09_VALIDATION.md) | 原生旧批matter-a历史详情generation1→2保留、最终release7浮窗按钮正常重开主窗已观察；当前gen2全部事项/收集/搜索滚动及期间对象变化待测 | 待统一 |
| R24 普通删除撤销 | 已实现12秒可延长提示、单/批精确成功ID、连续删除与失败重试；永久删除不提供撤销 | `undo`/批量组件/恢复冲突测试通过；[B08](BATCH_08_VALIDATION.md) | 浏览器 mock 单/批删除、撤销、混合恢复与确认取消已观察；全部原生/超时/保存失败组合待补 | 待统一 |
| R25 Ctrl+F当前列表搜索 | 主列表/全部事项已实现，重复聚焦、选中文字、Esc分层和弹窗保护；收集面板已接局部Ctrl+F和查询Esc层级 | `keyboard`/`search`测试通过；[B09](BATCH_09_VALIDATION.md) | 浏览器 mock 主列表重复查询/历史定位/弹窗保护已观察；收集面板新增局部快捷键、真实IME及原生重建待测 | 待统一 |
| R26 操作提示快捷键 | 已实现共享tooltip、真实Esc/Ctrl+F键位与焦点提示；无虚构全局快捷键 | `ui-contracts`、键盘行为测试通过；[B04](BATCH_04_VALIDATION.md)/[B09](BATCH_09_VALIDATION.md) | 浏览器部分鼠标/焦点提示已观察；新浮窗提示与大字号/长提示全部组合待测 | 待统一 |
| R27 弹窗关闭回焦 | 已实现统一capture/afterClose、可用入口/局部fallback、嵌套约束及不滚动恢复 | `keyboard`焦点策略及界面契约回归通过；[B04](BATCH_04_VALIDATION.md) | 浏览器嵌套日期/菜单编辑取消/备份/资料选择器回焦已观察；提醒打开原待办焦点已观察；源条目删除、重建与新增原生浮窗全部组合待测 | 待统一 |

## 实质收尾与验证边界

原生交互、真实系统通知/睡眠、真实输入法与多屏DPI等缺口以本表和最终运行记录为准。源码收尾已补托盘可用性门禁/失败退出入口和收集局部Ctrl+F；最终用户验收仍待进行。

## 可复现入口

### 原生隔离验收

使用本轮可运行验收版本，或先按README/现有工具链完成构建，再运行：

```powershell
powershell -ExecutionPolicy Bypass -File tools/acceptance.ps1 -SeedOnly
powershell -ExecutionPolicy Bypass -File tools/acceptance.ps1
```

脚本每次新建 `artifacts/acceptance/<随机ID>/profile`，复制 `crates/catch-app/tests/fixtures/v3-profile/profile` 脱敏样例。无 `-SeedOnly` 时通过 `CATCH_DATA_DIR` 启动 `artifacts/tauri-next-target/release/catch-next.exe`，不会使用正式用户目录。单实例测试前必须确认旧测试进程已正常退出，否则启动可能被转发，不能把单实例跳过启动当作拒写或新候选启动证据。原生构建与测试入口为 `tools/desktop.ps1`，构建可执行文件不等于打包安装器。

### 浏览器生产组件/统一浮窗

```powershell
npm run build:site
node site/tools/serve.cjs
```

以下示例端口4173只在未占用时使用；如果服务自动递增端口，以终端实际打印的地址为准，避免连接仍在运行的旧候选。

- 真实组件尺寸/缩放harness：[desktop-demo/acceptance.html](http://127.0.0.1:4173/desktop-demo/acceptance.html)。窗口480×640、360×560、900×720与应用缩放100/115/130/150；浏览器缩放和Windows DPI需分别记录。
- 普通生产组件：[desktop-demo/index.html](http://127.0.0.1:4173/desktop-demo/index.html)，演示宿主使用mock、业务为第一代。
- R08第二代界面mock：[index.html?scenario=reminders](http://127.0.0.1:4173/desktop-demo/index.html?scenario=reminders)。仅用于提醒界面；内存stub不发送系统通知，不证明磁盘持久化、真实重启或睡眠。
- 统一浮窗原型：[desktop-demo/companion.html](http://127.0.0.1:4173/desktop-demo/companion.html)。生产组件及原型说明位于 `frontend/src/prototypes/COMPANION.md`；原型操作不代替Windows浮窗焦点/屏幕边缘实机验证。
- 旧字号/资料原型 `docs/prototypes/readability-layout.html` 已复用真实组件；两侧都加载当前生产样式，不能据此声称已冻结修复前后差异。B02独立实际压力观察仍是有效证据。

### 自动检查

根工作区运行 `cargo test -p catch-core -p catch-storage -p catch-app --locked`；原生运行 `cargo test --manifest-path src-tauri/Cargo.toml --locked`。前端在 `frontend` 目录运行 `npm test`、`npm run check`、`npm run build`；站点根目录运行 `npm test`。首次独立原生候选因未生成前端许可资源而构建失败，生成后重跑通过（记录在最终运行汇总）；新检出请先运行 `npm --prefix frontend run build` 再执行原生检查。真实旧exe矩阵是opt-in测试，需参考B05/B10设置 `CATCH_OLD_RELEASE_EXE` 后单独执行，默认ignored不算已运行。

## 升级范围与降级边界

| 来源/动作 | 当前边界与证据 |
| --- | --- |
| 已发布v3.0.0 | 支持范围以tag `333966509bc6edb8a8f17df53a728aa271240395` 的脱敏资料和真实发布exe验证为依据；正式目录保持 `%APPDATA%\io.github.puuchi.catch.next`。B03/B05/B10分别记录样例延续、自动保护与拒写证据，不承诺所有未知损坏组合 |
| 执行基线 | 同目录/已有格式的补充兼容来源，不当作另一个已发布版本 |
| v2.0.0 Electron | `%APPDATA%\float-todo` 跨目录自动迁移未实现/未验收，不承诺直接延续；不对原v2目录做破坏性转换，不将v3空目录当作v2数据已迁移 |
| 更早版/未知未来格式 | 不承诺兼容；保留原件、停止写入，不把读取失败当作空数据 |
| 覆盖安装 | 保持identifier/目录的代码路径已检查；**未运行Windows安装器覆盖安装流程**，未发布安装器或Release |
| 第二代格式 | activity3/session1、growth2、receipts3、marker1/minWriterGeneration2；companion/reminders侧文件version1。profile恢复日志2、finish守卫3；不能只改marker降级 |
| 降级 | 退出全部实例，保护当前整套现场，再恢复旧程序兼容的完整第一代备份；不能混搭单文件 `.bak`、删除守卫或降低version。Git回退只恢复代码 |
| 资料备份 | 备份包含引用和设置，未托管/复制本机源文件或网页内容；移动后的源文件需要明确重新定位 |

最终原生候选实测与构建身份见下方运行汇总及COMPANION_NATIVE_VALIDATION.md。当前文档不表示用户已接受、允许发布或允许推送。

## 最终候选运行汇总

生产代码为 `99a5f7f5ea797963ca2fa471aa52b3e0ad55dd15` / `checkpoint/batch-11`；交付文档/隔离启动工具对应 `checkpoint/batch-12`。完整提交索引见 CHECKPOINTS.md，交付目录内 `manifest.json` 记录实际提交、构建来源树和文件校验值。构建来自独立导出的暂存候选；未使用正式用户数据。

| 实际检查 | 结果 | 本地日志 |
| --- | --- | --- |
| 核心/存储/应用全套测试 | 185通过、0失败、4默认忽略 | `artifacts/final-core-test.log` |
| 核心全目标严格Clippy | 通过 | `artifacts/final-core-clippy.log` |
| 原生全套测试 | 29通过、0失败、0忽略 | `artifacts/final-native-test.log` |
| 原生全目标严格Clippy | 通过 | `artifacts/final-native-clippy.log` |
| 生产前端测试 | 88通过、0失败 | `artifacts/final-frontend-test.log` |
| 前端类型/主窗与浮窗生产构建/格式 | 通过 | `artifacts/final-frontend-{build,format}.log` |
| 站点测试/构建 | 15通过、0失败；构建通过 | `artifacts/final-site-{test,build}.log` |
| Windows release构建（不打安装包） | 通过 | `artifacts/final-native-release.log` |
| 最终exe生产原生联通 | PS5脚本真实隔离启动；R06共享/局部新增与R21编辑暂停继续通过；正常退出 | `artifacts/final-native-integration-smoke.json` / COMPANION_NATIVE_VALIDATION.md |
| 最终exe自动升级前完整备份 | 12个v3源文件与固定样例原始字节/大小/SHA256全部相同，随后marker为generation2 | `artifacts/final-acceptance-startup-backup.log` |
| 隔离验收脚本 | Windows PowerShell5.1新建/复用、拒绝外部目录、已有实例拒绝且不建数据通过；最终exe由脚本真实启动并观察到隔离主窗 | 工具结果、final-acceptance-guard.log及原生验证记录 |

4项默认忽略为性能样本、2项需显式旧exe的测试，以及因Windows符号链接权限/Developer Mode（OS1314）受限的用例；默认整套通过不表示它们执行过。旧发布exe的14+6边界拒写已有单独实际运行记录，见B05/B10，不与最终默认计数混算。第一次原生独立候选缺少生成的前端许可资源，已保留前置失败日志、补生成后重跑；最终表为重跑结果。

验收可执行文件：`artifacts/acceptance-build/catch-next.exe`，5,557,760字节；SHA256 `268fdad9bf89da45656be2c9cbfbc2b293ec6cef5ee9e3a48d7b6121611de324`。附带LICENSE、THIRD_PARTY_NOTICES和licenses目录；WebView界面随exe内嵌，运行要求Windows WebView2环境。最终release7已在本机实际复测打开主窗、一分钟休息与人工继续并正常退出；具体证据见COMPANION_NATIVE_VALIDATION.md。

```powershell
./tools/acceptance.ps1 -ExecutablePath ./artifacts/acceptance-build/catch-next.exe
# 退出后继续同一隔离现场，用脚本实际打印的目录替换占位符
./tools/acceptance.ps1 -ExecutablePath ./artifacts/acceptance-build/catch-next.exe -ProfilePath './artifacts/acceptance/<GUID>/profile'
```

真实系统toast及权限、睡眠/锁屏、托盘完整菜单、真实IME、跨屏及全部DPI组合尚未完成实机验证；R06/R21原生基础联通已验证，资料解绑/重新定位、编辑后A/B切换等完整矩阵仍未覆盖。v2跨目录自动迁移未实现、安装器覆盖安装未运行。用户验收全部待统一；这些边界不会因测试总数通过而改为通过。
