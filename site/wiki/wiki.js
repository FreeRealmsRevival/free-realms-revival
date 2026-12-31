// The search box of the wiki. The list of everything is only fetched when somebody uses the box.
(() => {
  'use strict';
  const form = document.querySelector('.find');
  if (!form) return;
  const box = form.querySelector('input');
  const found = form.querySelector('.found');
  const root = form.dataset.root;
  const MOST = 12;
  let list = null;
  let loading = null;

  // "Fairy's Déjà vu" and "fairys deja vu" are the same words.
  const plain = (text) => text.normalize('NFD').replace(/[̀-ͯ'’]/g, '').toLowerCase();

  const load = () => {
    loading ??= fetch(`${root}search.json`).then((answer) => {
      if (!answer.ok) throw new Error(answer.status);
      return answer.json();
    }).then((rows) => {
      list = rows.map(([title, kind, path, words]) => ({ title, kind, path, words, name: plain(title), all: plain(`${title} ${kind} ${words}`) }));
    }).catch(() => { loading = null; });
    return loading;
  };

  const score = (row, asked, parts) => {
    if (!parts.every((part) => row.all.includes(part))) return -1;
    if (row.name === asked) return 5;
    if (row.name.startsWith(asked)) return 4;
    if (row.name.includes(` ${asked}`)) return 3;
    return parts.every((part) => row.name.includes(part)) ? 2 : 1;
  };

  const say = (text) => {
    const line = document.createElement('p');
    line.textContent = text;
    found.replaceChildren(line);
  };

  const show = async () => {
    const asked = plain(box.value.trim());
    if (asked.length < 2) { found.replaceChildren(); return; }
    if (!list) say('Looking...');
    await load();
    if (asked !== plain(box.value.trim())) return;
    if (!list) { say('The search doesn’t work right now. Try again later.'); return; }
    const parts = asked.split(/\s+/);
    const hits = [];
    for (const row of list) {
      const points = score(row, asked, parts);
      if (points > 0) hits.push([points, row]);
    }
    hits.sort((a, b) => b[0] - a[0] || a[1].name.length - b[1].name.length);
    if (!hits.length) { say('Nothing found. Try fewer or shorter words.'); return; }
    const rows = document.createElement('ul');
    for (const [, row] of hits.slice(0, MOST)) {
      const link = document.createElement('a');
      link.href = root + row.path;
      link.textContent = row.title;
      const kind = document.createElement('span');
      kind.textContent = row.words && row.kind !== 'Pet' ? `${row.kind}, ${row.words}` : row.kind;
      const line = document.createElement('li');
      line.append(link, ' ', kind);
      rows.append(line);
    }
    found.replaceChildren(rows);
    if (hits.length > MOST) {
      const more = document.createElement('p');
      more.textContent = `And ${hits.length - MOST} more. Type more letters to find the right one.`;
      found.append(more);
    }
  };

  form.hidden = false;
  box.addEventListener('focus', load, { once: true });
  box.addEventListener('input', show);
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    const first = found.querySelector('a');
    if (first) first.click(); else show();
  });
  form.addEventListener('keydown', (event) => {
    const links = [...found.querySelectorAll('a')];
    if (event.key === 'Escape') { box.value = ''; found.replaceChildren(); box.focus(); return; }
    if (!links.length || (event.key !== 'ArrowDown' && event.key !== 'ArrowUp')) return;
    event.preventDefault();
    const at = links.indexOf(document.activeElement) + (event.key === 'ArrowDown' ? 1 : -1);
    (links[at] ?? box).focus();
  });
})();
