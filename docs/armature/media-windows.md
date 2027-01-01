# Video and sound on Windows

Windows builds play video and sound with the decoders of Windows (Media Foundation). They need no other library, and the
installer contains no codec. The build selects this with the feature `media-windows`. `media-stack = "dummy"` in
`.servobuild` builds without any player, and `"gstreamer"` uses GStreamer.

| Part | Place |
| --- | --- |
| File readers and codec parsers, ported from Ladybird | `components/media/demux` |
| Data store, decoders, player, sound output | `components/media/backends/windows` |

## What plays

| | |
| --- | --- |
| Files | MP4, WebM, Matroska, Ogg, MP3, FLAC, WAV, ADTS |
| Video | H.264, H.265, VP8, VP9, AV1 |
| Sound | AAC, MP3, Opus, Vorbis, FLAC, PCM, A-law, mu-law |

VP9, AV1, H.265 and Vorbis come from packages of the Microsoft Store. Most computers have them. The player asks Windows
for each codec once, and `canPlayType()` gives "" for a codec that is missing.

## How the player works

- **Data.** A file up to 8 MB stays in memory. For a larger file only the part near the current position does. The
  download stops when it is far enough ahead, and a new request with a byte range gets the rest. For a server without
  byte ranges, the player keeps the file in a temporary file. Windows deletes it when the player closes.
- **Pictures.** The decoder works three pictures ahead. A picture goes to WebRender as I420 (brightness and colors apart),
  which takes 3 MB for 1080p and not 8 MB, and the graphics card converts the color. Only a canvas or WebGPU gets a BGRA
  copy. This matters because the graphics driver keeps ten or more old pictures.
- **Time.** The sound device gives the time, and the pictures follow it. Without sound the clock of the computer does.
- **Seek.** The player starts at the key picture before the position, and drops all pictures up to the exact position.
- **Rest.** A player that is paused for ten seconds closes its decoders and the sound device.
- **Load on demand.** `mfplat.dll` and the decoders load at the first media file, in the process of that page only. The
  decoders leave after the last player closes. `mfplat.dll` and two DLLs that it needs can stay until the page process
  ends.
- **Errors.** A damaged file gives the normal media error. An internal error stops only the one player.

Web Audio uses the same sound output. It opens the device only while the audio context runs. `decodeAudioData()` uses the
same readers and decoders.

## Tests

- `cargo test -p servo-media-demux` has the tests of Ladybird. `cargo test -p servo-media-windows` needs Windows with the
  codecs above.
- Web tests use `--pref=media_sound_device_enabled=false`, which `mach test-wpt` adds. The sound then has the right
  timing, but goes nowhere.

## Limits

- No Media Source, so sites such as YouTube do not play yet.
- No video calls, no camera and no microphone. The WebRTC library opens a port on all network addresses, which makes
  Windows show a firewall question.
- The processor decodes the video, not the graphics card.
- The pitch of the sound changes with the speed.
- HDR video shows without tone mapping. Only video with 4:2:0 color and 8 or 10 bits plays.
- The temporary file for servers without byte ranges also exists in a private window while the video is open.
