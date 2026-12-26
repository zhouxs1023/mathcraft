//! Verifies the conservative `ImageTools` package surface.

use mathcraft::packages::handles;
use mathcraft::symbolic::pipeline::{evaluate, Term};
use mathcraft::symbolic::render::render;

fn symbolic(expr: &str) -> String {
    let resolve = |name: &str| Term::Var(name.to_owned());
    let term = evaluate(expr, resolve).expect("parses: {expr}");
    render(&term, 10)
}

#[test]
fn image_tools_image_tools_stays_unevaluated() {
    assert!(handles("ImageTools"));
    assert!(symbolic("with(ImageTools)").contains("ImageTools"));
    let out = symbolic("ImageTools[ImageTools]()");
    assert!(out.starts_with("ImageTools(ImageTools"), "unexpected: {out}");
}

#[test]
fn image_tools_read_image_stays_unevaluated() {
    assert!(handles("ReadImage"));
    assert!(symbolic("with(ImageTools)").contains("ReadImage"));
    let out = symbolic("ImageTools[ReadImage](f)");
    assert!(out.starts_with("ImageTools(ReadImage"), "unexpected: {out}");
}

#[test]
fn image_tools_write_image_stays_unevaluated() {
    assert!(handles("WriteImage"));
    assert!(symbolic("with(ImageTools)").contains("WriteImage"));
    let out = symbolic("ImageTools[WriteImage](img, f)");
    assert!(out.starts_with("ImageTools(WriteImage"), "unexpected: {out}");
}

#[test]
fn image_tools_image_stays_unevaluated() {
    assert!(handles("Image"));
    assert!(symbolic("with(ImageTools)").contains("Image"));
    let out = symbolic("ImageTools[Image](data)");
    assert!(out.starts_with("ImageTools(Image"), "unexpected: {out}");
}

#[test]
fn image_tools_convert_image_stays_unevaluated() {
    assert!(handles("ConvertImage"));
    assert!(symbolic("with(ImageTools)").contains("ConvertImage"));
    let out = symbolic("ImageTools[ConvertImage](img, fmt)");
    assert!(out.starts_with("ImageTools(ConvertImage"), "unexpected: {out}");
}

#[test]
fn image_tools_grayscale_stays_unevaluated() {
    assert!(handles("Grayscale"));
    assert!(symbolic("with(ImageTools)").contains("Grayscale"));
    let out = symbolic("ImageTools[Grayscale](img)");
    assert!(out.starts_with("ImageTools(Grayscale"), "unexpected: {out}");
}

#[test]
fn image_tools_rgb_to_gray_stays_unevaluated() {
    assert!(handles("RGBToGray"));
    assert!(symbolic("with(ImageTools)").contains("RGBToGray"));
    let out = symbolic("ImageTools[RGBToGray](img)");
    assert!(out.starts_with("ImageTools(RGBToGray"), "unexpected: {out}");
}

#[test]
fn image_tools_blur_stays_unevaluated() {
    assert!(handles("Blur"));
    assert!(symbolic("with(ImageTools)").contains("Blur"));
    let out = symbolic("ImageTools[Blur](img, 2)");
    assert!(out.starts_with("ImageTools(Blur"), "unexpected: {out}");
}

#[test]
fn image_tools_edge_detect_stays_unevaluated() {
    assert!(handles("EdgeDetect"));
    assert!(symbolic("with(ImageTools)").contains("EdgeDetect"));
    let out = symbolic("ImageTools[EdgeDetect](img)");
    assert!(out.starts_with("ImageTools(EdgeDetect"), "unexpected: {out}");
}

#[test]
fn image_tools_resize_image_stays_unevaluated() {
    assert!(handles("ResizeImage"));
    assert!(symbolic("with(ImageTools)").contains("ResizeImage"));
    let out = symbolic("ImageTools[ResizeImage](img, 100, 100)");
    assert!(out.starts_with("ImageTools(ResizeImage"), "unexpected: {out}");
}

#[test]
fn image_tools_rotate_image_stays_unevaluated() {
    assert!(handles("RotateImage"));
    assert!(symbolic("with(ImageTools)").contains("RotateImage"));
    let out = symbolic("ImageTools[RotateImage](img, 90)");
    assert!(out.starts_with("ImageTools(RotateImage"), "unexpected: {out}");
}

#[test]
fn image_tools_histogram_stays_unevaluated() {
    assert!(handles("Histogram"));
    assert!(symbolic("with(ImageTools)").contains("Histogram"));
    let out = symbolic("ImageTools[Histogram](img)");
    assert!(out.starts_with("ImageTools(Histogram"), "unexpected: {out}");
}

#[test]
fn image_tools_threshold_image_stays_unevaluated() {
    assert!(handles("ThresholdImage"));
    assert!(symbolic("with(ImageTools)").contains("ThresholdImage"));
    let out = symbolic("ImageTools[ThresholdImage](img, 128)");
    assert!(out.starts_with("ImageTools(ThresholdImage"), "unexpected: {out}");
}

#[test]
fn image_tools_package_exports_all_requested_commands() {
    let exports = symbolic("with(ImageTools)");
    for name in [
        "ImageTools",
        "ReadImage",
        "WriteImage",
        "Image",
        "ConvertImage",
        "Grayscale",
        "RGBToGray",
        "Blur",
        "EdgeDetect",
        "ResizeImage",
        "RotateImage",
        "Histogram",
        "ThresholdImage",
    ] {
        assert!(handles(name), "{name} should be owned by ImageTools");
        assert!(exports.contains(name), "{name} missing from {exports}");
    }
}

#[test]
fn image_tools_package_is_registered() {
    assert!(handles("ImageTools"));
    assert!(symbolic("with(ImageTools)").starts_with('['));
}
