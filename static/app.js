'use strict';

// ---------------------------------------------------------------- helpers

const $ = (id) => document.getElementById(id);
const number = (value) => Number(value).toLocaleString(LOCALE, { maximumFractionDigits: 2 });
const today = () => new Date().toLocaleDateString('sv');
const day = (iso) => new Date(iso + 'T00:00').toLocaleDateString(LOCALE, { day: 'numeric', month: 'short', year: 'numeric' });
const plural = (count, one, many) => t(`{n} ${count === 1 ? one : many}`, { n: number(count) });
// Bengali keyboards type ০-৯; article numbers are stored with 0-9.
const fold = (text) => text.trim().toUpperCase().replace(/[০-৯]/g, (digit) => digit.charCodeAt(0) - 0x9e6);
const sum = (list, key) => list.reduce((total, item) => total + Number(item[key]), 0);

const ICONS = {
  home: 'M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z',
  box: 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9',
  import: 'M12 3v12M7 10l5 5 5-5M4 20h16',
  chat: 'M4 5h16v11H9l-5 4z',
  clock: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2',
  user: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0',
  camera: 'M4 8h3l2-3h6l2 3h3v11H4zM12 16.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7',
  image: 'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4',
  send: 'M12 20V5M6 11l6-6 6 6',
};
for (const node of document.querySelectorAll('[data-icon]')) {
  node.setAttribute('aria-hidden', 'true');
  node.innerHTML = `<svg viewBox="0 0 24 24"><path d="${ICONS[node.dataset.icon]}"/></svg>`;
}

/** Fixed texts in `props` are translated here; texts holding values go through t() where they are built. */
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  for (const name of ['textContent', 'ariaLabel']) if (typeof props[name] === 'string') node[name] = t(props[name]);
  node.append(...children);
  return node;
}

const button = (textContent, onclick, className = '') => el('button', { type: 'button', textContent, onclick, className });

// Every request goes through here, so an ended session always lands on the sign-in page.
async function api(path, options) {
  const response = await fetch(path, options);
  if (response.status === 401) {
    location.replace('/login');
    throw new Error('Signed out.');
  }
  return response;
}

/** Sends JSON and throws the server's message if it refuses. */
async function send(method, path, body) {
  const response = await api(path, {
    method,
    headers: body && { 'Content-Type': 'application/json' },
    body: body && JSON.stringify(body),
  });
  // Something already deleted counts as deleted.
  if (!response.ok && !(method === 'DELETE' && response.status === 404)) {
    throw new Error(await response.text() || 'The server could not do that. Try again.');
  }
  return response;
}

function toast(text) {
  const node = el('div', { className: 'toast', textContent: text });
  $('toasts').replaceChildren(node);
  setTimeout(() => node.remove(), 4000);
}

function view(id, alt) {
  Object.assign($('viewer').querySelector('img'), { src: `/api/photos/${id}`, alt });
  $('viewer').showModal();
}

function photo(id, alt, className = '') {
  return el('img', { loading: 'lazy', alt, className, src: `/api/photos/${id}` });
}

function picture(product, className) {
  return product.photos.length
    ? photo(product.photos[0], t('Photo of {article}', { article: product.article_number }), className)
    : el('span', { className: `${className} none`, textContent: 'No photo' });
}

// Shrinks to 1024px JPEG so uploads and the database stay small.
async function shrink(file) {
  let bitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    throw new Error('That file could not be read as an image.');
  }
  const scale = Math.min(1, 1024 / Math.max(bitmap.width, bitmap.height));
  const canvas = el('canvas', { width: Math.round(bitmap.width * scale), height: Math.round(bitmap.height * scale) });
  const context = canvas.getContext('2d');
  context.fillStyle = '#fff';
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL('image/jpeg', 0.85);
}

// ---------------------------------------------------------------- dialog

/** Opens the dialog. `submit` may throw: its message is shown and the dialog stays open. */
function openDialog({ title, ok = 'Save', fields = [], submit }) {
  $('editor-title').textContent = t(title);
  $('editor-ok').textContent = t(ok);
  $('editor-error').textContent = '';
  $('editor-fields').replaceChildren(...fields);
  $('editor-form').onsubmit = async (event) => {
    event.preventDefault();
    $('editor-ok').disabled = true;
    $('editor-error').textContent = '';
    try {
      await submit();
      $('editor').close();
    } catch (error) {
      $('editor-error').textContent = t(error.message);
    } finally {
      $('editor-ok').disabled = false;
    }
  };
  $('editor').showModal();
}
$('editor-cancel').onclick = () => $('editor').close();

function field(label, props = {}, tag = 'input') {
  const input = el(tag, props);
  return [el('label', {}, t(label), input), input];
}

/** The browser's own file button is always in the browser's language, so this has its own. */
function photoField() {
  const name = el('span', { className: 'muted', textContent: 'No photo chosen' });
  const file = el('input', { type: 'file', accept: 'image/*', hidden: true });
  file.onchange = () => { name.textContent = file.files[0]?.name ?? t('No photo chosen'); };
  const row = el('div', { className: 'file' }, button('Choose photo', () => file.click()), name, file);
  return [el('div', { className: 'label' }, el('span', { textContent: 'Photo (optional)' }), row), file];
}

function priceFields(basisValue, priceValue) {
  const [basisLabel, basis] = field('Price is', {}, 'select');
  basis.append(new Option(t('Per piece'), 'unit_price'), new Option(t('For the whole batch'), 'total_price'));
  basis.value = basisValue;
  const [priceLabel, price] = field('Price', { type: 'number', min: 0, step: '0.01', required: true, inputMode: 'decimal', value: priceValue });
  return { basis, price, row: el('div', { className: 'pair' }, basisLabel, priceLabel) };
}

function addStock(articleNumber = '') {
  const known = el('datalist', { id: 'known-articles' }, ...products.map((p) => new Option(p.article_number)));
  const [articleLabel, article] = field('Article number', { required: true, maxLength: 100, value: articleNumber, autocomplete: 'off' });
  article.setAttribute('list', 'known-articles');
  const [quantityLabel, quantity] = field('Quantity (pieces)', { type: 'number', min: 1, step: 1, required: true, inputMode: 'numeric' });
  const [dateLabel, date] = field('Imported on', { type: 'date', required: true, value: today() });
  const { basis, price, row } = priceFields('unit_price', '');
  const other = el('p', { className: 'muted' });
  const work = () => {
    const [q, p] = [Number(quantity.value), Number(price.value)];
    other.textContent = q > 0 && price.value !== ''
      ? (basis.value === 'unit_price' ? t('Whole batch: {price}', { price: number(q * p) }) : t('Per piece: {price}', { price: number(p / q) })) : '';
  };
  for (const input of [quantity, price, basis]) input.oninput = work;
  const [fileLabel, file] = photoField();
  openDialog({
    title: 'Add stock',
    fields: [known, articleLabel, el('div', { className: 'pair' }, quantityLabel, dateLabel), row, other, fileLabel],
    async submit() {
      const image = file.files[0] ? await shrink(file.files[0]) : null;
      const response = await send('POST', '/api/batches', {
        today: today(), article_number: article.value, quantity: Number(quantity.value),
        [basis.value]: price.value, imported_on: date.value, image,
      });
      const saved = await response.json();
      await refresh();
      toast(t(saved.new_product ? 'Saved {pieces} of {article} (new product)' : 'Saved {pieces} of {article}',
        { pieces: plural(saved.quantity, 'piece', 'pieces'), article: saved.article_number }));
    },
  });
}
for (const node of document.querySelectorAll('[data-add]')) node.onclick = () => addStock();

function editImport(product, batch) {
  const [quantityLabel, quantity] = field('Quantity (pieces)', { type: 'number', min: 1, step: 1, required: true, value: batch.quantity });
  const [dateLabel, date] = field('Imported on', { type: 'date', required: true, value: batch.imported_on });
  const { basis, price, row } = priceFields(`${batch.basis}_price`, batch[`${batch.basis}_price`]);
  basis.onchange = () => { price.value = batch[basis.value]; };
  openDialog({
    title: t('Edit import of {article}', { article: product.article_number }),
    fields: [el('div', { className: 'pair' }, quantityLabel, dateLabel), row, el('span', { className: 'id', textContent: `${t('Import ID {id}', { id: batch.batch_id })} · ${t('Price ID {id}', { id: batch.price_id })}` })],
    async submit() {
      await change('PATCH', 'batches', batch.batch_id, { quantity: Number(quantity.value), imported_on: date.value, [basis.value]: price.value });
      toast('Import updated');
    },
  });
}

function deleteImport(product, batch) {
  const last = product.batches.length === 1;
  openDialog({
    title: t('Delete this import of {article}?', { article: product.article_number }),
    ok: 'Delete',
    fields: [el('p', { textContent: t('{pieces} from {date}. This cannot be undone.', { pieces: plural(batch.quantity, 'piece', 'pieces'), date: day(batch.imported_on) }) +
      (last ? ` ${t('It is the only import, so the product and its photos are deleted too.')}` : '') })],
    async submit() {
      await change('DELETE', 'batches', batch.batch_id);
      toast('Import deleted');
    },
  });
}

function renameProduct(product) {
  const [label, input] = field('Article number', { required: true, maxLength: 100, value: product.article_number });
  openDialog({
    title: 'Change article',
    fields: [label, el('p', { className: 'muted', textContent: 'Its imports, prices and photos stay with it.' })],
    async submit() {
      await change('PATCH', 'products', product.id, { article_number: input.value });
      toast('Article changed');
    },
  });
}

function deletePhoto(product, id) {
  openDialog({
    title: t('Delete this photo of {article}?', { article: product.article_number }),
    ok: 'Delete',
    fields: [photo(id, '', 'thumb')],
    async submit() {
      await change('DELETE', 'photos', id);
      toast('Photo deleted');
    },
  });
}

/** Changes a record, tells the assistant's history about it, and reloads the figures. */
async function change(method, kind, id, body) {
  await send(method, `/api/${kind}/${id}`, body);
  if (turns.length) {
    turns.push({ role: 'assistant', text: `[${method === 'DELETE' ? 'deleted' : 'edited'} by the user: ${kind} ${id} ${body ? JSON.stringify(body) : ''}]` });
  }
  await refresh();
}

// ---------------------------------------------------------------- data

let products = [];
let loaded = false;
const allImports = () => products.flatMap((product) => product.batches.map((batch) => ({ ...batch, product })));

async function refresh() {
  try {
    const response = await api('/api/inventory');
    if (!response.ok) throw new Error();
    products = await response.json();
    loaded = true;
    $('problem').hidden = true;
  } catch {
    $('problem').hidden = false;
    $('problem').firstElementChild.textContent = t(loaded
      ? 'Could not reload the inventory. These figures may be out of date.' : 'Could not load the inventory.');
  }
  render();
}
$('retry').onclick = refresh;

// ---------------------------------------------------------------- pages

const TITLES = { dashboard: 'Dashboard', products: 'Products', product: 'Product', imports: 'Imports', activity: 'Activity', assistant: 'Assistant', account: 'Account' };

function route() {
  const [path, query] = location.hash.replace(/^#\/?/, '').split('?');
  const [name, id] = path.split('/');
  if (name === 'products' && id) return { name: 'product', id: Number(id) };
  return { name: TITLES[name] && name !== 'product' ? name : 'dashboard', query: new URLSearchParams(query) };
}

function render() {
  const { name, id } = route();
  if (!loaded && !['activity', 'assistant', 'account'].includes(name)) return;
  ({ dashboard: renderDashboard, products: renderProducts, product: () => renderProduct(id), imports: renderImports, activity: () => loadActivity() }[name] || (() => {}))();
}

function navigate() {
  const { name, query } = route();
  for (const section of document.querySelectorAll('[data-view]')) section.hidden = section.dataset.view !== name;
  for (const link of document.querySelectorAll('[data-nav]')) {
    if (link.dataset.nav === (name === 'product' ? 'products' : name)) link.setAttribute('aria-current', 'page');
    else link.removeAttribute('aria-current');
  }
  if (query?.has('photos')) $('product-photos').value = query.get('photos');
  document.title = `${t(TITLES[name])} · Counter`;
  shownPhoto = null;
  render();
  scrollTo(0, 0);
}
window.addEventListener('hashchange', () => { navigate(); $('main').focus({ preventScroll: true }); });

function kpi(label, value, note = '') {
  return el('div', { className: 'kpi' }, el('span', { textContent: label }), el('b', { textContent: value }), el('span', { textContent: note }));
}

function emptyState(text, action) {
  return el('div', { className: 'empty' }, el('p', { textContent: text }), ...(action ? [action] : []));
}

function table(headings, rows) {
  const head = headings.map((h) => el('th', { scope: 'col', className: h.num ? 'num' : '', textContent: h.text }));
  return el('table', {}, el('thead', {}, el('tr', {}, ...head)), el('tbody', {}, ...rows));
}

function cell(label, content, className = '') {
  const td = el('td', { className }, content);
  if (label) td.dataset.label = t(label);
  return td;
}

function importTable(imports, { article = true, actions = true } = {}) {
  return table(
    [...(article ? [{ text: 'Article' }] : []), { text: 'Imported on' }, { text: 'Quantity', num: true }, { text: 'Per piece', num: true }, { text: 'Total', num: true }, ...(actions ? [{ text: '' }] : [])],
    imports.map((b) => el('tr', {},
      ...(article ? [cell('', el('a', { href: `#/products/${b.product.id}` }, el('strong', { textContent: b.product.article_number })), 'wide')] : []),
      cell('Imported on', day(b.imported_on), 'date'),
      cell('Quantity', number(b.quantity), 'num'),
      cell('Per piece', number(b.unit_price), 'num'),
      cell('Total', number(b.total_price), 'num'),
      ...(actions ? [cell('', el('div', { className: 'buttons' },
        button('Edit', () => editImport(b.product, b), 'small'),
        button('Delete', () => deleteImport(b.product, b), 'small')), 'wide')] : []))));
}

function renderDashboard() {
  const imports = allImports();
  const month = today().slice(0, 7);
  const thisMonth = imports.filter((b) => b.imported_on.startsWith(month));
  $('kpis').replaceChildren(
    kpi('Products', number(products.length)),
    kpi('Pieces', number(sum(products, 'total_quantity'))),
    kpi('Total cost', number(sum(products, 'total_cost'))),
    kpi('Cost this month', number(sum(thisMonth, 'total_price'))));

  renderChart(imports);
  loadRecent();

  const missing = products.filter((p) => !p.photos.length);
  $('missing-all').hidden = !missing.length;
  $('missing').replaceChildren(...(missing.length
    ? [el('p', { className: 'muted', textContent: t(missing.length === 1 ? 'One product has no photo, so photo search cannot find it.'
      : '{n} products have no photo, so photo search cannot find them.', { n: number(missing.length) }) }),
      el('ul', { className: 'rows' }, ...missing.slice(0, 4).map((p) => el('li', {}, el('a', { href: `#/products/${p.id}` }, el('strong', { textContent: p.article_number }), plural(p.total_quantity, 'piece', 'pieces')))))]
    : [el('p', { className: 'muted', textContent: products.length ? 'Every product has a photo.' : 'Products without a photo are listed here.' })]));

  const latest = imports.sort((a, b) => b.batch_id - a.batch_id).slice(0, 6);
  $('latest').className = 'flat';
  $('latest').replaceChildren(latest.length ? importTable(latest, { actions: false }) : emptyState('No stock recorded yet.', button('Add your first stock', () => addStock(), 'primary')));
}

function renderChart(imports) {
  const now = new Date();
  const months = Array.from({ length: 12 }, (_, i) => {
    const date = new Date(now.getFullYear(), now.getMonth() - 11 + i, 1);
    const mine = imports.filter((b) => b.imported_on.startsWith(date.toLocaleDateString('sv').slice(0, 7)));
    return { date, cost: sum(mine, 'total_price'), pieces: sum(mine, 'quantity') };
  });
  const highest = Math.max(...months.map((m) => m.cost));
  if (!highest) return $('chart').replaceChildren(emptyState('Nothing imported in the last 12 months.'));
  // A round step that gives two to five steps.
  const power = 10 ** Math.floor(Math.log10(highest / 2));
  const step = [1, 2, 5, 10].map((n) => n * power).findLast((s) => highest / s >= 2) || power;
  const top = Math.ceil(highest / step) * step;
  const short = new Intl.NumberFormat(LOCALE, { notation: 'compact', maximumFractionDigits: 1 });
  const lines = [];
  for (let value = 0; value <= top + step / 2; value += step) {
    const line = el('div', { className: 'grid-line' }, el('span', { textContent: short.format(value) }));
    line.style.bottom = `calc(1.5rem + (100% - 2.25rem) * ${value / top})`;
    lines.push(line);
  }
  const bars = months.map((m) => {
    const name = m.date.toLocaleDateString(LOCALE, { month: 'long', year: 'numeric' });
    const text = `${name}: ${number(m.cost)}, ${plural(m.pieces, 'piece', 'pieces')}`;
    const fill = el('i');
    fill.style.height = `${(m.cost / top) * 100}%`;
    const bar = el('div', { className: 'bar', tabIndex: 0, role: 'img', ariaLabel: text }, fill,
      el('span', { textContent: m.date.toLocaleDateString(LOCALE, { month: 'short' }) }), el('div', { className: 'tip', textContent: text }));
    return bar;
  });
  $('chart').replaceChildren(...lines, el('div', { className: 'bars' }, ...bars));
}

const SORTS = {
  article: (a, b) => a.article_number.localeCompare(b.article_number, undefined, { numeric: true }),
  recent: (a, b) => b.last_imported_on.localeCompare(a.last_imported_on),
  quantity: (a, b) => b.total_quantity - a.total_quantity,
  low: (a, b) => a.total_quantity - b.total_quantity,
  cost: (a, b) => b.total_cost - a.total_cost,
};
let layout = localStorage.getItem('layout') || 'grid';

function shownProducts() {
  const wanted = fold($('product-search').value);
  return products
    .filter((p) => p.article_number.includes(wanted) && ($('product-photos').value !== 'none' || !p.photos.length))
    .sort(SORTS[$('product-sort').value]);
}

function renderProducts() {
  for (const node of document.querySelectorAll('[data-layout]')) node.setAttribute('aria-pressed', node.dataset.layout === layout);
  const shown = shownProducts();
  $('product-count').textContent = products.length ? `${plural(shown.length, 'product', 'products')}, ${plural(sum(shown, 'total_quantity'), 'piece', 'pieces')}` : '';
  if (!shown.length) {
    return $('product-list').replaceChildren(products.length
      ? emptyState('No product matches these filters.', button('Clear filters', () => { $('product-search').value = ''; $('product-photos').value = ''; renderProducts(); }))
      : emptyState('No products yet. Adding stock creates them.', button('Add stock', () => addStock(), 'primary')));
  }
  if (layout === 'grid') {
    return $('product-list').replaceChildren(el('div', { className: 'products' }, ...shown.map((p) =>
      el('a', { className: 'product-card', href: `#/products/${p.id}` }, picture(p, 'picture'),
        el('div', {}, el('strong', { textContent: p.article_number }), plural(p.total_quantity, 'piece', 'pieces'),
          el('span', { className: 'muted', textContent: t('{price} per piece', { price: number(p.avg_unit_price) }) }))))));
  }
  const rows = shown.map((p) => el('tr', {},
    cell('', el('a', { href: `#/products/${p.id}` }, picture(p, 'picture thumb'))),
    cell('', el('a', { href: `#/products/${p.id}` }, el('strong', { textContent: p.article_number })), 'name'),
    cell('Pieces', number(p.total_quantity), 'num'),
    cell('Average', number(p.avg_unit_price), 'num'),
    cell('Total cost', number(p.total_cost), 'num'),
    cell('Last import', day(p.last_imported_on), 'date')));
  $('product-list').replaceChildren(el('div', { className: 'panel' }, table(
    [{ text: 'Photo' }, { text: 'Article' }, { text: 'Pieces', num: true }, { text: 'Average price', num: true }, { text: 'Total cost', num: true }, { text: 'Last import' }], rows)));
}
for (const id of ['product-search', 'product-photos', 'product-sort']) $(id).oninput = renderProducts;
for (const node of document.querySelectorAll('[data-layout]')) {
  node.onclick = () => { layout = node.dataset.layout; localStorage.setItem('layout', layout); renderProducts(); };
}

let shownPhoto = null;

function renderProduct(id) {
  const product = products.find((p) => p.id === id);
  if (!product) {
    return $('product').replaceChildren(emptyState('This product does not exist, or its last import was deleted.', el('a', { href: '#/products', textContent: 'Back to products' })));
  }
  document.title = `${product.article_number} · Counter`;
  if (!product.photos.includes(shownPhoto)) shownPhoto = product.photos[0] ?? null;

  const upload = el('input', { type: 'file', accept: 'image/*', hidden: true });
  const add = button('Add photo', () => upload.click());
  upload.onchange = async () => {
    if (!upload.files[0]) return;
    add.disabled = true;
    add.textContent = t('Saving photo…');
    try {
      const response = await send('POST', `/api/products/${id}/photos`, { image: await shrink(upload.files[0]) });
      shownPhoto = (await response.json()).photo_id;
      toast('Photo added');
    } catch (error) {
      toast(error.message);
    }
    refresh();
  };
  const alt = t('Photo of {article}', { article: product.article_number });
  const main = shownPhoto
    ? [el('button', { type: 'button', className: 'plain', ariaLabel: 'Enlarge photo', onclick: () => view(shownPhoto, alt) }, photo(shownPhoto, alt, 'picture'))]
    : [el('span', { className: 'picture none', textContent: 'No photo yet' })];
  const thumbs = product.photos.length < 2 ? [] : [el('div', { className: 'thumbs' }, ...product.photos.map((photoId, i) => {
    const thumb = el('button', { type: 'button', className: 'plain', ariaLabel: t('Photo {n}', { n: number(i + 1) }), onclick: () => { shownPhoto = photoId; renderProduct(id); } }, photo(photoId, '', 'picture thumb'));
    thumb.setAttribute('aria-pressed', photoId === shownPhoto);
    return thumb;
  }))];
  const gallery = el('div', { className: 'panel gallery' }, ...main, ...thumbs,
    ...(shownPhoto ? [el('span', { className: 'id', textContent: t('Photo ID {id}', { id: shownPhoto }) })] : []),
    el('div', { className: 'buttons' }, add, upload, ...(shownPhoto ? [button('Delete photo', () => deletePhoto(product, shownPhoto))] : [])),
    el('p', { className: 'muted', textContent: 'Photos from several angles make photo search more reliable.' }));

  $('product').replaceChildren(el('div', { className: 'stack' },
    el('div', { className: 'head' },
      el('div', {}, el('a', { href: '#/products', textContent: 'Products' }), el('h1', { textContent: product.article_number }), el('span', { className: 'id', textContent: t('Record ID {id}', { id: product.id }) })),
      el('div', { className: 'buttons' }, button('Activity', () => { location.hash = `#/activity?product=${id}`; }), button('Change article', () => renameProduct(product)), button('Add stock', () => addStock(product.article_number), 'primary'))),
    el('div', { className: 'detail' }, gallery, el('div', { className: 'stack' },
      el('div', { className: 'kpis' },
        kpi('Pieces', number(product.total_quantity)),
        kpi('Average price', number(product.avg_unit_price)),
        kpi('Total cost', number(product.total_cost))),
      el('div', { className: 'panel' }, el('div', { className: 'panel-head' }, el('h2', { textContent: 'Import history' })),
        el('div', { className: 'flat' }, importTable(product.batches.map((b) => ({ ...b, product })), { article: false })))))));
}

function shownImports() {
  const wanted = fold($('import-search').value);
  const [from, to] = [$('import-from').value, $('import-to').value];
  return allImports()
    .filter((b) => b.product.article_number.includes(wanted) && (!from || b.imported_on >= from) && (!to || b.imported_on <= to))
    .sort((a, b) => b.imported_on.localeCompare(a.imported_on) || b.batch_id - a.batch_id);
}

function renderImports() {
  const shown = shownImports();
  $('import-count').textContent = shown.length
    ? `${plural(shown.length, 'import', 'imports')}, ${plural(sum(shown, 'quantity'), 'piece', 'pieces')}, ${t('total cost {price}', { price: number(sum(shown, 'total_price')) })}` : '';
  $('import-list').replaceChildren(shown.length ? importTable(shown) : products.length
    ? emptyState('No import matches these filters.', button('Clear filters', () => { for (const id of ['import-search', 'import-from', 'import-to']) $(id).value = ''; renderImports(); }))
    : emptyState('No imports yet.', button('Add stock', () => addStock(), 'primary')));
}
for (const id of ['import-search', 'import-from', 'import-to']) $(id).oninput = renderImports;

// ---------------------------------------------------------------- activity

const ACTIONS = {
  import_added: '{who} added an import of {article}', import_edited: '{who} edited an import of {article}', import_deleted: '{who} deleted an import of {article}',
  article_renamed: '{who} changed the article number of {article}', photo_added: '{who} added a photo to {article}', photo_deleted: '{who} deleted a photo of {article}',
  account_signed_in: '{who} signed in', account_signed_out: '{who} signed out', account_password_changed: '{who} changed their password',
  account_sign_in_failed: 'Failed sign-in as {who}', assistant_asked: '{who} wrote to the assistant',
  export_products: '{who} exported the products', export_imports: '{who} exported the imports',
};
const VALUES = {
  article_number: ['Article number', String], quantity: ['Quantity', number], unit_price: ['Per piece', number],
  total_price: ['Total', number], imported_on: ['Imported on', day],
};

/** One line for each value: "Quantity 12 → 15" for a change, "Quantity 12" when added or deleted. */
function describe({ action, via, details: { before = {}, after = {} } }) {
  const lines = Object.entries(VALUES).flatMap(([key, [label, show]]) => {
    const [old, now] = [before[key], after[key]];
    if (old === now || (old ?? now) === undefined) return [];
    return [`${t(label)} ${[old, now].filter((v) => v !== undefined).map(show).join(' → ')}`];
  });
  const [photoId, batchId] = ['photo_id', 'batch_id'].map((key) => after[key] ?? before[key]);
  if (action === 'import_added' && after.new_product) lines.push(t('New product'));
  if (after.product_deleted) lines.push(t('Product deleted too'), ...(before.photos ? [plural(before.photos, 'photo', 'photos')] : []));
  if (after.message) lines.push(`“${after.message}”`);
  if (after.with_photo) lines.push(t('With a photo'));
  if (photoId) lines.push(t('Photo ID {id}', { id: photoId }));
  if (batchId) lines.push(t('Import ID {id}', { id: batchId }));
  if (via === 'assistant') lines.push(t('Through the assistant'));
  return lines.join(' · ');
}

/** Browsers write AM and PM in Bengali text too; Bengali puts the part of the day first: দুপুর ১:০৭. */
const moment = (date) => (LANG === 'bn'
  ? date.toLocaleString(LOCALE, { day: 'numeric', month: 'short', year: 'numeric', hour: 'numeric', minute: '2-digit', dayPeriod: 'short' }).replace(/(\S+)\s(\S+)$/, '$2 $1')
  : date.toLocaleString(LOCALE, { dateStyle: 'medium', timeStyle: 'short' }));

function activityItem(entry) {
  const exists = products.some((p) => p.id === entry.product_id);
  const article = entry.article_number ?? '';
  const sentence = phrase(ACTIONS[entry.action] ?? `{who} ${entry.action}`, {
    who: el('strong', { textContent: entry.username }),
    article: exists ? el('a', { href: `#/products/${entry.product_id}`, textContent: article }) : article,
  });
  const details = describe(entry);
  return el('li', {},
    el('div', { className: 'what' }, el('div', {}, ...sentence), ...(details ? [el('div', { className: 'muted', textContent: details })] : [])),
    el('time', { className: 'muted', dateTime: entry.happened_at, textContent: moment(new Date(entry.happened_at)) }));
}

async function loadRecent() {
  try {
    const entries = await (await send('GET', '/api/activity')).json();
    $('recent').replaceChildren(entries.length
      ? el('ul', { className: 'feed' }, ...entries.slice(0, 5).map(activityItem)) : el('p', { className: 'muted', textContent: 'Nothing yet.' }));
  } catch {
    $('recent').replaceChildren(el('p', { className: 'muted', textContent: 'Could not load the activity.' }));
  }
}

let activityLoad = 0;
async function loadActivity(before) {
  const load = ++activityLoad;
  const product = route().query?.get('product');
  const wanted = { before, product, search: fold($('activity-search').value), kind: $('activity-kind').value };
  const query = new URLSearchParams(Object.entries(wanted).filter(([, value]) => value));
  let entries;
  try {
    entries = await (await send('GET', `/api/activity?${query}`)).json();
  } catch {
    if (load === activityLoad) $('activity-list').replaceChildren(emptyState('Could not load the activity.', button('Try again', () => loadActivity())));
    return;
  }
  // A newer search has started since.
  if (load !== activityLoad) return;
  const name = products.find((p) => p.id === Number(product))?.article_number ?? t('article {id}', { id: product });
  $('activity-product').hidden = !product;
  $('activity-product').replaceChildren(`${t('Changes to {article}.', { article: name })} `, el('a', { href: '#/activity', textContent: 'Show all activity' }));
  const items = entries.map(activityItem);
  if (before) $('activity-list').firstElementChild.append(...items);
  else {
    $('activity-list').replaceChildren(items.length
      ? el('ul', { className: 'feed' }, ...items)
      : emptyState('No activity found.'));
  }
  $('activity-more').hidden = entries.length < 50;
  $('activity-more').onclick = () => loadActivity(entries.at(-1).id);
}
for (const id of ['activity-search', 'activity-kind']) $(id).oninput = () => loadActivity();

// ---------------------------------------------------------------- export

function download(name, headings, rows) {
  // A leading = + - @ would run as a formula in Excel, so text gets a quote in front.
  const safe = (value) => (typeof value === 'string' && /^[=+\-@\t\r]/.test(value) ? `'${value}` : value);
  const line = (values) => values.map((v) => `"${String(safe(v)).replaceAll('"', '""')}"`).join(',');
  // The byte order mark makes Excel read it as UTF-8.
  const blob = new Blob(['\ufeff' + [headings.map((h) => t(h)), ...rows].map(line).join('\r\n')], { type: 'text/csv' });
  const link = el('a', { href: URL.createObjectURL(blob), download: `${name}-${today()}.csv` });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
async function exportList(name, headings, rows) {
  try {
    await send('POST', `/api/exports/${name}`);
    download(name, headings, rows);
  } catch (error) {
    toast(error.message);
  }
}
$('export-products').onclick = () => exportList('products',
  ['Article ID', 'Article number', 'Pieces', 'Average price', 'Total cost', 'Last import', 'Photos'],
  shownProducts().map((p) => [p.id, p.article_number, p.total_quantity, p.avg_unit_price, p.total_cost, p.last_imported_on, p.photos.length]));
$('export-imports').onclick = () => exportList('imports',
  ['Import ID', 'Price ID', 'Article ID', 'Article number', 'Imported on', 'Pieces', 'Price per piece', 'Total price'],
  shownImports().map((b) => [b.batch_id, b.price_id, b.product.id, b.product.article_number, b.imported_on, b.quantity, b.unit_price, b.total_price]));

// ---------------------------------------------------------------- assistant

const turns = [];
let attached = null;
const EXAMPLES = ['12 pieces of A-100 came in, total 3000', 'What did we import this month?', 'Which product has the most pieces?'];

function say(kind, ...content) {
  $('log').querySelector('.start')?.remove();
  const node = el('div', { className: `msg ${kind}` }, ...content);
  $('log').append(node);
  $('log').scrollTop = $('log').scrollHeight;
  return node;
}

function startChat() {
  turns.length = 0;
  attach(null);
  $('log').replaceChildren(el('div', { className: 'start' },
    el('h2', { textContent: 'Record stock or find a product' }),
    el('p', { className: 'muted', textContent: 'Say what came in with its article number, quantity and price. Or add a photo to find out which product it is.' }),
    el('div', { className: 'buttons' }, ...EXAMPLES.map((text) => button(text, () => { $('text').value = t(text); $('text').focus(); }, 'small')))));
}
$('new-chat').onclick = () => { if (!$('send').disabled) startChat(); };

function attach(dataUrl) {
  attached = dataUrl;
  $('preview').hidden = !dataUrl;
  if (dataUrl) $('preview').querySelector('img').src = dataUrl;
  $('file').value = '';
  $('camera').value = '';
}
const attachFile = (file) => shrink(file).then(attach, (error) => toast(error.message));
const imageIn = (files) => [...files].find((f) => f.type.startsWith('image/'));

// Some Android pickers offer no camera, so it has its own button.
$('shoot').onclick = () => $('camera').click();
$('attach').onclick = () => $('file').click();
for (const input of [$('file'), $('camera')]) input.onchange = () => input.files[0] && attachFile(input.files[0]);
$('remove-photo').onclick = () => attach(null);
document.addEventListener('paste', (event) => {
  const file = route().name === 'assistant' && imageIn(event.clipboardData.files);
  if (file) { event.preventDefault(); attachFile(file); }
});
$('chat').addEventListener('dragover', (event) => { event.preventDefault(); $('chat').classList.add('dragging'); });
$('chat').addEventListener('dragleave', (event) => { if (!$('chat').contains(event.relatedTarget)) $('chat').classList.remove('dragging'); });
$('chat').addEventListener('drop', (event) => {
  event.preventDefault();
  $('chat').classList.remove('dragging');
  const file = imageIn(event.dataTransfer.files);
  if (file) attachFile(file);
});
$('text').addEventListener('keydown', (event) => {
  if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) { event.preventDefault(); $('composer').requestSubmit(); }
});

function savedCard(item) {
  const line = (i) => `${plural(i.quantity, 'piece', 'pieces')} × ${number(i.unit_price)} = ${number(i.total_price)}, ${day(i.imported_on)}`;
  const article = item.article_number;
  let text;
  let revert;
  if (item.before) {
    const { before } = item;
    const kept = `${before.basis}_price`;
    text = t('Updated {article}: {now} (was {before})', { article, now: line(item), before: line(before) });
    revert = () => change('PATCH', 'batches', item.batch_id, { quantity: before.quantity, imported_on: before.imported_on, [kept]: before[kept] });
  } else if (item.renamed_from) {
    text = t('Renamed {from} to {article}', { from: item.renamed_from, article });
    revert = () => change('PATCH', 'products', item.product_id, { article_number: item.renamed_from });
  } else {
    text = item.batch_id
      ? t(item.new_product ? 'Saved {article}: {now} (new product)' : 'Saved {article}: {now}', { article, now: line(item) })
      : t('Added a photo to {article}', { article });
    revert = async () => {
      if (item.photo_id) await change('DELETE', 'photos', item.photo_id);
      if (item.batch_id) await change('DELETE', 'batches', item.batch_id);
    };
  }
  const undo = button('Undo', async () => {
    undo.disabled = true;
    try {
      await revert();
      undo.replaceWith(t('Undone'));
    } catch (error) {
      undo.disabled = false;
      toast(error.message);
    }
  }, 'small');
  // A saved photo is shown so a wrong one is noticed and undone.
  say('saved', `${text} `, undo, ...(item.photo_id ? [photo(item.photo_id, t('Photo saved to {article}', { article }))] : []));
}

function savedNote(s) {
  if (s.renamed_from) return `\n[saved: ${s.renamed_from} renamed to ${s.article_number}]`;
  if (!s.batch_id) return `\n[saved: photo added to ${s.article_number}]`;
  return `\n[saved: batch ${s.batch_id}${s.before ? ' corrected' : ''}, ${s.article_number}, ${s.quantity} pieces, total ${s.total_price}, ${s.imported_on}]`;
}

function matchCard(matches) {
  const choices = matches.map((m) => {
    const choice = button('', () => {
      if ($('send').disabled) return;
      $('text').value = `${t('It is {article}.', { article: m.article_number })} ${$('text').value}`.trim();
      $('composer').requestSubmit();
    });
    choice.append(...(m.photo_id ? [photo(m.photo_id, '')] : []), `${m.article_number} (${number(m.total_quantity)})`);
    return choice;
  });
  say('', t('Tap the right one:'), el('div', { className: 'matches' }, ...choices));
}

$('composer').onsubmit = async (event) => {
  event.preventDefault();
  const text = $('text').value.trim();
  const image = attached;
  if ((!text && !image) || $('send').disabled) return;

  const message = { role: 'user', text, image };
  turns.push(message);
  const bubble = say('user', text, ...(image ? [el('img', { src: image, alt: t('Attached photo') })] : []));
  $('text').value = '';
  attach(null);
  $('send').disabled = true;
  const waiting = say('waiting', t('Working…'));

  try {
    // A photo goes with its own message and the next one (to answer a question), no further.
    const withPhoto = turns.filter((m) => m.role === 'user').slice(-2).findLast((m) => m.image);
    const response = await send('POST', '/api/chat', {
      today: today(),
      bengali: LANG === 'bn',
      messages: turns.map((m) => (m === withPhoto ? m : { role: m.role, text: m.text })),
    });
    const { reply, saved, matches } = await response.json();
    waiting.remove();
    say('', reply);
    saved.forEach(savedCard);
    if (matches.length && !saved.length) matchCard(matches);
    turns.push({ role: 'assistant', text: reply + saved.map(savedNote).join('') });
    // Once something is saved, the photo must not reach the next product.
    if (saved.length) turns.forEach((m) => delete m.image);
  } catch (error) {
    waiting.remove();
    turns.splice(turns.indexOf(message), 1);
    bubble.classList.add('failed');
    say('bad', t('No answer: {problem} Check Imports before sending it again.', { problem: t(error.message) }));
    $('text').value = text;
    attach(image);
  } finally {
    $('send').disabled = false;
    refresh();
  }
};

// ---------------------------------------------------------------- account

$('logout').onclick = async () => {
  await send('POST', '/api/logout').catch((error) => toast(error.message));
  location.replace('/login');
};

$('password-form').onsubmit = async (event) => {
  event.preventDefault();
  $('password-error').textContent = '';
  try {
    await send('POST', '/api/password', { current: $('current-password').value, new: $('new-password').value });
    $('password-form').reset();
    toast('Password changed');
  } catch (error) {
    $('password-error').textContent = t(error.message);
  }
};

// Chrome offers installing only over HTTPS; the panel shows when it does.
let installPrompt = null;
window.addEventListener('beforeinstallprompt', (event) => {
  event.preventDefault();
  installPrompt = event;
  $('install-panel').hidden = false;
});
window.addEventListener('appinstalled', () => { $('install-panel').hidden = true; });
$('install').onclick = async () => {
  $('install-panel').hidden = true;
  await installPrompt.prompt();
};

// ---------------------------------------------------------------- start

startChat();
navigate();
refresh();
api('/api/me').then((r) => r.json()).then(({ username }) => {
  for (const node of document.querySelectorAll('[data-username]')) node.textContent = username;
  document.querySelector('[data-username-field]').value = username;
});
