# 连续性与陪伴前端检查点

对应 `checkpoint/batch-10`。提交生产Vue前端、统一浮窗组件与隔离演示入口。第二代分支按tracking.version启用；本检查点原生入口仍generation1，正式激活与Windows交互在下一批，因此不声明本检查点产品已经完成新原生功能。

范围：R06真实owner共享资料、仅此事项和解绑保留；R21独立工作内容/明确成果与草稿；R08精确截止和紧凑提醒入口；R09/R10/R11/R14/R15/R18统一浮窗、收集管理/语录/陪伴设置和休息提示；R12托盘就绪才隐藏主窗退出，失败保留；R17收集记录搜索；R23新列表/收集编辑现场与失效目标保护；R25全部事项复用已有名称框、收集局部Ctrl+F；R26/R27共享提示与焦点。

## 独立候选实际检查

- 暂存区导出候选 `npm test`：88 passed、0 failed。
- `npm run build`：Vue类型、主窗和companion双入口生产构建通过。
- `npm run format:check`通过；站点15项测试及 `npm run build:site` 通过。
- 日志 `artifacts/batch13-candidate-{test,build,format,site-test,site-build}.log`。

新增保护包括：晚于组件挂载的异步boot、提醒设置草稿抗刷新、context与成果不混写、请求期间新名称/记录/语录输入不被清空、收集保存失败保留草稿、丢回复后同ID确认不重复收集、真实owner/版本分流和记录删除恢复搜索。原生存储和系统通知不由前端mock测试证明。

真实生产Vue浏览器提醒操作见BATCH_11，统一浮窗隔离原型验证见frontend/src/prototypes/COMPANION.md。新的Windows统一浮窗、原生上下文/共享资料、系统通知/托盘与恢复尚需下批；旧plain HWND工具无法枚举的限制会单列，不能声称已实际点击。

业务仍generation1（本检查点产品入口）；UI可选增加收集/查询/编辑现场。前端第二代依赖下一批新增IPC，旧产品门禁不进入这些分支。正常退出可回退程序；一旦后续启用第二代，需要整套兼容数据快照才能降级，Git回退不恢复数据。用户最终验收待进行。
