const video = document.querySelector('video');
const toggle = document.querySelector('#play');
toggle.hidden = false;
toggle.onclick = () => {
  if (video.paused) video.play().catch(() => { toggle.hidden = true; });
  else video.pause();
};
video.onplaying = () => { toggle.textContent = 'Pause demo'; };
video.onpause = () => { toggle.textContent = 'Play demo'; };
if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
  video.play().catch(() => {});
}

for (const button of document.querySelectorAll('.copy')) {
  const field = button.nextElementSibling;
  const name = button.closest('article').querySelector('h3').textContent;
  button.hidden = false;
  field.hidden = true;
  let timer;
  button.onclick = async () => {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(field.value);
      button.textContent = 'Copied';
      document.querySelector('#status').textContent = name + ' code copied';
      timer = setTimeout(() => { button.textContent = 'Copy code'; }, 2200);
    } catch {
      field.hidden = false;
      field.focus();
      field.select();
      button.textContent = 'Select code';
      document.querySelector('#status').textContent = 'Copy the selected code manually.';
    }
  };
}

function showInstall() {
  if (location.hash === '#install') document.querySelector('#install').open = true;
}
addEventListener('hashchange', showInstall);
showInstall();
