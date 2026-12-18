const reads = new Map();

self.addEventListener("fetch", event => {
  const url = new URL(event.request.url);
  const id = url.searchParams.get("id");
  if (url.pathname.endsWith("/streaming-upload-frame")) {
    event.respondWith(new Response("<!doctype html>", {
      headers: {"Content-Type": "text/html"}
    }));
    return;
  }

  switch (url.searchParams.get("mode")) {
    case "read-and-fallback":
      reads.set(id, event.request.text());
      event.waitUntil(reads.get(id));
      break;
    case "worker-read":
      event.respondWith(reads.get(id).then(text => new Response(text)));
      reads.delete(id);
      break;
    case "clone-and-forward":
      event.respondWith((async () => {
        const clone = event.request.clone();
        const [copy, response] = await Promise.all([clone.text(), fetch(event.request)]);
        return new Response(copy + "|" + await response.text());
      })());
      break;
    case "cancel-and-fallback":
      event.waitUntil(event.request.body.cancel());
      break;
    case "echo-stream":
      event.respondWith(new Response(event.request.body));
      break;
    case "read-error":
      event.respondWith(event.request.text().then(
        text => new Response(text),
        error => new Response(error.name)
      ));
      break;
    case "read-byob":
      event.respondWith((async () => {
        const reader = event.request.body.getReader({mode: "byob"});
        const decoder = new TextDecoder();
        let text = "";
        while (true) {
          const {value, done} = await reader.read(new Uint8Array(2));
          if (done) {
            return new Response(text + decoder.decode());
          }
          text += decoder.decode(value, {stream: true});
        }
      })());
      break;
  }
});
