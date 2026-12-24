'use strict';

const icons = {
  library:'<path d="M4 5v14M9 5v14M14 6l5-1 3 13-5 1z"/>',
  album:'<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2"/><path d="M5.5 12a6.5 6.5 0 0 1 6.5-6.5"/>',
  artist:'<circle cx="12" cy="8" r="4"/><path d="M4 21v-2a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v2"/>',
  heart:'<path d="M20.8 4.7a5.3 5.3 0 0 0-7.5 0L12 6l-1.3-1.3a5.3 5.3 0 0 0-7.5 7.5L12 21l8.8-8.8a5.3 5.3 0 0 0 0-7.5z"/>',
  download:'<path d="M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4"/>',
  check:'<path d="m5 12 4 4L19 6"/>',
  search:'<circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/>',
  play:'<path fill="currentColor" stroke="none" d="M8 4v16l13-8z"/>',
  pause:'<path fill="currentColor" stroke="none" d="M6 4h4v16H6zm8 0h4v16h-4z"/>',
  next:'<path fill="currentColor" stroke="none" d="M5 4v16l12-8zm13 0h2v16h-2z"/>',
  prev:'<path fill="currentColor" stroke="none" d="M19 4v16L7 12zM4 4h2v16H4z"/>',
  shuffle:'<path d="M3 6h3c6 0 6 12 12 12h3m-4-4 4 4-4 4M3 18h3c2 0 3.3-1.7 4.5-4M13.5 10C14.7 7.7 16 6 18 6h3m-4-4 4 4-4 4"/>',
  repeat:'<path d="m17 2 4 4-4 4m4-4H7a4 4 0 0 0-4 4v2m4 10-4-4 4-4m-4 4h14a4 4 0 0 0 4-4v-2"/>',
  note:'<path d="M10 18V5l10-2v13M10 9l10-2"/><ellipse cx="7" cy="18" rx="3" ry="2.4"/><ellipse cx="17" cy="16" rx="3" ry="2.4"/>',
  queue:'<path d="M3 6h18M3 11h18M3 16h10m3 0 5 3-5 3z"/>',
  add:'<path d="M3 6h15M3 11h15M3 16h9m6-2v7m-3.5-3.5h7"/>',
  volume:'<path d="M3 9h4l5-4v14l-5-4H3zM16 9a4 4 0 0 1 0 6m3-9a8 8 0 0 1 0 12"/>',
  refresh:'<path d="M20 7v5h-5M4 17v-5h5"/><path d="M5.8 7A8 8 0 0 1 20 12m-16 0a8 8 0 0 0 14.2 5"/>',
  phone:'<rect x="7" y="2" width="10" height="20" rx="2"/><path d="M11 18h2"/>',
  back:'<path d="m10 6-6 6 6 6m-6-6h16"/>',
  logout:'<path d="M11 4H4v16h7m-1-8h11m-4-4 4 4-4 4"/>',
  close:'<path d="m6 6 12 12M18 6 6 18"/>',
};

const $ = id => document.getElementById(id);
const audio = $('audio');
const downloadCache = 'surco-downloads-v1';
const viewNames = { library:'Canciones', albums:'Álbumes', artists:'Artistas', favorites:'Favoritas', offline:'Descargas' };
let library = [];
let downloads = new Map();
let items = new Map();
let view = 'library';
let group = null;
let page = 0;
const pageSize = 100;
let connected = false;
let authenticated = false;
let server = false;
let loadMessage = 'Cargando biblioteca…';
let queue = [];
let position = -1;
let shuffle = false;
let repeat = false;
let installPrompt;
let toastTimer;
let coverObserver;
let lastPlayingId;
const downloading = new Set();
const read = (key, fallback) => {
  try { return JSON.parse(localStorage.getItem(key)) ?? fallback; } catch { return fallback; }
};
const write = (key, value) => {
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* Private browsing can disable storage. */ }
};
const favorites = new Set(read('surco-favorites', []));
audio.volume = Math.min(1, Math.max(0, Number(read('surco-volume', 1)) || 0));
$('volume').value = audio.volume;

function element(tag, className, content) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (content !== undefined) node.textContent = content;
  return node;
}

function addIcon(node, name) {
  node.querySelector(':scope > .icon')?.remove();
  node.insertAdjacentHTML('afterbegin', `<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icons[name]}</svg>`);
}

function iconButton(icon, label, action) {
  const button = element('button', 'icon-button');
  button.setAttribute('aria-label', label);
  button.title = label;
  addIcon(button, icon);
  button.addEventListener('click', action);
  return button;
}

document.querySelectorAll('[data-icon]').forEach(node => addIcon(node, node.dataset.icon));

function art(node, song, delayed = false, icon = 'note') {
  node.querySelector('img')?.remove();
  addIcon(node, icon);
  if (!song || (!connected && !downloads.has(song.id))) return;
  const image = element('img');
  image.alt = '';
  image.addEventListener('error', () => image.remove(), { once:true });
  node.append(image);
  const path = `/cover/${song.id}?v=${song.version}`;
  if (delayed && 'IntersectionObserver' in window) {
    coverObserver ??= new IntersectionObserver(entries => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        entry.target.src = entry.target.dataset.src;
        coverObserver.unobserve(entry.target);
      }
    }, { rootMargin:'180px' });
    image.dataset.src = path;
    coverObserver.observe(image);
  } else {
    image.src = path;
  }
}

function notify(message) {
  const node = $('toast');
  clearTimeout(toastTimer);
  node.textContent = message;
  node.hidden = false;
  toastTimer = setTimeout(() => { node.hidden = true; }, 4200);
}

function stamp(seconds) {
  if (!Number.isFinite(seconds) || seconds < 0) return '0:00';
  const value = Math.floor(seconds);
  return `${Math.floor(value / 60)}:${String(value % 60).padStart(2, '0')}`;
}

function label(count, single, plural) {
  return `${new Intl.NumberFormat('es').format(count)} ${count === 1 ? single : plural}`;
}

function updateItems() {
  items = new Map(downloads);
  for (const song of library) items.set(song.id, song);
  render();
}

function albumArtist(song) { return song.album_artist || song.artist; }
function albumKey(song) { return JSON.stringify([albumArtist(song), song.album]); }
function normalized(text) {
  return text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLocaleLowerCase('es');
}

function searchSongs(songs) {
  const words = normalized($('search').value.trim()).split(/\s+/).filter(Boolean);
  return words.length ? songs.filter(song => {
    const text = normalized(`${song.title} ${song.artist} ${song.album}`);
    return words.every(word => text.includes(word));
  }) : songs;
}

function available(songs) {
  return songs.filter(song => connected || downloads.has(song.id));
}

function render() {
  coverObserver?.disconnect();
  const all = [...items.values()];
  const current = queue[position];
  const searching = $('search').value.trim() !== '';
  const tracks = $('track-list');
  tracks.replaceChildren();
  tracks.className = '';
  $('hero').hidden = view !== 'library' || searching;
  $('back').hidden = !group || searching;
  $('heading').textContent = searching ? 'Resultados de búsqueda' : group?.title ?? viewNames[view];
  $('hero-summary').textContent = connected || all.length
    ? `${label(all.length, 'canción', 'canciones')} · ${label(new Set(all.map(albumKey)).size, 'álbum', 'álbumes')}`
    : loadMessage;
  $('play-all').disabled = !available(all).length;
  $('refresh').title = connected ? 'Actualizar biblioteca' : 'Volver a conectar';
  $('refresh').setAttribute('aria-label', $('refresh').title);
  $('logout').hidden = !server || !connected;
  $('install').hidden = matchMedia('(display-mode: standalone)').matches || navigator.standalone === true;
  $('connection-label').textContent = connected
    ? (server ? 'Servidor conectado' : 'Biblioteca local')
    : (authenticated ? 'Sin conexión' : 'Sin servidor');
  $('connection-dot').classList.toggle('online', connected);
  document.querySelectorAll('.nav-link').forEach(node => {
    node.classList.toggle('active', node.dataset.view === view);
    if (node.dataset.view === view) node.setAttribute('aria-current', 'page');
    else node.removeAttribute('aria-current');
  });

  let songs = all;
  if (view === 'favorites') songs = all.filter(song => favorites.has(song.id));
  if (view === 'offline') songs = [...downloads.values()];
  if (group) songs = songs.filter(song => view === 'artists' ? song.artist === group.key : albumKey(song) === group.key);
  if (searching) songs = searchSongs(all);

  if (!searching && !group && ['albums', 'artists'].includes(view)) {
    renderGroups(tracks, songs);
    return;
  }
  $('count').textContent = label(songs.length, 'canción', 'canciones');
  const emptyMessages = {
    library: connected ? 'No hay canciones. Agrega música a la carpeta elegida y actualiza la biblioteca.' : loadMessage,
    favorites:'Marca una canción con el corazón para verla aquí.',
    offline:'Descarga una canción para escucharla sin conexión en este dispositivo.',
  };
  showEmpty(songs.length === 0, searching ? 'No hay canciones que coincidan con tu búsqueda.' : emptyMessages[view] || 'Sin canciones.');
  const visible = paginate(songs);
  if (!songs.length) return;

  const header = element('div', 'track-head');
  const labels = [['Título',''], ['Álbum','album'], ['Formato','format'], ['Tiempo',''], ['', '']];
  for (const [text, className] of labels) header.append(element('span', className, text));
  tracks.append(header);
  const fragment = document.createDocumentFragment();
  for (const song of visible) {
    const row = element('div', 'track');
    row.dataset.id = song.id;
    row.classList.toggle('current', current?.id === song.id);
    const title = element('button', 'song');
    title.disabled = !connected && !downloads.has(song.id);
    const artwork = element('span', 'art');
    art(artwork, song, true);
    const text = element('span', 'song-text');
    text.append(element('span','song-title',song.title), element('span','song-artist',song.artist));
    title.append(artwork, text);
    title.addEventListener('click', () => playList(songs, song));
    const actions = element('div', 'actions');
    const favorite = iconButton('heart', 'Favorita', () => {
      if (!favorites.delete(song.id)) favorites.add(song.id);
      write('surco-favorites', [...favorites]);
      favorite.setAttribute('aria-pressed', favorites.has(song.id));
      if (view === 'favorites' && !searching) render();
    });
    favorite.setAttribute('aria-pressed', favorites.has(song.id));
    const save = iconButton(downloads.has(song.id) ? 'check' : 'download',
      downloads.has(song.id) ? 'Quitar descarga' : 'Descargar canción', () => saveSong(song, save));
    save.classList.toggle('saved', downloads.has(song.id));
    save.disabled = downloading.has(song.id) || (!downloads.has(song.id) && !connected);
    const add = iconButton('add', 'Añadir a la cola', () => {
      queue.push(song);
      renderQueue();
      notify(`Añadida a la cola: ${song.title}`);
    });
    add.disabled = title.disabled;
    actions.append(favorite, save, add);
    row.append(title, element('span','album',song.album), element('span','format',song.format),
      element('span','length',song.seconds ? stamp(song.seconds) : '·'), actions);
    fragment.append(row);
  }
  tracks.append(fragment);
}

function showEmpty(show, message) {
  $('empty').hidden = !show;
  $('empty').textContent = show ? message : '';
}

function renderGroups(tracks, songs) {
  const groups = new Map();
  for (const song of songs) {
    const key = view === 'artists' ? song.artist : albumKey(song);
    if (!groups.has(key)) groups.set(key, { song, count:0 });
    groups.get(key).count++;
  }
  $('count').textContent = label(groups.size, view === 'artists' ? 'artista' : 'álbum',
    view === 'artists' ? 'artistas' : 'álbumes');
  showEmpty(!groups.size, connected ? 'Agrega música y actualiza la biblioteca.' : loadMessage);
  tracks.className = 'groups';
  for (const [key, entry] of paginate([...groups])) {
    const title = view === 'artists' ? entry.song.artist : entry.song.album;
    const card = element('button','group');
    const artwork = element('span','art');
    art(artwork, entry.song, true, view === 'artists' ? 'artist' : 'album');
    const details = element('span','song-text');
    details.append(element('span','song-title',title), element('span','song-artist',
      view === 'artists' ? label(entry.count,'canción','canciones') : albumArtist(entry.song)));
    card.append(artwork, details);
    card.addEventListener('click', () => { group = { key, title }; page = 0; render(); });
    tracks.append(card);
  }
}

function paginate(entries) {
  const pages = Math.max(1, Math.ceil(entries.length / pageSize));
  page = Math.min(page, pages - 1);
  $('pages').hidden = pages === 1;
  $('page-prev').disabled = page === 0;
  $('page-next').disabled = page + 1 >= pages;
  $('page-label').textContent = `${page + 1} de ${pages}`;
  return entries.slice(page * pageSize, (page + 1) * pageSize);
}

async function loadDownloads() {
  if (!('caches' in window)) return;
  try {
    const cache = await caches.open(downloadCache);
    for (const key of await cache.keys()) {
      if (!new URL(key.url).pathname.startsWith('/offline/')) continue;
      const response = await cache.match(key);
      const metadata = response?.headers.get('x-surco-song');
      if (!metadata) continue;
      const song = JSON.parse(decodeURIComponent(metadata));
      if (song.id === key.url.split('/').pop()) downloads.set(song.id, song);
    }
  } catch {
    notify('No se pudieron leer todas las descargas.');
  }
}

async function saveSong(song, button) {
  if (!('serviceWorker' in navigator) || !('caches' in window) || !navigator.serviceWorker.controller) {
    notify('Las descargas necesitan HTTPS y que Surco haya terminado de cargar.');
    return;
  }
  if (downloading.has(song.id)) return;
  downloading.add(song.id);
  button.disabled = true;
  const offlinePath = `/offline/${song.id}`;
  const coverPath = `/cover/${song.id}?v=${song.version}`;
  try {
    const cache = await caches.open(downloadCache);
    if (downloads.has(song.id)) {
      if (queue[position]?.id === song.id && audio.currentSrc.endsWith(offlinePath)) {
        audio.pause();
        audio.removeAttribute('src');
        audio.load();
        lastPlayingId = undefined;
      }
      await cache.delete(offlinePath);
      downloads.delete(song.id);
      for (const key of await cache.keys()) {
        if (new URL(key.url).pathname === `/cover/${song.id}`) await cache.delete(key);
      }
      notify('Descarga eliminada.');
    } else {
      navigator.storage?.persist?.().catch(() => {});
      notify(`Descargando ${song.title}…`);
      const response = await fetch(`/audio/${song.id}`, { cache:'no-store' });
      if (response.status !== 200 || !response.body) throw Error('download');
      const headers = new Headers({
        'Content-Type':response.headers.get('Content-Type') || 'application/octet-stream',
        'X-Surco-Song':encodeURIComponent(JSON.stringify(song)),
      });
      await cache.put(offlinePath, new Response(response.body, { headers }));
      downloads.set(song.id, song);
      try {
        const coverResponse = await fetch(coverPath);
        if (coverResponse.ok) await cache.put(coverPath, coverResponse);
      } catch { /* Artwork is optional. */ }
      notify(`Guardada sin conexión: ${song.title}`);
    }
  } catch (error) {
    notify(error.name === 'QuotaExceededError'
      ? 'El dispositivo no tiene espacio suficiente.' : 'No se pudo completar el cambio de descarga.');
  } finally {
    downloading.delete(song.id);
    updateItems();
  }
}

async function loadLibrary(rescan = false) {
  $('refresh').disabled = true;
  try {
    const response = await fetch(rescan ? '/api/rescan' : '/api/library', {
      method:rescan ? 'POST' : 'GET', cache:'no-store',
    });
    if (response.status === 401) {
      connected = false;
      authenticated = false;
      library = [];
      if (!$('login').open) $('login').showModal();
      return;
    }
    if (!response.ok) throw Error('library');
    const result = await response.json();
    library = result.songs;
    server = result.server;
    connected = true;
    authenticated = true;
    if ($('login').open) $('login').close();
    if (rescan) notify('Biblioteca actualizada.');
  } catch {
    if (rescan) notify('No se pudo actualizar la biblioteca.');
    else {
      connected = false;
      loadMessage = 'Servidor no disponible. Puedes escuchar tus descargas.';
    }
  } finally {
    $('refresh').disabled = false;
    updateItems();
  }
}

function shuffled(songs) {
  const result = songs.slice();
  for (let i = result.length - 1; i > 0; i--) {
    const other = Math.floor(Math.random() * (i + 1));
    [result[i], result[other]] = [result[other], result[i]];
  }
  return result;
}

function playList(songs, selected) {
  const playable = available(songs);
  if (!playable.length) return;
  queue = shuffle ? shuffled(playable.filter(song => song.id !== selected?.id)) : playable;
  if (shuffle && selected) queue.unshift(selected);
  startAt(selected ? queue.findIndex(song => song.id === selected.id) : 0);
}

async function startAt(index) {
  const song = queue[index];
  if (!song || (!connected && !downloads.has(song.id))) return;
  const play = `/audio/${song.id}`;
  position = index;
  lastPlayingId = song.id;
  const saved = downloads.get(song.id);
  if (saved && (!connected || saved.version === song.version) && navigator.serviceWorker?.controller) {
    audio.src = `/offline/${song.id}`;
  } else if (downloads.has(song.id) && !connected) {
    try {
      const cached = await (await caches.open(downloadCache)).match(`/offline/${song.id}`);
      if (lastPlayingId !== song.id) return;
      const objectUrl = URL.createObjectURL(await cached.blob());
      if (lastPlayingId !== song.id) {
        URL.revokeObjectURL(objectUrl);
        return;
      }
      if (audio.dataset.objectUrl) URL.revokeObjectURL(audio.dataset.objectUrl);
      audio.dataset.objectUrl = objectUrl;
      audio.src = objectUrl;
    } catch {
      notify('No se pudo abrir esta descarga.');
      return;
    }
  } else {
    audio.src = play;
  }
  if (audio.dataset.objectUrl && audio.src !== audio.dataset.objectUrl) {
    URL.revokeObjectURL(audio.dataset.objectUrl);
    delete audio.dataset.objectUrl;
  }
  $('now-title').textContent = song.title;
  $('now-artist').textContent = song.artist;
  art($('now-art'), song);
  if ('mediaSession' in navigator && 'MediaMetadata' in window) {
    navigator.mediaSession.metadata = new MediaMetadata({ title:song.title, artist:song.artist, album:song.album });
  }
  document.querySelectorAll('.track').forEach(row => row.classList.toggle('current', row.dataset.id === song.id));
  renderQueue();
  try { await audio.play(); }
  catch (error) {
    if (lastPlayingId === song.id && error.name !== 'AbortError' && !audio.error) {
      notify('Pulsa Reproducir para iniciar esta canción.');
    }
  }
}

function skip(direction) {
  if (!queue.length) return;
  for (let offset = 1; offset <= queue.length; offset++) {
    const nextIndex = position + direction * offset;
    if (!repeat && (nextIndex < 0 || nextIndex >= queue.length)) return;
    const index = (nextIndex + queue.length) % queue.length;
    if (connected || downloads.has(queue[index].id)) {
      startAt(index);
      return;
    }
  }
}

function previous() {
  if (audio.currentTime > 3) audio.currentTime = 0;
  else skip(-1);
}

function renderQueue() {
  if (!$('queue').open) return;
  const list = $('queue-list');
  list.replaceChildren();
  if (!queue.length) list.append(element('p','muted','La cola está vacía.'));
  queue.forEach((song, index) => {
    const row = element('div','queue-row');
    row.classList.toggle('current', index === position);
    const choice = element('button','subtle',`${song.title} · ${song.artist}`);
    choice.disabled = !connected && !downloads.has(song.id);
    choice.onclick = () => { startAt(index); $('queue').close(); };
    const remove = iconButton('close','Quitar de la cola', () => {
      queue.splice(index, 1);
      if (index < position) position--;
      renderQueue();
    });
    remove.disabled = index === position;
    row.append(choice, remove);
    list.append(row);
  });
}

function playerState() {
  addIcon($('toggle'), audio.paused ? 'play' : 'pause');
  const action = audio.paused ? 'Reproducir' : 'Pausar';
  $('toggle').title = action;
  $('toggle').setAttribute('aria-label', action);
  if ('mediaSession' in navigator) navigator.mediaSession.playbackState = audio.paused ? 'paused' : 'playing';
}

function playerTime() {
  const duration = Number.isFinite(audio.duration) ? audio.duration : 0;
  $('seek').disabled = !duration;
  $('seek').max = duration || 1;
  $('seek').value = audio.currentTime || 0;
  $('duration').textContent = stamp(duration);
  $('elapsed').textContent = stamp(audio.currentTime);
}

$('toggle').onclick = () => {
  if (!audio.paused) audio.pause();
  else if (!audio.getAttribute('src')) {
    if (queue.length) skip(1);
    else playList([...items.values()]);
  } else if (audio.ended && position >= 0) {
    startAt(position);
  } else {
    audio.play().catch(() => notify('No se pudo iniciar la reproducción.'));
  }
};
$('prev').onclick = previous;
$('next').onclick = () => skip(1);
$('shuffle').onclick = () => {
  shuffle = !shuffle;
  $('shuffle').setAttribute('aria-pressed', shuffle);
  if (shuffle) queue = queue.slice(0, position + 1).concat(shuffled(queue.slice(position + 1)));
  renderQueue();
};
$('repeat').onclick = () => {
  repeat = !repeat;
  $('repeat').setAttribute('aria-pressed', repeat);
};
$('seek').addEventListener('input', event => { if (!event.target.disabled) audio.currentTime = Number(event.target.value); });
$('volume').addEventListener('input', event => { audio.volume = Number(event.target.value); write('surco-volume', audio.volume); });
['timeupdate','durationchange','emptied'].forEach(event => audio.addEventListener(event, playerTime));
['play','pause','ended'].forEach(event => audio.addEventListener(event, playerState));
audio.addEventListener('ended', () => skip(1));
audio.addEventListener('error', () => {
  if (queue[position] && audio.getAttribute('src')) notify(`No se pudo reproducir esta pista (${queue[position].format}). Revisa la conexión y la compatibilidad del navegador.`);
});

if ('mediaSession' in navigator) {
  const actions = {
    play:() => audio.play().catch(() => {}),
    pause:() => audio.pause(),
    nexttrack:() => skip(1),
    previoustrack:previous,
    seekto:({ seekTime }) => { if (Number.isFinite(audio.duration)) audio.currentTime = seekTime; },
  };
  for (const [action, handler] of Object.entries(actions)) {
    try { navigator.mediaSession.setActionHandler(action, handler); } catch { /* Support varies. */ }
  }
}

$('play-all').onclick = () => playList([...items.values()]);
$('refresh').onclick = () => loadLibrary(connected);
$('search').addEventListener('input', () => { page = 0; render(); });
$('back').onclick = () => { group = null; page = 0; render(); };
function changePage(direction) {
  page += direction;
  render();
  $('heading').scrollIntoView({ block:'start' });
}
$('page-prev').onclick = () => changePage(-1);
$('page-next').onclick = () => changePage(1);
document.querySelectorAll('.nav-link').forEach(button => {
  button.onclick = () => {
    view = button.dataset.view;
    group = null;
    page = 0;
    $('search').value = '';
    render();
    window.scrollTo(0, 0);
  };
});
$('show-queue').onclick = () => { $('queue').showModal(); renderQueue(); };
$('queue-close').onclick = () => $('queue').close();
$('help-close').onclick = () => $('help').close();
$('login').addEventListener('cancel', event => event.preventDefault());
$('login-form').onsubmit = async event => {
  event.preventDefault();
  const button = event.submitter;
  button.disabled = true;
  $('login-msg').textContent = '';
  try {
    const response = await fetch('/api/login', {
      method:'POST', headers:{ 'Content-Type':'application/json' },
      body:JSON.stringify({ password:$('password').value }),
    });
    if (!response.ok) {
      $('login-msg').textContent = response.status === 401 ? 'La clave no coincide.' : 'No se pudo iniciar sesión.';
      return;
    }
    $('password').value = '';
    await loadLibrary();
    if (!connected) $('login-msg').textContent = 'Abre la dirección HTTPS del servidor para guardar la sesión.';
  } catch {
    $('login-msg').textContent = 'No se pudo conectar con el servidor.';
  } finally {
    button.disabled = false;
  }
};
$('logout').onclick = async () => {
  if (downloading.size) {
    notify('Espera a que terminen las descargas para cerrar sesión.');
    return;
  }
  if (downloads.size && !window.confirm('Cerrar sesión elimina las descargas de este dispositivo. ¿Continuar?')) return;
  try {
    const result = await fetch('/api/logout', { method:'POST' });
    if (!result.ok && result.status !== 401) throw Error('logout');
    if ('caches' in window) await caches.delete(downloadCache);
    downloads.clear();
    audio.pause();
    audio.removeAttribute('src');
    audio.load();
    queue = [];
    position = -1;
    lastPlayingId = undefined;
    if (audio.dataset.objectUrl) {
      URL.revokeObjectURL(audio.dataset.objectUrl);
      delete audio.dataset.objectUrl;
    }
    $('now-title').textContent = 'Elige una canción';
    $('now-artist').textContent = '';
    art($('now-art'));
    if ('mediaSession' in navigator) navigator.mediaSession.metadata = null;
    await loadLibrary();
  } catch { notify('No se pudo cerrar la sesión.'); }
};
window.addEventListener('beforeinstallprompt', event => {
  event.preventDefault();
  installPrompt = event;
});
$('install').onclick = async () => {
  if (installPrompt) {
    await installPrompt.prompt();
    installPrompt = null;
  } else $('help').showModal();
};
window.addEventListener('appinstalled', render);
window.addEventListener('online', () => loadLibrary());
window.addEventListener('offline', () => {
  connected = false;
  loadMessage = 'Sin conexión. Tu música guardada está en Descargas.';
  render();
});

async function initialize() {
  if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {});
  await loadDownloads();
  await loadLibrary();
}
initialize();
