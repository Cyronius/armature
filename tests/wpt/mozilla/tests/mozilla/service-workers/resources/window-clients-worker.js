function describe(client) {
  return client && {
    id: client.id,
    url: client.url,
    type: client.type,
    frameType: client.frameType
  };
}

self.addEventListener("fetch", event => {
  const url = new URL(event.request.url);
  if (!url.pathname.endsWith("/window-client-frame")) {
    return;
  }
  if (event.request.mode === "navigate") {
    event.respondWith(new Response("<!doctype html>", {
      headers: {"Content-Type": "text/html"}
    }));
  } else if (url.searchParams.get("command") === "abort") {
    const reason = new Promise(resolve => {
      event.request.signal.addEventListener("abort",
        () => resolve(event.request.signal.reason), {once: true});
    });
    event.respondWith((async () => {
      const client = await clients.get(event.clientId);
      client.postMessage("started");
      client.postMessage(await reason);
      return new Response();
    })());
  }
});

self.addEventListener("message", event => {
  const {kind, id, includeUncontrolled} = event.data;
  const port = event.ports[0];
  event.waitUntil((async () => {
    switch (kind) {
      case "all":
        port.postMessage((await clients.matchAll({includeUncontrolled})).map(describe));
        break;
      case "get":
        port.postMessage(describe(await clients.get(id)));
        break;
      case "post":
        (await clients.get(id)).postMessage(id, [port]);
        break;
    }
  })());
});
