'use strict';
const shell = 'surco-shell-v1';
const downloads = 'surco-downloads-v1';
const assets = ['/', '/app.js', '/style.css', '/app.webmanifest', '/icon-192.png', '/icon-512.png'];

self.addEventListener('install', event => {
  event.waitUntil(caches.open(shell).then(cache => cache.addAll(assets)).then(() => self.skipWaiting()));
});
self.addEventListener('activate', event => {
  event.waitUntil(Promise.all([
    self.clients.claim(),
    caches.keys().then(keys => Promise.all(keys.filter(key => key.startsWith('surco-shell-') && key !== shell)
      .map(key => caches.delete(key)))),
  ]));
});

async function savedAudio(request) {
  const cache = await caches.open(downloads);
  const response = await cache.match(request.url);
  if (!response) return new Response(null, { status:404 });
  const range = request.headers.get('range');
  const type = response.headers.get('content-type') || 'application/octet-stream';
  if (!range) return new Response(response.body, { headers:{ 'Content-Type':type, 'Accept-Ranges':'bytes' } });

  // Media elements use byte ranges for seeking, even when playback is offline.
  const blob = await response.blob();
  const size = blob.size;
  const match = /^bytes=(\d*)-(\d*)$/.exec(range);
  const invalid = () => new Response(null, { status:416, headers:{ 'Content-Range':`bytes */${size}` } });
  if (!match || (!match[1] && !match[2]) || !size) return invalid();
  const start = match[1] ? Number(match[1]) : Math.max(0, size - Number(match[2]));
  const end = match[1] && match[2] ? Math.min(size - 1, Number(match[2])) : size - 1;
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) || start > end) return invalid();
  return new Response(blob.slice(start, end + 1, type), {
    status:206,
    headers:{
      'Content-Type':type,
      'Accept-Ranges':'bytes',
      'Content-Range':`bytes ${start}-${end}/${size}`,
      'Content-Length':String(end - start + 1),
    },
  });
}

self.addEventListener('fetch', event => {
  const { request } = event;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin || request.method !== 'GET') return;
  if (url.pathname.startsWith('/offline/')) {
    event.respondWith(savedAudio(request));
  } else if (url.pathname.startsWith('/cover/')) {
    event.respondWith(caches.open(downloads).then(async cache => (await cache.match(request)) || fetch(request)));
  } else if (request.mode === 'navigate' && url.pathname === '/') {
    event.respondWith((async () => {
      try {
        const response = await fetch(request);
        if (response.status < 500) return response;
      } catch { /* Use the installed interface if the server is unavailable. */ }
      return (await caches.match('/', { cacheName:shell })) || Response.error();
    })());
  } else if (assets.includes(url.pathname)) {
    event.respondWith(caches.match(request, { cacheName:shell }).then(hit => hit || fetch(request)));
  }
});
