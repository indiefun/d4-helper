// The links still open the full-size images with JavaScript disabled.
const choices = document.querySelectorAll('#choices a');
const preview = document.querySelector('#preview');
for (const choice of choices) {
  choice.addEventListener('click', event => {
    if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || event.button !== 0) return;
    event.preventDefault();
    for (const link of choices) link.removeAttribute('aria-current');
    choice.setAttribute('aria-current', 'true');
    preview.alt = choice.dataset.alt;
    preview.src = choice.href;
    document.querySelector('#full').href = choice.href;
    document.querySelector('#enlarge').href = choice.href;
  });
}

// Only the buttons on this page respond. No keyboard shortcuts or simulated input.
const demo = document.querySelector('.demo');
const statusText = demo.querySelector('[role="status"]');
const output = demo.querySelector('.output');
const buttons = demo.querySelectorAll('button');
let active = null;
let timer;

function stopDemo(message = '已停止演示') {
  clearInterval(timer);
  if (!active) return;
  active.classList.remove('active');
  if (active.hasAttribute('aria-pressed')) active.setAttribute('aria-pressed', 'false');
  active = null;
  statusText.textContent = message;
  output.textContent = '';
}

for (const button of buttons) {
  button.addEventListener('click', () => {
    const mode = button.dataset.mode;
    const stopping = active === button && mode !== 'combo';
    stopDemo(mode === 'hold' ? '已松开右键' : '已停止连按');
    if (stopping) return;
    active = button;
    active.classList.add('active');
    if (mode !== 'combo') button.setAttribute('aria-pressed', 'true');
    if (mode === 'hold') {
      statusText.textContent = '再点 F2 松开';
      output.textContent = '右键已按住';
    } else if (mode === 'repeat') {
      statusText.textContent = '连按中，再点 F1 停止';
      const start = performance.now();
      const count = () => { output.textContent = `F × ${1 + Math.floor((performance.now() - start) / 100)}`; };
      count();
      timer = setInterval(count, 200);
    } else {
      statusText.textContent = '按顺序放出连招';
      const keys = ['2', '3', '4'];
      let step = 1;
      output.textContent = keys[0];
      timer = setInterval(() => {
        if (step === keys.length) {
          stopDemo('连招完成，再点可重播');
          output.textContent = keys.join(' → ');
        } else {
          output.textContent = keys.slice(0, ++step).join(' → ');
        }
      }, 450);
    }
  });
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden) stopDemo();
});
window.addEventListener('pagehide', () => stopDemo());
if ('IntersectionObserver' in window) {
  new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) stopDemo();
  }).observe(demo);
}
demo.hidden = false;
document.querySelector('.hud').hidden = true;

// Direct FAQ links also work when the visitor returns to a collapsed item.
function showAnswer(hash) {
  const answer = document.getElementById(hash.slice(1));
  if (answer instanceof HTMLDetailsElement) answer.open = true;
}
for (const link of document.querySelectorAll('a[href^="#"]')) {
  link.addEventListener('click', () => showAnswer(link.hash));
}
window.addEventListener('hashchange', () => showAnswer(location.hash));
showAnswer(location.hash);
