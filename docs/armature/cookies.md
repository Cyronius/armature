# The `SameSite` rule of cookies

Servo stores the `SameSite` attribute and never uses it. Armature applies it, for HTTP requests, web sockets,
`document.cookie` and `cookieStore`. The rule is in `components/shared/net/same_site.rs`, and `CookieStorage` asks it for
each cookie that it hands out or stores. The preference `network_cookie_same_site_enabled` turns it off.

"Site" is the scheme and the registrable domain, so `http` and `https` of one domain are two sites.

| Context | When | `Strict` | `Lax` | No `SameSite` | `None` |
|---|---|---|---|---|---|
| `SameSite` | The page, all pages above it, the starter and all redirects are of the site, or the user started the load | sent | sent | sent | sent |
| `CrossSitePage` | Another site opens a page in the whole tab (GET) | no | sent | sent | sent |
| `CrossSiteForm` | Another site sends a form in the whole tab | no | no | for 2 minutes after a change | sent |
| `CrossSite` | A frame, a script, an image or a socket of another site | no | no | no | sent |

- **Storage:** in the context `CrossSite`, only `None` cookies are stored. `None` without `Secure` is never stored.
- **The 2 minutes** are the exception of Chromium for sign-ins that come back with a form. A cookie that a site sets again
  with the same value does not become fresh (`ServoCookie::last_update`).
- **Redirects** through another site count as that site, as in the standard and in Firefox. Chromium does not do this.
- **The starter of a load:** `LoadData::starter` is the page that started it. A typed address, a bookmark and a restored tab
  have the user as starter. The user's reload, "Back" and the Reload button of the crash page keep the first starter
  (`first_load_origin`). `location.reload()` makes the page the starter.
- **"Open link in new tab" and the middle click** have the page of the link as starter.
- **Downloads** count as a page in the whole tab. A download that the shell starts names its page in
  `DownloadRequest::new`. Without a page the user is the starter.
- **A request without a client and without a starter** counts as `CrossSite`. New code that sends requests for the user must
  set `RequestBuilder::load_starter`.
- **No filter:** the embedder API, WebDriver and the developer tools see all cookies.

Not done: partitioned cookies (`Partitioned`), a block of third-party cookies, and requests that a service worker passes
on, which count as requests of the worker's site.
