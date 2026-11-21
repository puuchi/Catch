# 升级与本地验收

本轮未推送、合并或发布安装器。需求覆盖以 `FINAL_ACCEPTANCE_MATRIX.md` 为准；用户验收全部待统一进行。Windows实际操作、浏览器mock和自动故障测试分开记录。

本机已构建的验收版本位于 `artifacts/acceptance-build/catch-next.exe`，不必重新编译即可使用：

```powershell
./tools/acceptance.ps1 -ExecutablePath ./artifacts/acceptance-build/catch-next.exe
```

源码为本地提交 `99a5f7f5ea797963ca2fa471aa52b3e0ad55dd15`。exe SHA256及实际检查记录见最终验收表，交付目录的 `manifest.json` 包含完整检查点索引。运行需要本机WebView2；本轮未运行覆盖安装或分发运行时。

## 隔离启动

先退出其他Catch实例，避免单实例转发把验收请求送到已有数据目录。

```powershell
./tools/desktop.ps1 -Action build
./tools/acceptance.ps1
# 只创建全新合成数据，不启动：
./tools/acceptance.ps1 -SeedOnly
# 浮窗WebView专用验收入口：
./tools/acceptance.ps1 -CompanionMode note
# 退出后重开同一验收现场：将路径替换为脚本上次打印的隔离目录
./tools/acceptance.ps1 -ProfilePath 'C:\code\Catch\artifacts\acceptance\<GUID>\profile'
```

默认每次脚本在 `artifacts/acceptance/<新GUID>/profile` 复制仓库v3脱敏样例，并显式设置 `CATCH_DATA_DIR`。`-ProfilePath` 只接受该验收目录结构中已有的profile，重开不会再次复制或覆盖样例。启动前发现已有Catch进程会拒绝。可用 `-ExecutablePath` 指定本轮验收exe；脚本结束会恢复调用终端原环境变量。直接双击exe使用正式默认目录，不作为本轮隔离测试方式。

样例包含4个事项、6次投入、回收项、归档、周期、三类资料引用、成长与UI草稿；资料路径均为合成引用，不代表本机存在文件。初始running项在启动恢复时暂停，属于中断恢复规则。浮窗测试入口仅在显式隔离数据目录和验收mode同时存在时生效，测试窗口允许任务栏枚举；它不证明普通原生悬浮HWND的hover/点击已被验证。

## 建议验收顺序

1. 在设置切换100/115/130/150%，缩小窗口；新增待办的长名称资料、数量与图标按钮均可操作。100%正文基准12px，应用缩放独立于浏览器缩放和Windows DPI。
2. 给待办添加网页，开始关联事项后核对共享资料；选择“仅此事项”追加资料；修改共享资料及解除关联后核对保留。不存在的合成文件用于检查错误反馈/重新定位，勿替换正式资料源。
3. “正在做”填写工作内容，暂停、切换其他事项、恢复；原内容应带回，旧历史成果不变。明确记录成果和“下一步”分别检查。到“全部事项”搜索跨日结束项并继续，事项ID/累计/资料保持。
4. 时间轴统计核对7/30天与自选日期；跨午夜、暂停、回收与恢复后的有效时长一致。批量选择、混合回收、普通删除撤销和永久删除取消均只作用所选。
5. 通过浮窗或托盘切换、速记、连续收集；在“收集与陪伴”编辑、删除/恢复和搜索记录，重复转待办保持同一关联ID。语录与植物开关独立，纯计时保留核心操作。
6. 设置精确截止为数分钟后，收起主窗；核对系统通知或可见回退、原待办定位、稍后提醒、修改/完成后失效。Catch完全退出期间不承诺提醒。
7. 定时休息后计时暂停，结束提醒只等待确认；切换/结束原事项取消旧计划。再验Esc/Ctrl+F/焦点、收起重建与草稿；真实中文输入法和多屏/DPI由实机单独验收。
8. 用隔离数据创建完整备份，新增可辨识测试项后恢复；核对工作、资料、收集/语录、提醒和UI现场，重新启动再次核对。不要用Git回退模拟数据恢复。

## 版本与完整备份

支持升级目标：已发布v3.0.0（tag `333966509bc6edb8a8f17df53a728aa271240395`）的本轮合成样例和执行基线第一代格式。正式默认目录仍为 `%APPDATA%/io.github.puuchi.catch.next`；没有实现Electron v2的 `%APPDATA%/float-todo` 自动目录迁移。未执行安装器覆盖安装，不作覆盖安装验证通过承诺。

| 内容 | 第二代读写 |
| --- | --- |
| 活动/投入 | activity-log version3，sessionVersion1；旧1/2先候选升级 |
| 成长、结束回执 | growth2、receipts3 |
| Profile门禁 | marker version1 / minWriterGeneration2，四屏障成套 |
| 收集/语录/陪伴/休息 | catch-companion version1 |
| 截止提醒 | catch-reminders version1 |
| 完整快照 | manifest1，来源writerGeneration如实记录1/2 |
| 恢复协议 | profile日志2 + finish守卫3；资源事务守卫3，内部1/2 |

升级先在分离候选校验，再完整备份原件，最后受守卫保护提交。读取失败、未来版本、外部修改和不可验证恢复会停止写入，不回落为空。快照包含普通profile文件、未知普通文件及侧文件，含引用/设置；不复制外部资料文件或网页正文。

单次profile上限256MiB/10,000文件；备份总量上限10份/512MiB。各格式代最早完整快照、手工与恢复前快照受保护；空间不足时停止并要求先导出整理，不先删唯一可恢复版本。备份位置及最新状态由设置内完整备份入口显示。

## 恢复与降级

正常恢复：先只读校验目标manifest和全部文件哈希，再保护当前整套profile，通过候选升级后成套替换；两个侧文件runtime重载成功前保持维护状态。中断时用同代兼容程序继续guarded recovery；不要删守卫、恢复日志或暂存目录。

需要降级到第一代时：退出所有Catch实例，另存当前完整目录，选定校验过的第一代完整备份，将其中整套 `files/` 恢复到一个新的独立profile目录，再用兼容旧版验证。不要将新旧目录文件混搭、改marker或只恢复单个 `.bak`。本程序恢复第一代备份时会再次升级为第二代，不能把它当作旧版导出器。Git检查点只恢复程序源码。

如果启动校验失败，保留错误中给出的目录、快照、日志和原件；不要以新空目录覆盖原目录。新版本是否兼容不能由exe文件名或Git分支判断，要以profile门禁和备份manifest为准。
