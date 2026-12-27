use fframes::{EncoderOptions, RenderOptions, StaticMediaProvider, cli};
#[cfg(all(
    feature = "dynamic-linking",
    any(target_os = "macos", target_os = "linux"),
    not(target_feature = "crt-static")
))]
use fframes_dylib as _;
use fframes_skia_renderer::{SkiaFFramesRenderer, SkiaPipelineConfig, metal::SkiaMetalCtx};
use specknit_demo::{DemoMedia, DemoVideo, HEIGHT, WIDTH};
use std::process::ExitCode;

fn main() -> ExitCode {
    let media = DemoMedia::prepare().expect("media");
    let video = DemoVideo::new();
    let gpu = SkiaMetalCtx::new(WIDTH, HEIGHT).expect("GPU context");
    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            video_encoder_options: EncoderOptions {
                preferred_encoder: Some("libx264"),
                codec_params: Some(&[("crf", "18"), ("preset", "medium"), ("tune", "animation")]),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .backend(
        SkiaFFramesRenderer::new_metal(&gpu, SkiaPipelineConfig::default()).expect("skia renderer"),
    )
    .preview(fframes_native_player::cli_preview)
    .run()
}
