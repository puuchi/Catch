# 本轮基线验证记录

日期：2026-11-20（Asia/Shanghai）。这是本轮实际执行结果，不沿用历史文档的通过结论。

当前结论：用户安装 Build Tools 2022 后，Rust/MSVC/SDK 阻塞已解除。业务修改前补跑的基线全部通过（Rust 106项、Tauri 13项、前端26项、网站12项，另有1项既有性能样例忽略）。下文早期失败及安装过程仅保留为历史。首批修改后的检查和桌面观察见 [BATCH_01_VALIDATION.md](BATCH_01_VALIDATION.md)。

## 仓库与环境

- 来源：https://github.com/puuchi/Catch.git；执行开始时 `git ls-remote --symref ... HEAD` 返回默认分支 `main`。
- 起始完整提交：`0ba4f238472dc10bbbba7094289eda6f596e9c01`。克隆后 `git rev-parse HEAD` 一致；`git status --short --branch` 显示干净的 `main...origin/main`。
- 实施分支：`feat/requirements-baseline-audit`；没有修改默认分支，没有提交、推送或发布。
- 工作目录：`C:\code\Catch`，克隆前为空，不存在需保留的本地改动。
- Windows / PowerShell；Node.js `v24.14.0`，npm `11.9.0`。符合 README 的 Node 24 要求。
- `cargo`、`rustc` 不在 PATH；`tools/rust.ps1` 约定的仓库内 Rust 工具链也不存在。C++ Build Tools / Windows SDK / WebView2 的完整可用性尚未验证。
- 需求文件原样复制自用户提供的 `C:\Users\Dell\Desktop\CURRENT_REQUIREMENTS.md`。两份 SHA-256 均为 `2C3D1FA4780B08D19829F85518B3583C4B7752F7F307D93F4B150377C5B81371`。

## 实际执行

以下命令均在仓库根目录执行。没有业务代码修改，因此失败均发生在原始基线上。

| 检查 | 命令 | 本轮结果 |
| --- | --- | --- |
| 前端锁定依赖 | `npm.cmd --prefix frontend ci` | 成功，安装 54 packages；未修改锁文件 |
| 网站锁定依赖 | `npm.cmd ci` | 成功，安装 2 packages；未修改锁文件 |
| Vue / TypeScript | `npm.cmd --prefix frontend run check` | 退出 0 |
| 前端测试 | `npm.cmd --prefix frontend test` | 26 通过，0 失败，0 跳过；包括 TS 对 Rust 序列化 fixture 的契约校验，未运行 Rust fixture 生成端 |
| 前端格式 | `npm.cmd --prefix frontend run format:check` | 退出 0 |
| 前端生产构建 | `npm.cmd --prefix frontend run build` | 退出 0，89 模块；生成许可证与忽略目录 `frontend/dist` |
| 演示状态测试 | `node --test site/test/*.test.cjs` | 12 通过，0 失败，0 跳过；仅证明演示模型行为 |
| 演示构建 | `node site/tools/build.cjs` | 退出 0，84 模块；生成忽略目录内网站产物 |
| Rust 工作区测试 | `powershell -NoProfile -ExecutionPolicy Bypass -File tools/rust.ps1 -Action test` | 退出 1，脚本提示 `Install Rust from https://rustup.rs/ before running this command.`；测试没有启动 |
| Tauri 类型/编译检查 | `powershell -NoProfile -ExecutionPolicy Bypass -File tools/desktop.ps1 -Action check` | 退出 1，找不到 `cargo`；检查没有启动 |
| Windows 应用构建 | `powershell -NoProfile -ExecutionPolicy Bypass -File tools/desktop.ps1 -Action build` | 退出 1，`cargo metadata` / `program not found`；未生成桌面程序 |
| 文档完整性 | Python标准库检查新增文档的本地链接、尾空格、覆盖表编号及需求原件字节一致性 | 退出0，R01–R27顺序完整且唯一，链接存在，需求副本与原件相同；最终Git仅4个新增文档 |

以上是执行输出摘要，没有另行保存完整原始终端日志。前端构建通过不代表 Windows 应用构建通过。现有测试中的“资料快照”“恢复为空”等旧语义也不能作为新需求的符合证据。

## 未运行与限制

- Rust 工作区及独立 `src-tauri` 工作区的测试、fmt、Clippy 仍未完成。根 Cargo workspace 明确排除 `src-tauri`，恢复工具链后必须分别执行。
- 未运行桌面应用、安装/覆盖升级或任何真实交互验收；未测试托盘、通知权限、锁屏、睡眠、退出保存或中文输入法。
- 未进行本轮浏览器交互操作、截图视觉检查、不同窗口尺寸与字号组合验证。
- 未覆盖 1080p / 2K / 4K、100% / 125% / 150% / 200%、跨屏 DPI、物理多屏；源码中的 DPI 单测不能替代这些验证。
- 未读取或写入正式用户数据目录。测试为仓库现有前端纯逻辑测试与独立演示模型；本轮未执行迁移和故障注入。
- `docs/VALIDATION.md` 是 v2 Electron 历史记录；`docs/TAURI_UI_HANDOFF.md` 中的临时回归脚本不在本次克隆内，所述通过结果没有在本轮重现。

## 工具链恢复后的检查入口

### 安装完成后的基线补验（本批业务修改之前）

用户完成Build Tools安装后，`vswhere`确认Visual Studio Build Tools 2022 17.14.45、VC.Tools.x86.x64，Windows SDK库目录为10.0.26100.0。Rust安装会话66462正常结束，`rustup show`确认stable为active/default，Rust为1.100.0。随后安装rustfmt和Clippy成功。早先缺组件/下载中记录保留为历史，不再是当前阻塞。

以下全部在R01/R03/R05编辑前运行。日志位于忽略目录`artifacts/`；命令使用仓库内CARGO_HOME/RUSTUP_HOME和进程内PATH，不改全局设置。

| 补验 | 本轮结果 / 日志 |
| --- | --- |
| `tools/rust.ps1 -Action test`首次 | crates.io连接超时，未进入测试；`baseline-rust-test.log` |
| `tools/rust.ps1 -Action check` | 成功；`baseline-rust-check.log` |
| 工作区测试重试（进程内使用本机已配置代理127.0.0.1:7890） | 106通过、0失败、1原有性能样本忽略；`baseline-rust-test-retry.log` |
| `tools/desktop.ps1 -Action test` | 独立Tauri工作区13通过、0失败；`baseline-tauri-test.log` |
| `cargo fmt --all -- --check`及独立Tauri manifest的fmt检查 | 均退出0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 成功；`baseline-rust-clippy.log` |
| 独立Tauri同等Clippy | 成功；`baseline-tauri-clippy.log` |
| `cargo build --manifest-path src-tauri/Cargo.toml --locked` | 桌面debug构建成功；`baseline-tauri-build.log`。不是安装包/release验收 |

基线未发现业务测试失败。网络首次失败是环境问题；没有修改锁文件或放宽类型/警告要求。首批业务修改从上述补验完成后开始。

### 首批工具链准备历史（已解除）

用户已授权先解决工具链并补验基线。Rust安装位置为仓库忽略目录 `artifacts/toolchains/{cargo,rustup}`，使用官方 `rustup-init.exe -y --no-modify-path --profile minimal --default-toolchain stable`，不修改全局PATH。安装器确认stable为1.100.0；cargo/rustup代理已生成，但`rustup show`仍显示没有已安装的工具链。安装会话66462仍运行，下载目录已有完整cargo/std组件，rustc组件尚未下载完成；不能据此报告Rust已就绪。

后续复查：两个工作区分别直接调用已落盘的Cargo执行`test --workspace --locked`和`test --manifest-path src-tauri/Cargo.toml --locked`，均退出1，原因是`rustc -vV`阶段没有可用默认工具链；实际测试仍未执行。注册表仅找到Windows SDK AddOn，未找到可用MSVC/SDK库。Rust安装会话仍存活，未因等待超时重启安装器。

Rust下载诊断：使用官方相同地址单独下载`rustc-1.100.0-x86_64-pc-windows-msvc.tar.xz`成功，SHA-256为`4f1f70145ab94e1036b6a9fb0a1fa1393352999701699aedab4dd2724047149e`，与官方stable manifest一致。已放入rustup下载缓存；完整压缩包不等于工具链安装完成，仍待原安装进程结束与版本命令核验。

C++ Build Tools准备：尝试下载安装官方Visual Studio 2022 Build Tools并选择VCTools workload，命令在执行前被自动审批策略拒绝（`blocked by policy`）。未通过其他方式绕过拒绝。已向用户说明并请求安装“使用C++的桌面开发”（MSVC x64/x86和Windows SDK）或提供已有路径。当前只找到Windows Kits的UnionMetadata，未确认可用编译器/链接器/SDK库。系统组件安装并未完成。

因此两个Rust工作区的基线尚未补验，R01/R03/R05尚未开始业务修改。R19新增技术方案见 [UPGRADE_SAFETY_DESIGN.md](UPGRADE_SAFETY_DESIGN.md)；其中全部新迁移/恢复测试仍待执行。此节是后续进度，不改写前一轮基线命令的实际失败结果。

连续第三次目标工作轮再次检查：会话66462和进程26460仍存活，`rustup show`无active toolchain，stable/bin仍仅Cargo；所查MSVC/Windows SDK库路径仍不存在。系统组件阻塞未解除，后续需要用户安装或提供可用工具链路径。未将后台安装存活、已下载压缩包或测试未启动记为通过。

先准备 README 要求的稳定 Rust（workspace 的最低版本为 1.88）、MSVC C++ Build Tools 与 Windows SDK，再运行：

```powershell
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
.\tools\desktop.ps1 -Action build
```

桌面试运行必须显式设置独立的 `CATCH_DATA_DIR`（例如临时目录），并检查路径后才启动，不运行生产目录内的安装实例。安装包、Release 和推送仍不在授权范围内。
