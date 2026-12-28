# Isolated worlds

An isolated world runs a script that shares the elements of a page, but no JavaScript object. It is the base for the
content scripts of extensions. The code is in `components/script_bindings/worlds.rs`.

To try it: `servoshell --content-scripts=DIR` runs each script of a directory in a world of its own, named after the
file. In the embedding API: `UserScript::in_isolated_world(name)`.

## How it works

- **A world has its own global object** for the same `Window`, in a compartment of its own, but in the zone of the page.
  DOM objects hold objects of all worlds, and the collector only allows that in one zone. The key of the world is the
  private value of the compartment. The page is world 0.
- **A DOM object has one JavaScript object for each world.** The page's object is the `Reflector`, as before. The others are
  in a side table, which is empty and not used until a thread has its first world. Only the page's object frees the DOM
  object. While one of the objects is alive, all are alive.
- **Each crossing goes through one function.** SpiderMonkey calls `pre_wrap` before it wraps an object for another
  compartment. A DOM object becomes the target's own object for it, and the `WindowProxy` becomes the global object.
  Plain data that goes from the page to a world becomes a copy. Everything else becomes a dead object, which throws at
  each access. So no wrapper ever joins two worlds.
- **Plain data** is what `structuredClone` can copy, such as `event.data`, `event.detail`, `history.state` and the result
  of `response.json()`. An array may also contain DOM objects (`event.ports`). Getters run in the page, before the world
  sees anything. Each access makes a new copy, so `event.detail !== event.detail`. A script that needs the data twice
  keeps it. From a world to the page nothing is copied: a script shares data with `postMessage`, which copies on purpose.
- **Promises:** a promise that the engine makes for a world follows the page's promise (`RootedPromise::to_jsval`).
- **Errors** of a world go to the console, and not to `onerror` of the page. A rejected promise of a world is not
  reported yet, and never reaches `onunhandledrejection` of the page.
- **Stack traces** of the page do not name the scripts of a world (`subsumes` in `principals.rs`).

## Choose the documents

`UserScript::for_documents` and `UserStyleSheet::for_documents` take a `DocumentFilter`: match patterns, exceptions,
globs, frames, and `about:` documents. The page process checks it for each document, so a page without a match makes no
world. `UserScript::at` chooses the moment:

- `DocumentStart`: when the document gets its first `<head>`, before any script of the page. A document without a
  `<head>` element, such as SVG, runs these scripts at `DocumentEnd`.
- `DocumentEnd`: after `DOMContentLoaded`.
- `DocumentIdle`: in a task of its own after that. It does not wait for images.

Each script runs once for each document. `UserStyleSheet::as_author` ranks a style sheet as the first of the page's own.
Without it, every rule of the page wins, as the sheet then belongs to the user origin.

## Reach the embedder

`UserScript::with_port` gives a script a `UserScriptPort`. While the script runs, the global variable `armaturePort` holds
it. The engine removes the variable before another script runs, so the script must keep the object in a local variable.

- `postMessage(text)` calls `WebViewDelegate::user_script_message` with the text and its source, which the engine writes.
- `UserContentManager::post_message` sends a text to the scripts of one world in one document, as a `message` event. A
  document that is only in the history of the tab does not get it.
- `WebViewDelegate::user_script_document_closed` reports that a document with a port is gone.

## Rules for engine code

- Do not store a raw object from the current realm in an object that a page can read without `to_jsval`.
- To report an error of a callback, enter the realm of the callback, not that of its global scope.
- `GlobalScope::from_current_realm` gives the page's `Window` in a world too. Use `in_isolated_world` to tell them apart.
- An object of a world has a copy of the `JSClass`. To find the interface of an object, compare the interface ID and not
  the address of the class.
- Do not copy the shape of an object with the page's class to an object of a world. The class goes with it, and then two
  objects free the same DOM object.

## Known limits

- A script cannot reach other windows. `contentWindow`, `parent` and `opener` are dead, but `contentDocument` works.
- `setTimeout` with a string runs the string in the page's world.
- An error that the engine makes in the page's realm arrives as a dead object.
- A world has no custom elements, and no developer tools.
- A window that keeps its global object for a second document (the first `about:blank`) also keeps its worlds.
