const size = document.querySelector('#size');
const scale = document.querySelector('#scale');
const scenario = document.querySelector('#scenario');
const preview = document.querySelector('#preview');
function show() {
  const [width, height] = size.value.split('x');
  preview.width = width;
  preview.height = height;
  preview.src = `./index.html?${new URLSearchParams({ scale: scale.value, scenario: scenario.value })}`;
}
for (const select of [size, scale, scenario]) select.addEventListener('change', show);
show();
