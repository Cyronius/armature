// The `browser` object of extensions. The host checks every call again, so nothing here protects anything.
(function (config, port) {
  "use strict";
  const send = message => port.postMessage(JSON.stringify(message));
  const copy = value => (value === undefined ? undefined : JSON.parse(JSON.stringify(value)));
  const report = error => console.error(error);

  // Calls to the host

  const pending = new Map();
  let lastCall = 0;
  let lastError = null;
  const call = (name, args) => new Promise((resolve, reject) => {
    pending.set(++lastCall, { resolve, reject });
    send({ id: lastCall, call: name, args });
  });
  // `prepare` throws for wrong arguments and returns what the host gets.
  const method = (name, prepare = args => args) => (...args) => {
    const callback = typeof args.at(-1) === "function" ? args.pop() : null;
    const result = call(name, prepare(args));
    if (!callback) return result;
    result.then(value => callback(value), error => {
      lastError = { message: error.message };
      try { callback(); } finally { lastError = null; }
    }).catch(report);
  };
  const need = (condition, what) => { if (!condition) throw new TypeError(what); };
  const isObject = value => typeof value === "object" && value !== null && !Array.isArray(value);
  const isTextList = value => Array.isArray(value) && value.every(item => typeof item === "string");

  // Events

  const events = new Map();
  class ExtensionEvent {
    #listeners = new Set();
    #name;
    constructor(name) { this.#name = name; }
    addListener(listener) {
      need(typeof listener === "function", "A listener must be a function");
      if (this.#listeners.size === 0 && this.#name) send({ listen: this.#name });
      this.#listeners.add(listener);
    }
    removeListener(listener) { this.#listeners.delete(listener); }
    hasListener(listener) { return this.#listeners.has(listener); }
    hasListeners() { return this.#listeners.size > 0; }
    static fire(event, ...args) {
      const results = [];
      for (const listener of [...event.#listeners]) {
        try { results.push(listener(...args)); } catch (error) { report(error); }
      }
      return results;
    }
  }
  const { fire } = ExtensionEvent;
  delete ExtensionEvent.fire;
  const event = name => {
    if (!events.has(name)) events.set(name, new ExtensionEvent(name));
    return events.get(name);
  };

  // Messages

  const receiveMessage = ({ request, data, sender }) => {
    let answered = false;
    const answer = reply => {
      if (!answered) send({ answer: request, ...reply });
      answered = true;
    };
    const results = fire(event("runtime.onMessage"), data, sender, value => answer({ value }));
    let waiting = false;
    for (const result of results) {
      if (result === true) waiting = true;
      if (typeof result?.then !== "function") continue;
      waiting = true;
      result.then(value => answer({ value }), error => answer({ error: String(error?.message ?? error) }));
    }
    if (!waiting) answer({ none: true });
  };

  const ports = new Map();
  const makePort = (id, name, sender) => {
    const onMessage = new ExtensionEvent(), onDisconnect = new ExtensionEvent();
    const made = {
      name, onMessage, onDisconnect, error: null,
      postMessage(data) {
        if (!ports.has(id)) throw new Error("Attempt to postMessage on disconnected port");
        send({ port: id, data: copy(data) });
      },
      disconnect() { if (ports.delete(id)) send({ disconnect: id }); },
    };
    if (sender) made.sender = sender;
    ports.set(id, made);
    return made;
  };

  port.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if ("id" in message) {
      const { resolve, reject } = pending.get(message.id) ?? {};
      if (!pending.delete(message.id)) return;
      if ("error" in message) reject(new Error(message.error)); else resolve(message.result);
    } else if (message.event) {
      if (events.has(message.event)) fire(events.get(message.event), ...message.args);
    } else if (message.request) {
      receiveMessage(message);
    } else if (message.connected) {
      fire(event("runtime.onConnect"), makePort(message.connected, message.name, message.sender));
    } else if (message.port) {
      const made = ports.get(message.port);
      if (made) fire(made.onMessage, message.data, made);
    } else if (message.disconnected) {
      const made = ports.get(message.disconnected);
      ports.delete(message.disconnected);
      if (made) {
        lastError = made.error = message.error ? { message: message.error } : null;
        fire(made.onDisconnect, made);
        lastError = null;
      }
    }
  };

  if (config.testPage) {
    // A page of the web platform tests, while WebDriver controls the browser
    globalThis.browser = { test: { onTestStarted: event("test.onTestStarted"), onTestFinished: event("test.onTestFinished") } };
    return;
  }

  // The functions

  const getURL = path => {
    need(typeof path === "string", "The path must be a string");
    return new URL(config.base + path.replace(/^\//, "")).href;
  };
  const runtime = {
    id: config.id,
    get lastError() { return lastError; },
    getURL,
    getManifest: () => copy(config.manifest),
    getVersion: () => config.manifest.version,
    getPlatformInfo: (...args) => {
      const info = { ...config.platform };
      if (typeof args[0] === "function") args[0](info); else return Promise.resolve(info);
    },
    sendMessage: method("runtime.sendMessage", args => {
      // An id in front is only valid for this extension.
      if (args.length > 1 && typeof args[0] === "string" && !(args.length === 2 && isObject(args[1]) && args[0] !== config.id)) {
        need(args.shift() === config.id, "Messages to other extensions are not supported");
      }
      need(args.length > 0 && args[0] !== undefined, "A message is necessary");
      return [args[0]];
    }),
    connect: (...args) => {
      if (typeof args[0] === "string") need(args.shift() === config.id, "Connections to other extensions are not supported");
      const name = String(args[0]?.name ?? "");
      const id = crypto.randomUUID();
      const made = makePort(id, name);
      send({ connect: id, name });
      return made;
    },
    onMessage: event("runtime.onMessage"),
    onConnect: event("runtime.onConnect"),
  };

  const i18n = {
    getMessage(name, substitutions = []) {
      name = String(name).toLowerCase();
      if (!Object.hasOwn(config.messages, name)) return "";
      substitutions = Array.isArray(substitutions) ? substitutions : [substitutions];
      return config.messages[name].replace(/\$(\$|[1-9])/g, (_, which) => (which === "$" ? "$" : String(substitutions[which - 1] ?? "")));
    },
    getUILanguage: () => config.locale,
    getAcceptLanguages: callback => {
      const languages = [...navigator.languages];
      if (callback) callback(languages); else return Promise.resolve(languages);
    },
  };
  const browser = { runtime, i18n, extension: { getURL, inIncognitoContext: false } };

  if (config.permissions.includes("storage")) {
    const keys = (value, extra) => {
      need(typeof value === "string" || isTextList(value) || extra(value), "The keys are not valid");
      return value;
    };
    const area = name => {
      const changed = new ExtensionEvent();
      const storageMethod = (what, prepare) => method(`storage.${what}`, args => [name, ...prepare(args)]);
      const made = {
        get: storageMethod("get", ([wanted = null]) => [keys(wanted, value => value === null || isObject(value))]),
        getKeys: storageMethod("getKeys", () => []),
        getBytesInUse: storageMethod("getBytesInUse", ([wanted = null]) => [keys(wanted, value => value === null)]),
        set: storageMethod("set", ([items]) => { need(isObject(items), "The items must be an object"); return [items]; }),
        remove: storageMethod("remove", ([wanted]) => [keys(wanted, () => false)]),
        clear: storageMethod("clear", () => []),
        onChanged: changed,
      };
      if (config.trusted) {
        made.setAccessLevel = storageMethod("setAccessLevel", ([options]) => {
          const levels = ["TRUSTED_CONTEXTS", "TRUSTED_AND_UNTRUSTED_CONTEXTS"];
          need(isObject(options) && levels.includes(options.accessLevel), "The access level is not valid");
          return [options.accessLevel];
        });
      }
      // The host sends the changes of all areas as one event.
      const add = changed.addListener;
      changed.addListener = listener => {
        if (!changed.hasListeners()) browser.storage.onChanged.addListener(forward);
        add.call(changed, listener);
      };
      const forward = (changes, from) => { if (from === name) fire(changed, changes, from); };
      return made;
    };
    browser.storage = { local: area("local"), sync: area("sync"), session: area("session"), onChanged: event("storage.onChanged") };
  }

  if (config.trusted) {
    const freeze = names => Object.freeze(Object.fromEntries(names.map(name => [name.toUpperCase(), name])));
    Object.assign(runtime, {
      onInstalled: event("runtime.onInstalled"),
      onStartup: event("runtime.onStartup"),
      onEnabled: event("runtime.onEnabled"),
      onExtensionLoaded: event("runtime.onExtensionLoaded"),
      OnInstalledReason: freeze(["install", "update", "browser_update"]),
      OnLoadedReason: freeze(["install", "update", "browser_update", "enable", "startup", "reload"]),
    });
    if (config.permissions.includes("alarms")) {
      const name = ([wanted = ""]) => { need(typeof wanted === "string", "The name must be a string"); return [wanted]; };
      browser.alarms = {
        create: method("alarms.create", args => {
          const wanted = typeof args[0] === "string" ? args.shift() : null;
          const info = args[0];
          need(isObject(info), "The alarm needs an object with its time");
          need(info.name == null || typeof info.name === "string", "The name must be a string");
          for (const key of ["when", "delayInMinutes", "periodInMinutes"]) {
            need(info[key] == null || Number.isFinite(info[key]), `${key} must be a number`);
          }
          need(info.when == null || info.delayInMinutes == null, "Set only one of when and delayInMinutes");
          return [wanted ?? info.name ?? "", { ...info, name: wanted === null ? null : info.name }];
        }),
        get: method("alarms.get", name),
        getAll: method("alarms.getAll", () => []),
        clear: method("alarms.clear", name),
        clearAll: method("alarms.clearAll", () => []),
        onAlarm: event("alarms.onAlarm"),
      };
    }
    if (config.testing) browser.test = makeTest();
    addEventListener("load", () => send({ ready: true }), { once: true });
  }

  // `browser.test`, only while WebDriver controls the browser
  function makeTest() {
    const check = (condition, message, otherwise) => { if (!condition) throw new Error(message ?? otherwise); };
    return {
      assertTrue: (value, message) => check(value === true, message, `Expected true, got ${value}`),
      assertFalse: (value, message) => check(value === false, message, `Expected false, got ${value}`),
      assertEq: (actual, expected, message) => check(Object.is(actual, expected), message, `Expected ${expected}, got ${actual}`),
      assertThrows(run, expected, message) {
        try { run(); } catch (error) {
          if (expected instanceof RegExp) check(expected.test(error?.message), message, `Wrong error: ${error?.message}`);
          return;
        }
        check(false, typeof expected === "string" ? expected : message, "The function did not throw");
      },
      async runTests(tests) {
        for (const [index, test] of tests.entries()) {
          const testName = test.name;
          await call("test.onTestStarted", [{ testName }]);
          let result = true, message = "";
          try { await test(); } catch (error) { result = false; message = String(error?.message ?? error); }
          await call("test.onTestFinished", [{ testName, result, message, assertionDescription: testName, remainingTests: tests.length - index - 1 }]);
        }
      },
    };
  }

  globalThis.browser = browser;
  globalThis.chrome = browser;
})
