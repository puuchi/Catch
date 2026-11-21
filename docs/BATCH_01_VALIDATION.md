# 首批交付与验证记录

日期：2026-11-20。基线 `main` / `0ba4f238472dc10bbbba7094289eda6f596e9c01`，功能分支 `feat/requirements-baseline-audit`。本批为已授权的 1a + 1b；无提交、推送、安装包或 GitHub Release。

## 范围与文件

| 编号 | 本批结果 | 修改文件 |
| --- | --- | --- |
| R01 | 新旧偏好强制不透明，移除透明度入口；置顶共用状态、保存失败回滚 | `src-tauri/src/{main,preferences}.rs`、`frontend/src/{App.vue,base.css,store.ts}`、`frontend/src/components/Settings.vue`、`frontend/test/preferences.test.ts`、`site/demo/browser.js` |
| R03 | 前后端统一地址优先校验、默认名称；覆盖资料三入口和直接携带资源列表的命令；旧资料读取兼容 | `frontend/src/resource-validation.ts`、`frontend/src/components/ResourceDialog.vue`、`frontend/test/resource-validation.test.ts`、`frontend/test/fixtures/resource-validation.json`、`crates/catch-core/src/{resources,todos,recurrence}.rs`、`crates/catch-core/src/tracking/commands.rs`、`crates/catch-core/tests/{resources,resource_inputs}.rs` |
| R05 | 原始数值文本保留在UI草稿，失焦及提交校验，通过后才生成有效规则 | `frontend/src/components/{RepeatDialog,Todos}.vue`、`frontend/src/{models,recurrence-validation}.ts`、`frontend/test/recurrence-validation.test.ts`、`crates/catch-app/tests/view_session.rs` |
| R19 | 完成支持版本/完整备份/升级/恢复技术设计，尚未实现迁移和恢复界面 | `docs/UPGRADE_SAFETY_DESIGN.md` |
| R02/R04 | 独立、仅内存的字号与资料区候选原型，待用户体验；尚未正式接入 | `docs/prototypes/readability-layout.html` |

需求覆盖、依赖和后续批次见 `REQUIREMENTS_COVERAGE.md`、`IMPLEMENTATION_PLAN.md`。未改 R06/R21 数据语义。

## 实际自动检查

环境：Windows，Node 24.14.0 / npm 11.9.0；仓库内 Rust 1.100.0；Visual Studio Build Tools 2022 17.14.45，Windows SDK 10.0.26100.0。Rust组件安装在忽略的 `artifacts/toolchains`，没有修改全局 PATH。

| 检查 | 实际结果 | 本地日志（artifacts/，不提交） |
| --- | --- | --- |
| `npm.cmd --prefix frontend run check` | 通过 | `batch1-frontend-check.log` |
| `npm.cmd --prefix frontend run format:check` | 通过 | `batch1-frontend-format.log` |
| `npm.cmd --prefix frontend test` | 34通过，0失败 | `batch1-frontend-test.log` |
| `npm.cmd test` | 网站12通过，0失败 | `batch1-site-test.log` |
| `cargo test --workspace --locked` | 112通过，0失败，1项既有性能样例忽略 | `batch1-rust-final.log` |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked` | 15通过，0失败 | `batch1-tauri-final.log` |
| 两工作区 `cargo fmt ... -- --check` | 通过 | 执行输出已核对 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 | `batch1-rust-clippy.log` |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` | 通过 | `batch1-tauri-clippy-final.log` |
| `tools/desktop.ps1 -Action build` | 前端生产构建、Tauri release exe成功；脚本使用 `--no-bundle` | `batch1-release-final.log` |
| `node site/tools/build.cjs` | 演示站点构建成功 | 执行输出已核对 |
| `git diff --check` | 通过；仅既有行尾规范提示 | 执行输出已核对 |

本地验证二进制 `artifacts/tauri-next-target/release/catch-next.exe` SHA-256：`D8AA6F1E284EB52437ADA4A208E137B21389C6738A47617E9CA02501060AC1AE`。源码基线以上述提交和当前未提交工作区为准。基线没有发现业务测试失败；早期工具链/下载失败见基线记录。

新增重点证据：27组共享网址用例由前后端分别运行；直接资源列表不能绕过新输入校验；未修改的旧资源仍可读取/更新其他字段。偏好坏JSON/写入失败保留原文。重复规则边界、非法文本与真实临时FileDisk草稿保存/重建均已测试。

## 实际界面观察

浏览器演示使用 `node site/tools/serve.cjs`，测试的是本批构建界面；演示宿主为mock，不能证明原生存储写入或WebView重建。

- R05 新建草稿：间隔空、负、零、小数、非数、3651及每月空、负、零、小数、非数、32，均观察字段提示、原文保留、提交拒绝/聚焦；每月31可保存。已有待办转换拒绝0并接受2；规则编辑拒绝1.5并接受3。
- R03 新建暂存资料：空、`12345`、`https://`、`https:///path`、`ftp://example.com`均在地址旁提示；合法https加空名保存为主机名。已有待办添加及已有资料修改也观察非法地址提示、保留输入；修改为合法地址加空名生成新默认名。截图 `artifacts/batch1-ui/web-error.png`。
- 原型：260px + 130% + 12份长混合名 + 展开备注，无窗口/内容横向溢出（DOM实测258/258、243/243）；模拟创建失败保留标题和12份资料，已创建0项。480px + 115%截图 `artifacts/batch1-ui/readability-layout.png`。两个页面浏览器错误日志为空。

桌面实际运行release exe，显式 `CATCH_DATA_DIR` 指向 `C:\Users\Dell\AppData\Local\Temp\catch-batch1-633cce512d3b40b7b0f2646d0bb05900`，全部为本次合成样例，没有打开正式数据目录。

- 初始偏好 transparency=100、pinned=false。启动面板观察为不透明，磁盘归零且尺寸/位置/pinned保留；窗口设置打开置顶后磁盘true，标题栏取消后false。
- 桌面间隔输入 `-1.5`，点击确定后观察字段附近整数错误，输入保留；磁盘UI草稿 `rawNumber=-1.5`，有效规则仍未创建。
- 对精确验证PID和exe路径校验后终止测试进程，使用同一临时目录重新启动：原始 `-1.5` 及错误自动恢复；偏好仍为0。改2后确定、创建成功；磁盘周期为every/2、下一次11月22日。
- 收起操作后主WebView消失、测试进程仍运行；自动化工具未枚举原生layered浮窗，无法观察植物透明边缘和展开交互。此项不记通过。

## 升级说明与限制

本批无业务数据格式升级。旧 transparency 非零值通过既有安全写路径归零；坏偏好读取/保存失败仍报错并保留原件。UI草稿仅增加可选原始数字文本；旧版本不理解此草稿字段，不承诺回退后还能保留非法文本。网址严格检查限于新建/修改输入，不清洗、删除或重写未修改的历史资源。

R19完整快照、v2/v3升级与恢复方案仍为设计，尚未通过旧tag样例迁移、失败恢复或覆盖安装测试，不可据此使用真实用户数据试迁移。资料内容文件不在本次测试范围。

R01/R03/R05 已实现本批修复，覆盖表保守保持部分满足：尚未观察原生植物透明区域；真实桌面各入口矩阵和实际磁盘写失败的表单保留尚未全覆盖。逻辑/临时目录失败测试不能替代这些实机观察。字号原型为CSS尺寸模拟，不能替代Windows多DPI/跨屏/全部窗口组合验收。R02/R04正式接入等待用户体验原型。

独立只读复核未发现阻断本批的问题。原生置顶调用失败、保存失败后再次回滚失败尚未实机注入；再次回滚失败会明确报错，但UI偏好与实际窗口置顶可能暂时不一致，保留为故障限制。测试结束已核对exe路径后终止本次临时profile进程，样例及日志保留以便复查。
