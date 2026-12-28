# Page processes

With `-M`, each event loop runs in a process of its own, so roughly one for each site in each tab. The network, storage,
paint and the shell stay in the main process. Without `-M`, which is the default, everything is in one process.

The aim is to contain crashes, not attacks: on Windows a page process has no sandbox and has all rights of the user.

- **A process that ends:** each process holds one end of a channel, its lifeline. When the channel closes while the event
  loop still has documents, `Constellation::handle_process_ended` gives their tabs the crash page
  (`components/default-resources/resources/crash.html`). A cross-site frame that crashes takes its whole tab with it.
- **A load right after a crash** takes the place of the crash page (`replace_first_load`).
- **A process that cannot start** is an error for that load only. The browser goes on.
- **A service must outlive its pages:** the page that asked can be gone before it gets the answer. So a service in the main
  process does not `unwrap` a send to a page or a receive from one.
- **The interface** is a page as well. After a crash the shell loads it again (`Chrome::restart`), and gives it the tabs and
  settings. When it crashes a fourth time in a minute, it stays off, so that a lasting fault makes no loop.
- **The end of the browser:** on Windows the processes are in a job object, which ends them when the main process ends in
  any way.
- **Crash logs:** a page process writes its own file to the `crashes` folder (see `profile-data.md`). It gets the
  place of the profile in the environment variable `ARMATURE_CRASH_PROFILE`.
