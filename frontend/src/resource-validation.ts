import type { ResourceKind } from './models';

export type ResourceValidation =
  | { ok: true; target: string; title: string }
  | { ok: false; field: 'target' | 'title'; message: string };

export function validateResourceInput(
  kind: ResourceKind,
  input: string,
  name = '',
): ResourceValidation {
  const trim = (value: string) => value.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');
  const target = trim(input);
  const label = kind === 'web' ? '网页地址' : kind === 'folder' ? '文件夹路径' : '文件路径';
  if (!target) return { ok: false, field: 'target', message: `先填写${label}` };
  let defaultTitle = '';
  if (kind === 'web') {
    const invalid: ResourceValidation = {
      ok: false,
      field: 'target',
      message: '网页地址格式不正确，例如 https://example.com',
    };
    // Reject URL parser repairs (missing authority, stripped controls, backslashes).
    if (target.length > 32767 || /\p{Cc}/u.test(input) || /\p{White_Space}|\\/u.test(target))
      return invalid;
    const authority = /^https?:\/\/([^/?#]+)/i.exec(target)?.[1];
    if (!authority || authority.includes('@')) return invalid;
    try {
      const url = new URL(target);
      if (!url.hostname || url.username || url.password) return invalid;
      defaultTitle = url.hostname;
    } catch {
      return invalid;
    }
  } else {
    defaultTitle =
      target
        .replace(/[\\/]+$/, '')
        .split(/[\\/]/)
        .at(-1) || target;
  }
  const title = trim(name) || defaultTitle;
  if (!title || title.length > 200)
    return { ok: false, field: 'title', message: '资料名称须为 1–200 个字符' };
  return { ok: true, target, title };
}
