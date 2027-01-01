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
