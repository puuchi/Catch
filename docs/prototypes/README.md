# 生产组件对比原型

状态：用户已确认，R02/R04开始正式接入。此入口直接导入当前生产组件，接入后两侧都包含已落地的资料修复，不再作为接入前后差异证据；原型阶段的截图和验证记录仅代表当时状态。应用缩放现由隔离boot偏好传入，不额外注入第二层缩放。

此目录是隔离示例宿主，不连接用户数据。正式修复已独立接入生产组件；此宿主随源码更新。此前自行绘制的 HTML 样式原型已弃用。

```powershell
node docs/prototypes/build.cjs
node docs/prototypes/serve.cjs
```

打开 `http://127.0.0.1:4181/readability-layout.html`。构建输出仅在忽略目录 `artifacts/prototype-review`，服务仅绑定127.0.0.1。

## 复用与差异

- `prototype-frame.js`直接导入`frontend/src/main.ts`，因此运行真实App.vue/子组件/图标/生产style.css和base.css。
- 构建时将bridge指向`prototype-bridge.js`，包装现有演示宿主；注入相同合成草稿，不连接Tauri，不读取或持久化用户数据。
- 字号页左侧应用100%，完全不注入样式；右侧仅CSS zoom（沿用原有100%宽高）。
- 资料页两侧相同应用zoom，右侧仅composer资料相关CSS。没有新增标题、文字工具栏或资料管理组件。
- 任何参数变化、重置按钮均重新初始化两侧相同样例；两侧可以独立操作。模拟失败仅在原型内存宿主的创建命令上触发。

100%保留生产全部px值：body12、todoInput11、composer-resource-name10、count8，而不是统一替换为12或14px。浏览器缩放应保持100%；Windows缩放需另做实机验证，此页面不检测或控制系统缩放。

本原型的CSS zoom不等于最终宿主缩放实现，也不代表多DPI、跨屏或全部交互完成验收。用户已确认并正式接入，当前实现与剩余验收见 ../BATCH_02_VALIDATION.md。
