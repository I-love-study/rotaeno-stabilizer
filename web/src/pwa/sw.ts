/// <reference lib="webworker" />
// Injected at build time. Restrict the cache to this app, even on shared origins.
declare const version: string
declare const files: string[]
const sw = self as unknown as ServiceWorkerGlobalScope
const prefix = 'rotaeno:' + sw.registration.scope + ':'
const current = prefix + version
const assets = new Set(files.map(file => new URL(file, sw.registration.scope).href))
const index = new URL('index.html', sw.registration.scope).href

sw.addEventListener('install', event => {
  event.waitUntil(caches.open(current).then(cache => cache.addAll([...assets])))
})

// Leave an active conversion on the old version until all its tabs close.
sw.addEventListener('activate', event => {
  event.waitUntil((async () => {
    for (const name of await caches.keys()) {
      if (name.startsWith(prefix) && name !== current) await caches.delete(name)
    }
    await sw.clients.claim()
  })())
})

sw.addEventListener('fetch', event => {
  const request = event.request
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  if (request.mode === 'navigate') url.search = ''
  const key = url.href === sw.registration.scope ? index : url.href
  if (!assets.has(key)) return
  event.respondWith(caches.open(current).then(async cache => await cache.match(key) ?? fetch(request)))
})
