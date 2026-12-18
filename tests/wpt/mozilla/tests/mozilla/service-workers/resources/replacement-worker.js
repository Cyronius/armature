const version = new URL(location.href).searchParams.get("version");
let notifyHold;
let releaseHold;
const holdStarted = new Promise(resolve => notifyHold = resolve);
const held = new Promise(resolve => releaseHold = resolve);

self.addEventListener("install", event => {
  if (version === "bad") {
    event.waitUntil(Promise.reject(new Error("installation failed")));
  }
});

self.addEventListener("fetch", event => {
  if (event.request.mode === "navigate") {
    event.respondWith(new Response("<!doctype html>", {
      headers: {"Content-Type": "text/html"}
    }));
  } else if (new URL(event.request.url).searchParams.has("hold")) {
    event.respondWith(held.then(() => new Response(version)));
    notifyHold();
  } else if (new URL(event.request.url).searchParams.has("stream")) {
    const encoder = new TextEncoder();
    event.respondWith(new Response(new ReadableStream({
      start(controller) {
        controller.enqueue(encoder.encode(version));
        held.then(() => {
          controller.enqueue(encoder.encode("-finished"));
          controller.close();
        });
      }
    })));
  } else {
    event.respondWith(new Response(version));
  }
});

self.addEventListener("message", event => {
  const port = event.ports[0];
  event.waitUntil((async () => {
    switch (event.data) {
      case "wait-for-hold":
        await holdStarted;
        break;
      case "release-hold":
        releaseHold();
        break;
      case "skip-waiting":
        await skipWaiting();
        break;
    }
    port.postMessage(version);
  })());
});
