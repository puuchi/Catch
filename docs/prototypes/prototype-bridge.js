import { host as demoHost } from '../../site/demo/browser.js';

const params = new URLSearchParams(location.search);
const count = Math.max(0, Math.min(12, Number(params.get('count') || 4)));
const titles = [
  '产品需求与交互评审补充说明_第二轮最终确认版本_2026-11.docx',
  'Catch_desktop_readability_and_resource_continuity_review_annotated_v12.pdf',
  '会议记录与待确认问题.md',
  'https://example.com/product/design/readability',
];
export const host = {
  ...demoHost,
  boot: async () => {
    const boot = await demoHost.boot();
    return { ...boot, preferences: { ...boot.preferences, uiScale: Number(params.get('scale') || 1) * 100 }, isolated: true, ui: { ...boot.ui, page: 'todos',
      composerExpanded: true,
      composer: { text: '整理下一轮产品方案', notes: params.get('notes') === '0' ? '' : '先核对资料中的意见，再整理待确认的问题。', urgent: false, deadline: null },
      composerResources: Array.from({ length: count }, (_, i) => ({ id: `sample-${i}`, kind: i % 4 === 3 ? 'web' : 'file',
        target: i % 4 === 3 ? 'https://example.com/product/design/readability' : `C:\\样例资料\\${titles[i % 4]}`,
        title: params.get('names') === 'short' ? `资料${i + 1}.pdf` : titles[i % 4] + (i > 3 ? ` (${i + 1})` : '') })),
    } };
  },
  command: async (...args) => {
    if (params.get('fail') === '1' && ['todos', 'recurrence'].includes(args[1]) && args[2]?.type?.startsWith('create')) throw Error('示例保存失败，输入已保留');
    return demoHost.command(...args);
  },
  open: async () => { throw Error('隔离原型不打开本机或网页资料'); },
};
