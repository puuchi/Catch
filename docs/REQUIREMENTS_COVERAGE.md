# R01–R27 源码覆盖盘点

盘点日期：2026-11-20（Asia/Shanghai）。基线：`main` / `0ba4f238472dc10bbbba7094289eda6f596e9c01`；实施分支 `feat/requirements-baseline-audit`。

依据为 [CURRENT_REQUIREMENTS.md](CURRENT_REQUIREMENTS.md)。这是对实际源码的检查，不将需求描述、历史评审或测试文件存在当作功能已验收。实际执行结果另见 [BASELINE_VALIDATION.md](BASELINE_VALIDATION.md)，依赖和批次见 [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md)。未修改条目的路径行号指执行基线；首批更新条目以文件及函数名定位当前实现。

## 标记口径

- 已满足：完整需求有实现及相应验收证据；R16是范围排除约束，单独处理。
- 部分满足：有可复用实现，但仍有确定缺口；不表示整条通过。
- 未满足：关键能力缺失或现有行为与要求冲突。
- 需进一步验证：尚无足够证据判定实现或行为；不视为通过。已明确有缺口的条目仍标部分/未满足，并另记验证缺口。

初始盘点汇总：17条部分满足、9条未满足、1条已满足（R16范围约束）。首批实现后当前为18条部分满足、8条未满足、1条已满足（R16范围约束）。R01由未满足更新为部分满足；R03/R05已有本批实现，但最终桌面交互验证仍在补齐，暂不标整条已满足。R16不进入实施待办。

## 首批实现与验证更新

- R01：默认、加载、保存及前端接收偏好均强制透明度0，启动原子持久化旧值；坏JSON和注入写失败保留原件。移除透明度滑块，窗口设置复用置顶功能，两入口共享状态、保存失败回滚，保存失败不继续收起。未改植物原生透明绘制。
- R03：Rust/TypeScript统一网址输入规则和验收样例，先校验地址再生成可选名称；新建草稿、已有待办、事项资料统一使用，字段附近反馈并保留错误输入。保留既有持久化资料读取兼容规则，不因本次输入校验收紧而拒读旧资料。
- R05：新建草稿、转换、规则编辑统一校验；失焦/提交反馈，保存原始错误文本，禁止异常成为有效规则；1–3650天、1–31日与月底规则不变。补充窗口草稿交接测试。
- 实际自动化：核心Rust工作区112通过、0失败、1项原有性能样本忽略；前端34通过、演示12通过、独立Tauri15通过；类型/格式/两个Rust工作区Clippy通过；本地release可执行文件构建成功。测试日志见 `artifacts/batch1-rust-final.log`、`artifacts/batch1-tauri-final.log`，构建见 `artifacts/batch1-release-final.log`。未打包安装器、推送或发布。
- 实际界面及桌面重启证据见 [BATCH_01_VALIDATION.md](BATCH_01_VALIDATION.md)：演示三类资料/重复入口已操作；原生旧偏好归零、置顶两入口、重复非法文本持久化/中断恢复/纠正创建已观察。原生植物浮窗未被工具枚举，保存失败界面、多DPI/跨屏和全部桌面输入矩阵未通过验收。R19仅方案；R02/R04已正式接入，第二批验证见 [BATCH_02_VALIDATION.md](BATCH_02_VALIDATION.md)，状态仍为部分满足。

## 覆盖表

| 编号 / 内容 | 当前状态 | 代码依据、可复用能力与确定缺口 | 验证缺口 / 对应检查 |
| --- | --- | --- | --- |
| R01 固定不透明 | 部分满足（实现及自动化已完成，桌面验收待补） | 基线默认45且可调整；本批 `src-tauri/src/preferences.rs` 的load/save及main的Preferences强制0并持久化；`frontend/src/base.css`实色背景、store默认/boot固定0；Settings移除滑块，保留窗口置顶 | 新旧偏好落盘、其他偏好保留、坏JSON/写失败保护和两入口回滚自动化通过；主面板不透底、重启及植物透明的最终桌面观察待补，不能据单测宣称视觉通过 |
| R02 字号/缩放/适配 | 部分满足（实现完成，完整DPI矩阵未验收） | `ui-scale.ts`、store、Settings和App增加100/115/130/150档位，默认115，保存成功后应用；Tauri偏好兼容与按DPI/应用比例限制最小尺寸；弹层坐标和视口统一换算，移除窄窗8px缩字 | 前端37/Tauri18通过；生产组件432×634、150%弹层及原生Windows125%DPI、保存150%后重启恢复已观察；多屏/其他DPI/收起重建及真实写失败界面未验证，见BATCH_02_VALIDATION |
| R03 网址校验 | 部分满足（实现及自动化已完成，桌面验收待补） | 基线名称错误可能先于地址错误；本批 `frontend/src/resource-validation.ts`、ResourceDialog及 `crates/catch-core/src/resources.rs` 统一地址→格式/协议→默认名→名称；仅http/https，错误定位地址，失败保留输入 | `frontend/test/fixtures/resource-validation.json`供Rust/TS共享，空地址/12345/缺主机/非法协议/合法地址/可选名及错误优先级测试通过；三类资料入口的最终桌面操作矩阵待补 |
| R04 新待办资料布局 | 部分满足（实现完成，完整环境矩阵未验收） | Todos.vue/style.css稳定数量角标、原工具栏换行、长名称换行、解除按钮保宽；名称与路径提示，明确解除关联不删除原资料 | 合成12资料/长中英文/备注/150%压力样例和解除12→11已操作；原生125%DPI启动和150%重启保留12资料已观察；完整多屏DPI组合、tooltip几何未实测，见BATCH_02_VALIDATION |
| R05 重复异常输入 | 部分满足（实现及自动化已完成，桌面验收待补） | 基线草稿可绕过有效规则校验；本批 `frontend/src/recurrence-validation.ts`、RepeatDialog及Todos统一失焦/提交校验；`models.ts`保存rawNumber文本，不静默钳制、不污染有效schedule | 原始异常矩阵、三种编辑模式草稿、旧草稿兼容、每周/每天边界及Rust重复规则测试通过；`crates/catch-app/tests/view_session.rs`覆盖错误文本交接；最终桌面三入口/失焦/提交/关闭重建矩阵待补 |
| R06 资料关联 | 部分满足 | `crates/catch-app/src/lib.rs:307`开始事项，`:321`复制待办resources；`:228`资料按owner独立操作。`frontend/src/components/Current.vue:317`只显示事项快照；未共享、合并来源或默认归待办；已有快照可保留删除待办后的引用 | `crates/catch-app/tests/service.rs:391`明确测试旧独立快照，需随新语义调整；补共享增改删、仅此事项、解除/删除保留、去重和跨日/重开；变更前先R19 |
| R07 批量操作 | 未满足 | `frontend/src/components/Timeline.vue:123`、`frontend/src/components/Trash.vue`已有单条删除恢复可复用；批量能力缺失，包括显式选择、Shift连选、全选筛选、范围计数和部分失败结果 | 需按session ID跨日去重、筛选改变、混合类型、部分失效/保存失败、批量恢复和永久删除确认；现有单条测试不能覆盖批量 |
| R08 截止提醒 | 未满足 | `frontend/src/components/DatePicker.vue`已有日期型截止编辑；宿主 `src-tauri/src/main.rs:720`循环处理计时/周期等，未见截止通知调度、稍后提醒、去重/取消。日期字段不等于精确时间提醒 | 需日期/时间模型方案、系统通知权限/收起/重启/睡眠恢复/改截止测试；未运行 |
| R09 浮窗切换 | 部分满足 | `src-tauri/src/native.rs:614`菜单仅打开Catch/退出（`:624`）；已有点击展开、拖动基础，无任务切换面板；`frontend/src/display.ts`后台排序可复用 | 先统一原型，再验最多3条/滚动不切换/空态/重复点不重复投入/拖动与速记不冲突；未运行 |
| R10 浮窗状态用时 | 部分满足 | `src-tauri/src/main.rs:532`presentation仅植物/阶段/状态；`src-tauri/src/native.rs:826`绘制、`:844`状态窗名、`:903`状态颜色，但没有悬停事项标题、本次/累计时长与明确暂停文字的完整呈现 | 需与R09/R11/R14统一原型，长名/长时长/暂停/无任务/四角和不抢焦点实操；未运行 |
| R11 快速收集回顾 | 未满足 | `frontend/src/App.vue:291`底部入口为外观、回收、归档，没有收集入口；`frontend/src/store.ts`无收集箱实体/持久草稿，原生浮窗无速记输入路径 | 缺主窗口/浮窗收集、IME与Enter、外点/Esc草稿、保存失败、编辑删除/转待办去向等全链路 |
| R12 托盘退出 | 部分满足 | `src-tauri/Cargo.toml`启用tray-icon依赖但宿主未建立托盘；`frontend/src/App.vue:327`仍有退出按钮；宿主已有保存后退出、失败阻止退出基础；浮窗右键有退出 | 需真实托盘菜单和权威恢复目标、休息取消/恢复、保存失败/计时确认；依赖已启用不表示托盘已实现 |
| R13 基础统计 | 部分满足 | `crates/catch-core/src/growth.rs:83`已有按日有效投入；`frontend/src/timeline.ts`已有跨日投影；`frontend/src/components/Timeline.vue:190`已有事项累计/次数，另有当天聚焦摘要；无所选周期自然日日均、每日趋势、事项分布的统计入口 | 前端timeline测试本轮通过；统计整条未验收，需无记录日/今天未完/修正删除恢复与明细对账 |
| R14 自定义语录 | 未满足 | 当前frontend/core/宿主未见语录实体、管理入口、开关或展示调度 | 需增改删启停/持久化、空态与整体关闭、自然时机/频率，以及统一浮窗冲突验证 |
| R15 定时休息 | 部分满足 | `crates/catch-core/src/tracking/commands.rs`已有无限暂停/继续；宿主有系统暂停基础，未见休息计划、到点提醒、取消旧计划或显式自动继续选项 | 暂停测试不等于休息测试；需锁屏/睡眠/切换/重复安排、默认确认后恢复和不累计休息 |
| R16 子任务排除 | 已满足（范围约束） | 本轮未新增子任务；当前model无父子步骤/计划基线。`frontend/src/components/Current.vue:151`“下一步”调用next-session，是既有投入切段 | 不进入实现排期；后续diff审查不新增一级步骤或计划内外统计，不借机移除既有投入切段 |
| R17 本地搜索 | 未满足 | `frontend/src/App.vue:58`三主导航，列表/历史仅有日期筛选（`frontend/src/history.ts:8`），未见跨待办/事项进展/收集箱的本地搜索及来源定位 | 需已完成/跨日/同名/无结果、显式回收站范围、删除恢复；依赖收集箱，不能替代R20入口 |
| R18 植物简化 | 部分满足 | `frontend/src/components/Settings.vue`已有植物成长和目标管理，开始计时不要求选择植物；`src-tauri/src/native.rs`浮窗仍以植物为主，缺关闭成长/纯计时及能力对等 | 需独立植物/语录开关、纯计时打开/切换/速记/状态/退出实操；不扩展已有养成玩法 |
| R19 升级/备份 | 部分满足 | `src-tauri/src/main.rs:712`固定app_data_dir，`tools/desktop.ps1:21`开发隔离；`crates/catch-storage/src/disk.rs:40`读错误不当空，`:48`原子写、`:63`锁；`tracking.rs:96`版本保护，`:113`单文件迁移备份；缺完整一致自动备份/导出恢复UI/保留策略/支持矩阵；v2与v3目录不同 | `recovery.rs:238`、`:556`、`:594`及`tests/finish.rs:185`/`:230`等现有故障用例已随Rust全套通过；新完整备份未实现，仍需支持tag脱敏样例、全字段对账、完整恢复与覆盖升级实测 |
| R20 全部事项/重开 | 部分满足 | `crates/catch-core/src/tracking/commands.rs:591`UpdateMatter可在原ID重开，`:619`添加有效投入；`frontend/src/components/Editors.vue:206`可改状态；Current没有全部事项入口/筛选/名称搜索/明确重开，仍依赖日期时间轴 | 需跨多天稳定回找、同名ID独立、重复重开、原资料/历史/累计保留、待办完成状态独立；前端已结束卡片选择测试通过但不覆盖列表 |
| R21 恢复上下文 | 部分满足 | `crates/catch-core/src/tracking/commands.rs:287`Resume在`:324`append；`tracking/mod.rs:147`append在`:156`置空progress。`frontend/src/components/Current.vue:77`只取新session草稿/进展，恢复为空；原ID/历史/有效时间已有 | 旧parity fixture也断言恢复空progress，不能算符合；需当前上下文与成果分离、明确清空、A/B草稿隔离、历史不改、不重复成果及所有恢复入口；先R19 |
| R22 Esc收起 | 未满足 | `frontend/src/App.vue:175`已有请求收起事件/按钮，无主窗口Esc分层；`frontend/src/store.ts:165`可复用flushUi失败保窗/防重入；`Todos.vue:229`局部Esc取消新建会清草稿；tooltip等局部监听未统一消费 | 需IME/弹层/编辑/批量/普通浏览一次一层、repeat过滤、保存失败、草稿与计时连续；未运行交互 |
| R23 展开恢复现场 | 部分满足 | `frontend/src/store.ts:18`UI状态、`:105`stash、`:186`恢复；`scroll.ts:3`滚动；但Todos归档日期/Trash筛选是局部ref（`Todos.vue:62`、`Trash.vue:12`），重建丢失；`Timeline.vue:131`主动定位可能覆盖滚动；未统一过滤失效编辑态 | `crates/catch-app/tests/view_session.rs:27`/`:48`有重建草稿/保存失败测试，现已随Rust全套通过；仍需真实收起重建、失效筛选/删除条目和不切换实际计时 |
| R24 删除撤销 | 未满足 | `frontend/src/components/Timeline.vue:123`删除后清选择，`Todos.vue:117`直接dispatch；Trash可手动恢复，但没有短暂撤销入口、操作批次和幂等恢复 | 需单/批、事项/投入、连续删除、超时、冲突、失败、键盘和统计同步；与R07一并设计 |
| R25 Ctrl+F | 未满足 | App无Ctrl+F路由；当前没有列表搜索框和清查询→退搜索→收起的层级 | 依赖R17/R20/R22；需当前列表范围、弹窗/速记/IME不抢焦点、重复聚焦和WebView查找抑制实操 |
| R26 快捷键提示 | 部分满足 | `frontend/src/tooltip.ts:70`已有hover/focus-visible提示；`App.vue:231`收起仅“收起”，没有键位；其他真实键位未统一呈现 | 前端`ui-contracts.test.ts`已通过，但仅检查tooltip实现约束；需实际快捷键交付后同步提示并验证长文字/大字号及禁用范围 |
| R27 关闭恢复焦点 | 部分满足 | `frontend/src/components/Modal.vue:8`原生showModal/close，未统一入口记录/失效fallback/嵌套恢复；`ActionMenu.vue:16`仅检查isConnected，`DatePicker.vue:9`与`HistoryFilters.vue:14`有局部preventScroll恢复 | 原生dialog可能具备默认行为，完整符合性仍需进一步验证；缺保存/取消/Esc、嵌套、入口删除/禁用、重建与Tab实操，不能仅凭浏览器默认判通过 |

## 优先风险与可复用测试

1. R19是R06/R21模型变化的前置。单文件备份及finish事务恢复已有较好基础，但不保证跨文件完整版本快照；当前不能承诺所有历史版本覆盖升级安全。
2. R03/R05首批小范围修复已实现并通过自动化；实际三入口交互矩阵仍需补齐。不能以HTML min/max替代失焦/提交校验，也不能仅凭单元测试关闭桌面验收项。
3. R06、R21当前测试包含明确旧语义。后续必须调整对应断言并新增保护历史/草稿/引用的验收测试，不能只追求旧测试保持绿色。
4. R02/R04旧重设计未采用；用户已确认真实Vue/现有样式修订原型，现已局部接入生产组件。100%沿用当前字号，默认115%；第二批验证和缺口见BATCH_02_VALIDATION。R09–R11/R14仍需统一浮窗原型。
5. R22/R25/R27必须共享层级和焦点策略，tooltip、校验提示、菜单、日历、dialog与局部编辑都需纳入；一次事件不能被多个监听器连续处理。

初始盘点时只运行26项前端测试与12项演示测试，Rust/桌面受工具链阻塞；这段历史不代表当前仍阻塞。工具链现已就绪，本批自动化及构建见更新节。表中未修改条目保留初始盘点证据，其“未运行”指该条完整验收场景，不能误读为整个Rust工作区未执行。完整升级/恢复、真实DPI/跨屏及未观察的交互仍不计通过。
