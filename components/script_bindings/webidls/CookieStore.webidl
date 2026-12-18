/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

// https://cookiestore.spec.whatwg.org/

[Exposed=(ServiceWorker,Window),
 SecureContext,
 Pref="dom_cookiestore_enabled"]
interface CookieStore : EventTarget {
  Promise<CookieListItem?> get(USVString name);
  Promise<CookieListItem?> get(optional CookieStoreGetOptions options = {});

  Promise<CookieList> getAll(USVString name);
  Promise<CookieList> getAll(optional CookieStoreGetOptions options = {});

  Promise<undefined> set(USVString name, USVString value);
  Promise<undefined> set(CookieInit options);

  Promise<undefined> delete(USVString name);
  Promise<undefined> delete(CookieStoreDeleteOptions options);

  [Exposed=Window]
  attribute EventHandler onchange;
};

dictionary CookieStoreGetOptions {
  USVString name;
  USVString url;
};

enum CookieSameSite {
  "strict",
  "lax",
  "none"
};

dictionary CookieInit {
  required USVString name;
  required USVString value;
  DOMHighResTimeStamp? expires = null;
  USVString? domain = null;
  USVString path = "/";
  CookieSameSite sameSite = "strict";
  boolean partitioned = false;
  long long? maxAge = null;
};

dictionary CookieStoreDeleteOptions {
  required USVString name;
  USVString? domain = null;
  USVString path = "/";
  boolean partitioned = false;
};

dictionary CookieListItem {
  USVString name;
  USVString value;
};

typedef sequence<CookieListItem> CookieList;

// https://cookiestore.spec.whatwg.org/#cookiechangeevent
// The spec declares the changed and deleted attributes as FrozenArray,
// which the bindings do not generate yet; `any` + CachedFrozenArray
// produces the same observable behavior for these readonly attributes.
[Exposed=Window, Pref="dom_cookiestore_enabled"]
interface CookieChangeEvent : Event {
  constructor(DOMString type, optional CookieChangeEventInit eventInitDict = {});
  readonly attribute /* FrozenArray<CookieListItem> */ any changed;
  readonly attribute /* FrozenArray<CookieListItem> */ any deleted;
};

dictionary CookieChangeEventInit : EventInit {
  CookieList changed;
  CookieList deleted;
};

// https://cookiestore.spec.whatwg.org/#extendablecookiechangeevent
// Pref matches ExtendableEvent's, which the bindings require for subclasses
// of conditionally exposed interfaces.
[Exposed=ServiceWorker,
 Pref="dom_serviceworker_enabled"]
interface ExtendableCookieChangeEvent : ExtendableEvent {
  constructor(DOMString type, optional ExtendableCookieChangeEventInit eventInitDict = {});
  readonly attribute /* FrozenArray<CookieListItem> */ any changed;
  readonly attribute /* FrozenArray<CookieListItem> */ any deleted;
};

dictionary ExtendableCookieChangeEventInit : ExtendableEventInit {
  CookieList changed;
  CookieList deleted;
};

[SecureContext]
partial interface Window {
  [SameObject, Pref="dom_cookiestore_enabled"] readonly attribute CookieStore cookieStore;
};

// https://cookiestore.spec.whatwg.org/#service-worker-global-scope
partial interface ServiceWorkerGlobalScope {
  [SameObject, Pref="dom_cookiestore_enabled"] readonly attribute CookieStore cookieStore;
  attribute EventHandler oncookiechange;
};
