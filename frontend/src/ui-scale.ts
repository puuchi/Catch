export const UI_SCALES = [100, 115, 130, 150] as const;
export const DEFAULT_UI_SCALE = 115;

export function validateUiScale(value: unknown): number {
  if (typeof value !== 'number' || !UI_SCALES.some((scale) => scale === value))
    throw Error('界面大小须为 100%、115%、130% 或 150%');
  return value;
}

export function applicationScale(): number {
  const scale = Number(getComputedStyle(document.body).zoom);
  return Number.isFinite(scale) && scale > 0 ? scale : 1;
}
