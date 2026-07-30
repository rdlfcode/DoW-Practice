// Runtime cache, split by what the request is for.
//
// Trunk content-hashes its build output (app-<hash>.js / .wasm), so there is no fixed asset
// list to precache at build time — this worker caches whatever it sees on first fetch. The
// hashed assets are immutable, so they are served cache-first and never revalidated.
//
// The HTML shell is the one file whose URL never changes, and it is what names the current
// build's hashes. Serving *that* from cache first would pin an open tab to whichever build it
// first loaded, so it goes network-first, with the cache kept only as the offline fallback.
const CACHE_NAME = "dow-practice-v2";

self.addEventListener("install", (event) => {
  self.skipWaiting();
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys
          .filter((key) => key !== CACHE_NAME)
          .map((key) => caches.delete(key))
      )
    )
  );
  self.clients.claim();
});

/// Requests that must reflect the deployed build rather than whatever was cached first.
///
/// Navigations cover reloads and app launches; sw.js and the manifest are likewise unhashed,
/// so a cached copy of either outlives the build it came from.
function isAppShell(request, url) {
  return (
    request.mode === "navigate" ||
    url.pathname === "/" ||
    url.pathname.endsWith("/index.html") ||
    url.pathname.endsWith("/sw.js") ||
    url.pathname.endsWith("/manifest.json")
  );
}

self.addEventListener("fetch", (event) => {
  if (event.request.method !== "GET") return;

  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) return;

  event.respondWith(
    caches.open(CACHE_NAME).then(async (cache) => {
      if (isAppShell(event.request, url)) {
        try {
          const response = await fetch(event.request);
          if (response.ok) cache.put(event.request, response.clone());
          return response;
        } catch {
          // Offline: last known shell, or a navigation falls back to the cached root.
          return (
            (await cache.match(event.request)) ||
            (await cache.match("/")) ||
            Response.error()
          );
        }
      }

      const cached = await cache.match(event.request);
      if (cached) return cached;
      const response = await fetch(event.request);
      if (response.ok) cache.put(event.request, response.clone());
      return response;
    })
  );
});
