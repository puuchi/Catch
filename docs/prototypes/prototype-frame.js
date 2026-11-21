import '../../frontend/src/main.ts';

const params = new URLSearchParams(location.search);
if (params.get('fix') === '1') {
  const style = document.createElement('style');
  style.textContent = `
    .composer-options{flex-wrap:wrap;row-gap:5px}
    .composer-options>.icon-button{position:relative;flex-shrink:0}
    .composer-options>.spacer{flex:1;min-width:0}
    .composer-options>.quiet-button,.composer-options>.primary{flex-shrink:0}
    .composer-resource-count{position:absolute;right:-3px;top:-3px;display:grid;place-items:center;min-width:13px;height:13px;padding:0 2px;border-radius:7px;background:var(--surface);border:1px solid var(--border);font-variant-numeric:tabular-nums;line-height:1}
    .composer-resource-list .resource-row{display:flex;flex-wrap:nowrap;align-items:flex-start;gap:4px;padding:2px 3px}
    .composer-resource-name{flex:1;min-width:0;display:block;overflow-wrap:anywhere;padding:3px 0;line-height:1.5}
    .composer-resource-name .ui-icon{display:inline-block;vertical-align:-2px;margin-right:5px}
    .composer-resource-list .resource-row>.icon-button{flex:0 0 auto}
    .composer-resource-list{overflow-x:hidden}
  `;
  document.head.append(style);
}
