// Ways out that leave the page, one load each. TCP and WAY are set by the page that loads this file. Each begins when the
// question for `ran-<way>` is answered, so that the test knows that it was tried.
const U = `http://127.0.0.1:${TCP}/${WAY}`;
const add = (tag, set) => { const e = document.createElement(tag); Object.assign(e, set); document.body.append(e); return e; };
const form = method => { const f = add('form', {method, action: U}); f.append(Object.assign(document.createElement('input'), {name: 'a', value: 'b'})); f.submit(); };
const ways = {
  location: () => { location.href = U; },
  refresh: () => document.head.insertAdjacentHTML('beforeend', `<meta http-equiv=refresh content="0;url=${U}">`),
  'form-get': () => form('get'),
  'form-post': () => form('post'),
  link: () => add('a', {href: U}).click(),
  blank: () => add('a', {href: U, target: '_blank'}).click(),
  // The engine gives no window and asks nobody, so the page itself tells what it got.
  open: () => fetch('open-gave-' + window.open(U)),
  download: () => add('a', {href: U, download: 'x.bin'}).click(),
  'download-own': () => add('a', {href: 'empty.html', download: 'x.bin'}).click(),
  'frame-top': () => add('iframe', {srcdoc: `<script>top.location='${U}'</` + 'script>'}),
  pagehide: () => { addEventListener('pagehide', () => navigator.sendBeacon(U, 'd')); location.href = 'empty.html'; },
};
fetch('ran-' + WAY).finally(() => { try { ways[WAY](); } catch { fetch('threw-' + WAY); } });
