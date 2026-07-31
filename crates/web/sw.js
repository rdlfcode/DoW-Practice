// Runtime cache, split by what the request is for.
//
// Trunk content-hashes its build output (app-<hash>.js / .wasm), so there is no fixed asset
// list to precache at build time — this worker caches whatever it sees on first fetch. The
// hashed assets are immutable, so they are served cache-first and never revalidated.
//
// The HTML shell is the one file whose URL never changes, and it is what names the current
// build's hashes. Serving *that* from cache first would pin an open tab to whichever build it
// first loaded, so it goes network-first, with the cache kept only as the offline fallback.
const CACHE_NAME = "dow-practice-v3";

/// How long a cold launch waits on the network before falling back to the cached shell.
///
/// Network-first keeps an installed app off a stale build, but on a phone with one bar the
/// fetch can hang far longer than the app takes to start from cache. Losing the race costs a
/// slightly older shell; not having one means staring at a blank screen.
const SHELL_TIMEOUT_MS = 3000;

/// The deployed root — "/" on a domain of its own, "/DoW-Practice/" on project Pages.
///
/// Never hardcode "/": under Pages that is github.io itself, which is not this app.
const APP_ROOT = new URL("./", self.registration.scope).pathname;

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
    url.pathname === APP_ROOT ||
    url.pathname.endsWith("/index.html") ||
    url.pathname.endsWith("/sw.js") ||
    url.pathname.endsWith("/manifest.json")
  );
}

/// Fetch, but give up waiting after `SHELL_TIMEOUT_MS` so a slow network cannot stall a launch.
function fetchWithTimeout(request) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("timeout")), SHELL_TIMEOUT_MS);
    fetch(request).then(
      (response) => {
        clearTimeout(timer);
        resolve(response);
      },
      (error) => {
        clearTimeout(timer);
        reject(error);
      }
    );
  });
}

self.addEventListener("fetch", (event) => {
  if (event.request.method !== "GET") return;

  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) return;

  event.respondWith(
    caches.open(CACHE_NAME).then(async (cache) => {
      if (isAppShell(event.request, url)) {
        try {
          const response = await fetchWithTimeout(event.request);
          if (response.ok) cache.put(event.request, response.clone());
          return response;
        } catch {
          // Offline or too slow: the last known shell. A navigation to any path under the app
          // (a home screen launch, a deep link) falls back to the cached app root.
          return (
            (await cache.match(event.request)) ||
            (await cache.match(APP_ROOT)) ||
            (await cache.match(new URL("index.html", self.registration.scope).href)) ||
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
