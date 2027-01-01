# Page processes

Each event loop runs in a process of its own, so roughly one for each site in each tab. The network, storage, paint and
the shell stay in the main process. This is the default for a browser window on Windows. Elsewhere, and in headless runs,
`-M` turns it on.

To go back to one process, turn off "Keep a crash inside its tab" in Settings (the setting `pageProcesses`), and start
Armature again. `--single-process` does the same for one run, for example when page processes cannot start.

The aim is to contain crashes, not attacks: on Windows a page process has no sandbox and has all rights of the user.

- **A process that ends:** each process holds one end of a channel, its lifeline. When the channel closes while the event
  loop still has documents, `Constellation::handle_process_ended` gives their tabs the crash page
  (`components/default-resources/resources/crash.html`). A cross-site frame that crashes takes its whole tab with it.
- **Tabs that links open:** a tab without an opener (`target=_blank`, a middle click, `noopener`) starts a browsing context
  group of its own, and with it a process. A window that keeps its opener shares the process of the same site.
- **The crash page** has the address and the sandbox flags of the page that stopped, so that its Reload works and the next
  page can run scripts. It never gets the event loop that stopped.
- **A load right after a crash** takes the place of the crash page (`replace_first_load`).
- **A page that closes** has 10 seconds to answer (`TIME_TO_CLOSE`). When every document of a process was asked to close and
  one does not answer, the constellation ends the process. An endless script would otherwise run for ever. When the whole
  browser exits, the time is 2 seconds (`TIME_TO_CLOSE_AT_EXIT`), and the windows go off the screen before the pages close.
- **A display list must always be read**, also when nobody shows it (`discard_display_list`). On Windows its sender waits
  in the pipe until the main process has read it. The page would otherwise never answer that it closed.
- **A synchronous request** looks every 100 ms whether its page has to close, because that wait gets no message about it.
- **A page that does not answer:** the shell asks a page that leaves an event or a reload without an answer for 3 seconds
  whether it still runs (`Chrome::watch_silences`). The question goes to every process that has a document of the tab
  (`WebView::ask_whether_page_runs`), so a cross-site frame that hangs counts too. After 5 more seconds the user can stop
  the page: `WebView::stop_page` ends the processes that did not answer, and their tabs get the crash page. Without page
  processes there is no such question.
- **A new page never joins a process that is about to end:** when all documents of an event loop close, the next page gets
  another one.
- **A process that cannot start** is an error for that load only. The browser goes on.
- **A service must outlive its pages:** the page that asked can be gone before it gets the answer. So a service in the main
  process does not `unwrap` a send to a page or a receive from one.
- **The interface** is a page as well. After a crash the shell loads it again (`Chrome::restart`), and gives it the tabs and
  settings. When it crashes a fourth time in a minute, it stays off, so that a lasting fault makes no loop.
- **The end of the browser:** on Windows the processes are in a job object, which ends them when the main process ends in
  any way.
- **Crash logs:** a page process writes its own file to the `crashes` folder (see `profile-data.md`). It gets the
  place of the profile in the environment variable `ARMATURE_CRASH_PROFILE`.

## Measured (Windows, 2026-12-27)

| | One process | Page processes |
|---|---|---|
| 50 loaded tabs, private memory (1 run) | 892 MB | 1,510 MB |
| Start to loaded page, median of 8 | 235 ms | 261 ms |
| One change of site, median of 8 | 51 ms | 20 ms |

## Known differences

- A second message to a page can come later than with one process. Tests that depend on this order:
  `navigating-across-documents/refresh/same-document-refresh.html` and
  `pagereveal/order-in-new-document-navigation-iframe.html`.
- A page that leaves with an open request loses the request, but stays in memory for "Back". It then waits forever.
  This is not new, but the start of a process makes it more frequent:
  `links-created-by-a-and-area-elements/rel-opener-prevents-browsing-context-group-change.tentative.html`.
- `cross-origin-opener-policy/resource-popup.https.html` changes from run to run.
- `ServiceWorkerGlobalScope/unregister.https.html`: a page still finds a registration right after the worker removed it.
  Service workers are off by default.
- Not tested in this mode: video, WebNN, speech and WebRTC (the Windows build has no media support), passkeys, the file
  chooser and screen readers.
