const byId = id => document.getElementById(id);
let mode = 'scale';
function render() {
  const [width, height] = byId('size').value.split(',').map(Number);
  const scale = byId('scale').value;
  const shared = {count: byId('count').value, names: byId('names').value, notes: byId('notes').checked ? '1' : '0', fail: byId('fail').checked ? '1' : '0'};
  for (const [id, candidate] of [['before', false], ['after', true]]) {
    const frame = byId(id);
    frame.style.width = `${width}px`;
    frame.style.height = `${height}px`;
    const params = new URLSearchParams({...shared, scale: mode === 'resources' || candidate ? scale : '1', fix: mode === 'resources' && candidate ? '1' : '0'});
    frame.src = `./frame.html?${params}`;
  }
  document.querySelectorAll('.size').forEach(e => {e.textContent = `${width} × ${height}`;});
  byId('scaleMode').setAttribute('aria-pressed', String(mode === 'scale'));
  byId('resourcesMode').setAttribute('aria-pressed', String(mode === 'resources'));
  byId('leftLabel').textContent = mode === 'scale' ? '现有 · 应用100%' : `现有资料区 · 应用${Math.round(scale * 100)}%`;
  byId('rightLabel').textContent = mode === 'scale' ? `候选 · 应用${Math.round(scale * 100)}%` : `局部修复 · 应用${Math.round(scale * 100)}%`;
  byId('scaleLabel').firstChild.textContent = mode === 'scale' ? '候选应用缩放 ' : '两侧应用缩放 ';
  byId('change').textContent = mode === 'scale' ? '仅候选侧统一缩放；不改资料区布局' : '两侧相同缩放；仅候选侧修复资料区';
}
for (const id of ['size','scale','count','names','notes','fail']) byId(id).addEventListener('change', render);
byId('scaleMode').addEventListener('click', () => {mode = 'scale';render();});
byId('resourcesMode').addEventListener('click', () => {mode = 'resources';render();});
byId('reset').addEventListener('click', render);
render();
