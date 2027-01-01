//! Validates the MediaPipe selfie-multiclass segmenter loads and runs in tract-onnx
//! (the backend runtime) and produces a sensible skin/clothes separation on a real photo.

use tract_onnx::prelude::*;

fn run_segmenter(photo: &str) -> [u32; 6] {
    let model_path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/selfie_multiclass.onnx");
    let model = tract_onnx::onnx()
        .model_for_path(model_path)
        .expect("model file present")
        .with_input_fact(0, f32::fact([1, 256, 256, 3]).into())
        .expect("input fact")
        .into_optimized()
        .expect("optimize")
        .into_runnable()
        .expect("runnable");

    let img = image::open(photo).expect("photo").to_rgb8();
    let small = image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Triangle);
    let mut data = Vec::with_capacity(256 * 256 * 3);
    for y in 0..256 {
        for x in 0..256 {
            let p = small.get_pixel(x, y);
            for c in 0..3 {
                data.push(p[c] as f32 / 255.0);
            }
        }
    }
    let input = Tensor::from_shape(&[1, 256, 256, 3], &data).expect("tensor");
    let out = model.run(tvec!(input.into())).expect("inference");
    let view = out[0].to_array_view::<f32>().expect("f32 output");
    assert_eq!(view.shape(), &[1, 256, 256, 6], "output shape");

    let mut counts = [0u32; 6];
    for y in 0..256 {
        for x in 0..256 {
            let mut best = 0;
            let mut bv = f32::NEG_INFINITY;
            for c in 0..6 {
                let v = view[[0, y, x, c]];
                if v > bv {
                    bv = v;
                    best = c;
                }
            }
            counts[best] += 1;
        }
    }
    counts
}

#[test]
fn multiclass_segmenter_runs_in_tract_on_real_photos() {
    // classes: 0 bg, 1 hair, 2 body-skin, 3 face-skin, 4 clothes, 5 others
    for photo in [
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../data/thai200/photos/m001.jpg"
        ),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../data/thai200/photos/f001.jpg"
        ),
    ] {
        // Sample photos live under gitignored data/; skip when absent (e.g. fresh clone).
        if !std::path::Path::new(photo).exists() {
            println!("skipping {photo}: sample photo not present");
            continue;
        }
        let c = run_segmenter(photo);
        let skin = c[2] + c[3];
        let total: u32 = c.iter().sum();
        println!(
            "{photo}: bg={} hair={} body-skin={} face-skin={} clothes={} others={} | skin={}",
            c[0], c[1], c[2], c[3], c[4], c[5], skin
        );
        assert!(skin > 0, "expected some skin pixels for {photo}");
        // Skin must be a strict subset: the segmenter separated clothes/hair/background
        // out instead of labelling the whole frame as skin.
        assert!(
            skin < total,
            "skin should not cover the whole frame for {photo}"
        );
        assert!(
            c[0] + c[1] + c[4] + c[5] > 0,
            "expected non-skin regions (bg/hair/clothes) for {photo}"
        );
    }
}
