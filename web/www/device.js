// The device runs in here, away from the page's thread. One instance of the
// WebAssembly module is one running app. Starting another app throws the
// instance away, with all its memory, and starts from nothing.
'use strict';
const APK = 100, STORE = 1000;   // sources below 100 are packs, then the user's APKs, then the store
const src = {}, sync = new FileReaderSync(), dec = new TextDecoder(), enc = new TextEncoder();
let heard = false, cfg, module, ex = null, mem, ctx, W, H, timer = 0, running = false, next = null, frames = 0, busy = 0, saved = 0, now_ = '';
const chan = new MessageChannel();
chan.port1.onmessage = () => loop();
const post = (m, t) => postMessage(m, t || []);
const bytes = (p, n) => new Uint8Array(mem.buffer, p, n);
const str = (p, n) => dec.decode(bytes(p, n).slice());
const put = s => { const b = enc.encode(s), p = ex.alloc(b.length || 1); bytes(p, b.length).set(b); return [p, b.length]; };

// ---- one device in this browser ----
// The claim is a lock that belongs to this worker and goes with it, however that ends. A second tab says so and waits: it goes on as soon as the first one is closed.
const only = () => new Promise(go => {
  const t = setTimeout(() => post({ taken: 1 }), 500);
  navigator.locks.request('tinydroid', () => { clearTimeout(t); go(); return new Promise(() => { }); })
    // somebody else has taken it away
    .catch(() => { if (running) save(); post({ taken: 1 }); close(); });
});

// ---- the user's storage: pieces of one file on disk, or of memory if the browser gives no disk ----
const EXT = 65536, ram = [], enough = 512;
let disk = null, metas = [], seq = 0, ids = STORE, extents = 0, free = [], limbo = [], meta = null, root = null;
function each(s, off, n, f) { for (let at = 0; at < n;) { const o = (off + at) % EXT, k = Math.min(n - at, EXT - o); f(s.ext[Math.floor((off + at) / EXT)], o, k, at); at += k; } }
const crc = b => { let h = 0x811c9dc5; for (let i = 0; i < b.length; i++) h = Math.imul(h ^ b[i], 0x01000193); return h >>> 0; };
async function openDisk() {
  try {
    root = await navigator.storage.getDirectory();
    const open = async n => (await root.getFileHandle(n, { create: true })).createSyncAccessHandle();
    disk = await open('tinydroid.disk'); metas = [await open('tinydroid.meta0'), await open('tinydroid.meta1')];
    // the newer of the two directories that is complete
    for (const h of metas) {
      const n = h.getSize(); if (n < 16) continue;
      const b = new Uint8Array(n); h.read(b, { at: 0 });
      const [s, j, f, c] = new Uint32Array(b.buffer, 0, 4);
      if (16 + j + f !== n || crc(b.subarray(16)) !== c || s <= seq) continue;
      const t = JSON.parse(dec.decode(b.subarray(16, 16 + j)));
      if (t.v !== 1) continue;
      seq = s; ids = t.ids; extents = t.extents; free = t.free; meta = b.slice(16 + j);
      for (const k in src) if (+k >= STORE) delete src[k];
      for (const [k, size, ext] of t.files) src[k] = { size, ext };
    }
  } catch (e) { for (const h of [disk, ...metas]) h?.close(); disk = null; metas = []; meta = null; }
}
function commit(b) {
  meta = b;
  free.push(...limbo); limbo = [];
  if (!disk) return;
  const files = Object.keys(src).filter(k => +k >= STORE).map(k => [+k, src[k].size, src[k].ext]);
  const j = enc.encode(JSON.stringify({ v: 1, ids, extents, free, files })), o = new Uint8Array(16 + j.length + b.length);
  o.set(j, 16); o.set(b, 16 + j.length);
  new Uint32Array(o.buffer, 0, 4).set([++seq, j.length, b.length, crc(o.subarray(16))]);
  try { disk.flush(); const h = metas[seq % 2]; h.truncate(0); h.write(o, { at: 0 }); h.flush(); } catch (e) { post({ event: 'full' }); }
}

// ---- the user's APKs ----
const apks = new Map();         // guest path -> source
let napk = APK;
const guest = n => '/data/app/' + (n.replace(/\.apk$/i, '').replace(/[^\w.-]+/g, '_').slice(0, 60) || 'app') + '.apk';
async function loadApks() {
  if (!root) return;
  try { const d = await root.getDirectoryHandle('apk', { create: true }); for await (const [n, h] of d.entries()) { if (!n.endsWith('.apk')) continue; const f = await h.getFile(); apks.set('/data/app/' + n, napk); src[napk++] = { size: f.size, blob: f }; } } catch { }
}
async function keepApk(path, file) {
  // copy it, so that it is still here next time
  if (!root) return;
  const n = path.slice(10);
  try {
    const d = await root.getDirectoryHandle('apk', { create: true }), h = await d.getFileHandle(n + '.part', { create: true }), a = await h.createSyncAccessHandle();
    try { for (let o = 0; o < file.size; o += 4 << 20) { if (!apks.has(path)) return; a.write(new Uint8Array(await file.slice(o, o + (4 << 20)).arrayBuffer()), { at: o }); } a.flush(); } finally { a.close(); }
    if (h.move) await h.move(n);
  } catch { }
}

// ---- what the runtime asks for ----
function grab(url) { const x = new XMLHttpRequest(); x.open('GET', url, false); x.responseType = 'arraybuffer'; x.send(); return x.response; }
function read(id, off, p, n) {
  let s = src[id];
  if (!s && id < APK && cfg.packs[id]) { const b = grab(cfg.packs[id].url); s = src[id] = { size: b.byteLength, buf: new Uint8Array(b) }; }   // rare: not fetched yet
  if (!s) return -1;
  n = Math.min(n, s.size - off);
  if (n <= 0) return 0;
  if (s.ext) each(s, off, n, (e, o, k, at) => { if (disk) disk.read(bytes(p + at, k), { at: e * EXT + o }); else bytes(p + at, k).set(ram[e].subarray(o, o + k)); });
  else if (s.buf) bytes(p, n).set(s.buf.subarray(off, off + n));
  else bytes(p, n).set(new Uint8Array(sync.readAsArrayBuffer(s.blob.slice(off, off + n))));
  return n;
}
let turned = null;
const shape = (w, h) => { turned = null; if (ctx.canvas.width === w) return; ctx.canvas.width = w; ctx.canvas.height = h; post({ turned: [w, h] }); };
const env = {
  js_now: () => performance.now(),
  js_wall: () => Date.now(),
  js_random: (p, n) => { for (let i = 0; i < n; i += 65536) crypto.getRandomValues(bytes(p + i, Math.min(65536, n - i))); },
  js_log: (prio, p, n) => post({ log: str(p, n), prio }),
  js_event: (p, n) => {
    const e = str(p, n);
    if (e === 'home') next = ''; else if (e.startsWith('open ')) next = e.slice(5);
    else if (e.startsWith('removed ')) { const f = e.slice(8); delete src[apks.get(f)]; apks.delete(f); root?.getDirectoryHandle('apk').then(d => d.removeEntry(f.slice(10))).catch(() => { }); }
    // the device was turned: the canvas follows with the next picture
    if (e.startsWith('turned ')) { turned = e.slice(7).split(' ').map(Number); return; }
    post({ event: e, at: performance.now() });
  },
  js_audio: (p, n) => { const d = new Int16Array(mem.buffer, p, n).slice(); post({ pcm: d }, [d.buffer]); },
  js_show: (p, x, y, w, h, last) => { if (turned) shape(...turned); ctx.putImageData(new ImageData(new Uint8ClampedArray(mem.buffer, p, w * h * 4), w, h), x, y); frames += last; },
  js_over: (p, r, b, w, h) => { const px = w && new Uint8ClampedArray(mem.buffer, p, w * h * 4).slice(); post({ over: w ? { r, b, w, h, px } : 0 }); },
  js_read: read,
  js_size: id => src[id] ? src[id].size : 0,
  js_store_new: () => { src[ids] = { size: 0, ext: [] }; return ids++; },
  js_store_write: (id, off, p, n) => {
    const s = src[id];
    while (s.ext.length * EXT < off + n) s.ext.push(free.pop() ?? extents++);
    try { each(s, off, n, (e, o, k, at) => { if (disk) disk.write(bytes(p + at, k), { at: e * EXT + o }); else (ram[e] ||= new Uint8Array(EXT)).set(bytes(p + at, k), o); }); } catch { return -1; }
    s.size = Math.max(s.size, off + n);
    return n;
  },
  js_store_free: id => { if (src[id]) limbo.push(...src[id].ext); delete src[id]; },
  js_meta: p => { if (meta && p) bytes(p, meta.length).set(meta); return meta ? meta.length : 0; },
  js_commit: (p, n) => commit(bytes(p, n).slice()),
  js_keep: (p, n) => { const k = new Set(new Uint32Array(mem.buffer, p, n)); for (const i in src) if (+i >= STORE && !k.has(+i)) env.js_store_free(+i); },
};

// ---- running ----
function save() { try { ex.save(); } catch (e) { post({ event: 'dead ' + e }); } saved = performance.now(); }
function loop() {
  clearTimeout(timer); timer = 0;
  if (!running) return;
  const t = performance.now();
  let d;
  try { d = ex.step(8); } catch (e) { stop(); post({ event: 'dead ' + (e.stack || e) }); return; }
  busy += performance.now() - t;
  if (next !== null) { const n = next; next = null; save(); start(n); return; }
  if (d < 0) { save(); start(''); return; }
  if (d > 400 && t - saved > 6000) save();
  if (d < 1) chan.port2.postMessage(0); else timer = setTimeout(loop, Math.min(d, 1000));
}
function stop() { running = false; clearTimeout(timer); ex = null; mem = null; next = null; }
setInterval(() => {
  if (!running) return;
  const s = new Float64Array(mem.buffer, ex.stats(), 8);
  post({ stats: { used: s[0], linear: s[1], mapped: s[2], read: s[3], heap: s[4], classes: s[5], insns: s[6], threads: s[7], fps: frames, busy, disk: !!disk, stored: (extents - free.length - limbo.length) * EXT } });
  frames = 0; busy = 0;
}, 1000);
async function fetchPack(i, tell) {
  const s = src[i]; if (s) return s;
  const p = cfg.packs[i], r = await fetch(p.url), rd = r.body.getReader(), parts = []; let got = 0;
  if (!r.ok) throw new Error(p.url + ' ' + r.status);
  for (;;) { const { done, value } = await rd.read(); if (done) break; parts.push(value); got += value.length; if (tell) post({ load: got, of: p.size, what: i }); }
  const b = new Blob(parts);
  return src[i] ||= { size: b.size, blob: b };
}
// languages, time zone and clock of the browser
function here() { const o = Intl.DateTimeFormat(undefined, { hour: 'numeric' }).resolvedOptions(); return [navigator.languages.join(','), o.locale, o.timeZone, /h2[34]/.test(o.hourCycle) ? 24 : 12].join(' '); }
async function start(what) {
  stop();
  const path = what.split(' ')[0], k = cfg.apps[path];
  now_ = what;
  post({ starting: path });
  if (k && !src[k]) await fetchPack(k, true);
  // the start reads hundreds of small pieces: do that from memory, then let go of it
  const s0 = src[0];
  s0.buf ||= new Uint8Array(await s0.blob.arrayBuffer());
  const i = await WebAssembly.instantiate(module, { env });
  if (now_ !== what) return;
  ex = i.exports; mem = ex.memory;
  const t = performance.now();
  turned = [W, H];
  const r = ex.boot(W, H, cfg.dpi, cfg.level || 5, ...put(what), ...put([here(), ...[...apks].map(a => a[0] + ' ' + a[1])].join('\n')));
  post({ booted: r, ms: performance.now() - t, at: t, path });
  if (r) { stop(); return; }
  if (cfg.trace) ex.trace(cfg.trace);
  if (heard) ex.sound();
  running = true; saved = performance.now(); loop();
  setTimeout(() => { s0.buf = null; }, 4000);
}
const on = {
  async init(m) {
    cfg = m; const c = m.canvas; W = c.width; H = c.height;
    ctx = c.getContext('2d', { alpha: false });
    if (!navigator.locks) { post({ event: 'dead This page has to be opened over https, or from localhost on this computer.' }); return; }
    await only();
    if (!m.forget) { await openDisk(); await loadApks(); }
    const code = WebAssembly.compileStreaming(fetch(m.wasm)).catch(async () => WebAssembly.compile(await (await fetch(m.wasm)).arrayBuffer()));
    await fetchPack(0, true);
    module = await code;
    post({ ready: 1, disk: !!disk, apks: [...apks.keys()] });
    await start(m.open || '');
    fetchPack(1);
  },
  open(m) { if (running) save(); return start(m.what); },
  async add(m) {
    const p = guest(m.file.name), old = apks.get(p);
    if (old) delete src[old];
    apks.set(p, napk); src[napk++] = { size: m.file.size, blob: m.file };
    if (running) save();
    post({ added: p });
    await start('');
    keepApk(p, m.file);
  },
  async wipe() { stop(); for (const h of [disk, ...metas]) h?.close(); for (const n of ['tinydroid.disk', 'tinydroid.meta0', 'tinydroid.meta1', 'apk']) await root?.removeEntry(n, { recursive: true }).catch(() => { }); post({ wiped: 1 }); },
  touch(m) { if (running) { ex.touch(m.a, m.x, m.y); loop(); } },
  wheel(m) { if (running) { ex.wheel(m.x, m.y, m.dx, m.dy, m.notch); loop(); } },
  key(m) { if (running) { ex.key(m.a, m.code, m.meta || 0); loop(); } },
  text(m) { if (running) { ex.text(...put(m.s)); loop(); } },
  compose(m) { if (running) { ex.compose(...put(m.s)); loop(); } },
  quick(m) { if (running) { ex.quick(m.inch || 0, m.zoom || 1); loop(); } },
  spread(m) { if (running) { ex.spread(m.inch, m.zoom); loop(); } },
  save() { if (running) save(); },
  sound() { heard = true; if (running) ex.sound(); },
};
onmessage = e => Promise.resolve(on[e.data.t](e.data)).catch(x => post({ event: 'dead ' + (x.stack || x) }));
