function day(timestamp = Date.now()): string {
  const date = new Date(timestamp);
  return `${String(date.getFullYear()).padStart(4, '0')}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
}
export function deadlineDay(value: string | null): string {
  if (!value) return '';
  if (value.length === 10) return value;
  const timestamp = Date.parse(value);
  return Number.isFinite(timestamp) ? day(timestamp) : '';
}
export function deadlineLabel(value: string): string {
  const date = deadlineDay(value);
  if (!date) return '截止时间无效';
  const label = `${Number(date.slice(5, 7))}月${Number(date.slice(8, 10))}日`;
  if (value.length === 10) return label;
  return `${label} ${new Date(value).toLocaleTimeString('zh-CN', { hour12: false, hour: '2-digit', minute: '2-digit' })}`;
}
export function exactDeadline(date: string, time: string): string | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || !/^\d{2}:\d{2}$/.test(time)) return null;
  const local = new Date(`${date}T${time}:00`);
  // Reject rollover dates and local times skipped by DST rather than silently moving them.
  if (
    !Number.isFinite(+local) ||
    day(+local) !== date ||
    `${String(local.getHours()).padStart(2, '0')}:${String(local.getMinutes()).padStart(2, '0')}` !==
      time
  )
    return null;
  return local.toISOString();
}
