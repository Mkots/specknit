# The demo video

A silent video of 35 seconds, made with [fframes](https://github.com/dmtrKovalenko/fframes): a requirement changes, the
tests stay green, and `specknit trace` names what was made for the old one.

```sh
cargo run --release -- preview             # a window that plays the video
cargo run --release -- strip all -n 12     # a contact sheet
cargo run --release -- render -o demo.mp4
```

The first build takes some minutes and downloads FFmpeg and Skia. It was made on macOS and uses Metal.

- `src/lib.rs` has the scenes. The times and the sentences are constants near the top.
- `captures/` has what Vitest and specknit 0.7.0 printed for a project with one requirement, before and after the code
  followed it. The video shows this output: the two lines with results from Vitest, and all of `specknit trace`, wrapped.
  Record it again when the output of `specknit trace` changes.
- The website shows the video from `site/public/demo.mp4`, with a frame of it in `demo.jpg`. The README links to a copy that was
  uploaded to GitHub, as GitHub plays only those. After a change, replace all three.
- `media/` has the logo and the fonts of the website: Bricolage Grotesque, Onest and JetBrains Mono, all under the
  SIL Open Font License 1.1, see `licenses/`.
