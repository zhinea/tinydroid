// Everything here is an extra: without it all pages are complete, only the search and the copy buttons are missing.
import './style.css';

for (const box of document.querySelectorAll('.code')) {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'copy';
  button.textContent = 'Copy';
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(box.querySelector('code').textContent.trimEnd());
      button.textContent = 'Copied';
    } catch {
      button.textContent = 'Not allowed';
    }
    setTimeout(() => (button.textContent = 'Copy'), 1600);
  });
  if (navigator.clipboard) box.append(button);
}

// a menu that is open closes when somebody looks elsewhere
const menu = document.querySelector('.menu');
document.addEventListener('click', (e) => menu.contains(e.target) || menu.removeAttribute('open'));
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && menu.open) {
    menu.open = false;
    menu.querySelector('summary').focus();
  }
});

const open = document.querySelector('.search-open');
let dialog, input, list, note, index;

function build() {
  dialog = document.createElement('dialog');
  dialog.className = 'search';
  dialog.setAttribute('aria-label', 'Search the documentation');
  dialog.innerHTML =
    '<form method="dialog"><label for="q">Search the documentation</label><div class="search-row"><input id="q" type="search" autocomplete="off" spellcheck="false"><button>Close</button></div></form><p role="status"></p><ul></ul>';
  document.body.append(dialog);
  [input, note, list] = ['input', '[role=status]', 'ul'].map((s) => dialog.querySelector(s));
  input.addEventListener('input', show);
  input.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    list.querySelector('a')?.click();
  });
  list.addEventListener('click', (e) => e.target.closest('a') && dialog.close());
  dialog.addEventListener('click', (e) => e.target === dialog && dialog.close());
}

function find(words) {
  const hits = [];
  for (const [page, name, href, text] of index) {
    const [head, body] = [`${page} ${name}`.toLowerCase(), text.toLowerCase()];
    let score = 0;
    for (const w of words) {
      const inHead = head.includes(w);
      const at = body.indexOf(w);
      if (!inHead && at < 0) {
        score = 0;
        break;
      }
      score += (inHead ? 10 : 0) + (at < 0 ? 0 : 1 + Math.min(4, body.split(w).length - 2));
    }
    if (score) hits.push({ page, name, href, text, score, at: Math.max(0, body.indexOf(words[0]) - 40) });
  }
  return hits.sort((a, b) => b.score - a.score).slice(0, 12);
}

function show() {
  list.replaceChildren();
  const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
  if (!index || !words.length) return (note.textContent = '');
  const hits = find(words);
  note.textContent = hits.length ? '' : 'Nothing found. Try one word, such as logcat or memory.';
  for (const h of hits) {
    const [li, a, where, part] = ['li', 'a', 'span', 'span'].map((t) => document.createElement(t));
    a.href = h.href;
    where.textContent = h.page === h.name ? h.name : `${h.page}: ${h.name}`;
    where.className = 'where';
    part.textContent = (h.at ? '... ' : '') + h.text.slice(h.at, h.at + 130);
    a.append(where, part);
    li.append(a);
    list.append(li);
  }
}

async function search() {
  if (!dialog) build();
  if (!dialog.open) dialog.showModal();
  if (index) return;
  note.textContent = 'Loading';
  try {
    index = await (await fetch(open.dataset.search)).json();
    show();
  } catch {
    note.textContent = 'The search could not be loaded.';
  }
}

open.hidden = false;
open.addEventListener('click', search);
document.addEventListener('keydown', (e) => {
  if (e.key === '/' && !e.ctrlKey && !e.metaKey && !e.altKey && !/^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) {
    e.preventDefault();
    search();
  }
});
