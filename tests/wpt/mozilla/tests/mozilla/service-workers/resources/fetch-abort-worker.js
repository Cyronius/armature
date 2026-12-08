const requests = new Map();

function stateFor(id) {
  if (!requests.has(id)) {
    let arrived;
    let aborted;
    const ready = new Promise(resolve => arrived = resolve);
    const reason = new Promise(resolve => aborted = resolve);
    requests.set(id, {ready, arrived, reason, aborted});
  }
  return requests.get(id);
}

self.addEventListener("fetch", event => {
  const url = new URL(event.request.url);
  if (!url.pathname.endsWith("/fetch-abort-frame")) {
    return;
  }
  const mode = url.searchParams.get("mode");
  if (!mode) {
    event.respondWith(new Response("<!doctype html>", {
      headers: {"Content-Type": "text/html"}
    }));
    return;
  }
  const id = url.searchParams.get("id");
  const state = stateFor(id);
  switch (mode) {
    case "fetch": {
      const signal = event.request.signal;
      signal.addEventListener("abort", () => {
        const reason = signal.reason;
        state.aborted({
          name: reason?.name,
          message: reason?.detail?.message,
          isNull: reason === null
        });
      }, {once: true});
      state.arrived(signal.aborted ? "aborted" : "pending");
      event.respondWith(state.reason.then(() => new Response("aborted")));
      break;
    }
    case "ready":
      event.respondWith(state.ready.then(status => new Response(status)));
      break;
    case "reason":
      event.respondWith(state.reason.then(reason => Response.json(reason)));
      requests.delete(id);
      break;
  }
});
