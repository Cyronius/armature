# AVIF and JPEG XL pictures

Armature decodes AVIF and JPEG XL pictures. Upstream Servo does not. The code is in `components/pixels`.

| Format | Decoder | Files |
| --- | --- | --- |
| AVIF | `rav1d`, without assembler, and an own reader for the container | `avif.rs`, `avif_container.rs` |
| JPEG XL | `jxl`, the Rust library of the libjxl project | `jxl.rs` |
| Color conversion | `moxcms` | `color.rs` |

## What works

- Both formats show in `<img>`, `<picture>`, CSS images, canvas and `createImageBitmap()`.
- Still and moving pictures, alpha, rotation, mirror, a crop (`clap`), and AVIF pictures made of a grid.
- 8, 10 and 12 bits for each color, and all chroma formats. The output always has 8 bits.
- Color profiles, and the PQ and HLG curves. A bright picture is mapped to the range of a usual display.
- The `Accept` header, `<source type>` and the type detection name both formats.

## Rules

- A damaged or too large file gives the normal picture error, and so does a cut AVIF file. A cut JPEG XL file shows the
  part that arrived, as in Firefox. A cut animation ends with its last complete frame.
- The container reader is strict, so a cut moving picture does not show its first picture as a still one.
- `rav1d` stops the whole process when it panics. With a frame delay of 2 and a drain call, damaged files reach no
  panic: 340,000 damaged AVIF and 85,000 damaged JPEG XL files gave no crash.
- Pictures of one animation take at most 512 MB. The rest of a longer animation is left out.
- JPEG XL files with the gamma 1/2.2 and sRGB primaries count as sRGB. PNG tools write this value as their stand-in for
  sRGB, and Armature ignores it in PNG files too. So one picture has the same colors in both formats.
- The JPEG XL library adds noise when it makes 8 bits from more. Armature takes 16 bits and rounds them itself.

## Speed

A picture with 12 megapixels, on the Windows computer of the measurement notes:

| File | Time |
| --- | --: |
| AVIF, usual | 0.15 to 0.20 s |
| AVIF, worst case (noise) | 0.46 s |
| JPEG XL, smooth | 0.43 s |
| JPEG XL, noise | 0.91 s |

The assembler parts of `rav1d` need the program `nasm` for each build. They are off, because the picture is ready in
less than one second without them.

## What is missing

- `ImageDecoder` of WebCodecs.
- Parts of a JPEG XL file while it still loads (progressive display).
- A wide color gamut and HDR on the display.
