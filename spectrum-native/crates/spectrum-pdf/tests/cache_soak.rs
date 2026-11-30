//! Run in isolation with:
//!
//! ```sh
//! cargo test --offline --release -p spectrum-pdf --test cache_soak -- --ignored --nocapture
//! ```
//! Set `SPECTRUM_PDFIUM` to the PDFium library if it is outside the worktree.

use futures::executor::block_on;
use gpui_kit::RenderImage;
use spectrum_pdf::cache::{Focus, TileCache, TileKey};
use spectrum_pdf::{PageColour, PdfEngine, PdfError, PixelRect, RenderRequest};
use std::path::Path;
use std::sync::Arc;

const MIB: usize = 1 << 20;
const BUDGET: usize = 16 * MIB;
const BATCHES: usize = 12;
const REOPENS_PER_BATCH: usize = 20;

#[test]
#[ignore = "isolated release RSS measurement with real PDFium"]
fn cache_soak() {
    let engine = PdfEngine::shared().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/three-pages.pdf");
    let mut cache = TileCache::new(BUDGET);
    #[cfg(target_os = "macos")]
    let mut samples = Vec::new();
    for _ in 0..BATCHES {
        for reload in 0..REOPENS_PER_BATCH {
            let doc = block_on(engine.open(&path)).unwrap();
            for step in 0..18 {
                let scale = 2 + (step + reload) % 4;
                let page = u32::try_from(step % doc.pages.len()).unwrap();
                let colour = if step % 2 == 0 {
                    PageColour::White
                } else {
                    PageColour::Dark
                };
                let scale = u16::try_from(scale).unwrap();
                let focus = Focus {
                    doc: doc.id,
                    page,
                    scale: u32::from(scale) * 1000,
                    colour,
                };
                let y = u32::try_from(step).unwrap() * 24;
                let rects = [0, 384]
                    .map(|x| PixelRect {
                        x,
                        y,
                        width: 384,
                        height: 384,
                    })
                    .to_vec();
                let bitmaps = block_on(engine.render(RenderRequest {
                    doc: doc.id,
                    page,
                    scale: f32::from(scale),
                    colour,
                    rects,
                }))
                .unwrap();
                assert_eq!(bitmaps.len(), 2);
                for bitmap in bitmaps {
                    let key = TileKey {
                        doc: doc.id,
                        page,
                        scale: focus.scale,
                        colour,
                        tile: (bitmap.rect.x, bitmap.rect.y),
                    };
                    let bytes = bitmap.bgra.len();
                    let pixels = image::RgbaImage::from_raw(
                        bitmap.rect.width,
                        bitmap.rect.height,
                        bitmap.bgra,
                    )
                    .unwrap();
                    let image = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
                    drop_images(cache.insert(key, image, bytes, focus));
                    assert!(cache.bytes() <= BUDGET);
                }
            }
            engine.close(doc.id);
            assert!(matches!(
                block_on(engine.lines(doc.id, 0)),
                Err(PdfError::Closed)
            ));
            drop_images(cache.retain(|key| key.doc != doc.id));
            assert!(cache.is_empty());
        }
        #[cfg(target_os = "macos")]
        samples.push(macos::resident_bytes());
    }
    assert!(cache.peak() >= BUDGET - MIB && cache.peak() <= BUDGET);
    #[cfg(target_os = "macos")]
    {
        // The first quarter warms PDFium, the allocator and the shared libraries. Allow noise
        // from allocator regions while rejecting sustained growth after that warm-up.
        let steady = &samples[BATCHES / 4..];
        let span = steady.iter().max().unwrap() - steady.iter().min().unwrap();
        eprintln!("RSS samples (bytes): {samples:?}; post-warmup span: {span} bytes");
        assert!(
            span <= 8 * u64::try_from(MIB).unwrap(),
            "RSS failed to plateau"
        );
    }
}

fn drop_images(images: Vec<Arc<RenderImage>>) {
    for image in images {
        let weak = Arc::downgrade(&image);
        drop(image);
        assert!(weak.upgrade().is_none(), "evicted image still has an owner");
    }
}

#[cfg(target_os = "macos")]
#[allow(
    unsafe_code,
    reason = "Mach task_info reports this test process's current RSS"
)]
mod macos {
    #[repr(C)]
    #[derive(Default)]
    struct TaskBasicInfo {
        virtual_size: u64,
        resident_size: u64,
        resident_size_max: u64,
        user_time: [i32; 2],
        system_time: [i32; 2],
        policy: i32,
        suspend_count: i32,
    }

    unsafe extern "C" {
        static mach_task_self_: u32;
        fn task_info(task: u32, flavour: u32, info: *mut i32, count: *mut u32) -> i32;
    }

    pub fn resident_bytes() -> u64 {
        const MACH_TASK_BASIC_INFO: u32 = 20;
        let mut info = TaskBasicInfo::default();
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the Mach struct is 12 words"
        )]
        let mut count = (size_of::<TaskBasicInfo>() / size_of::<i32>()) as u32;
        // SAFETY: the layout and word count match <mach/task_info.h>; Mach writes to our buffer.
        let status = unsafe {
            task_info(
                mach_task_self_,
                MACH_TASK_BASIC_INFO,
                (&raw mut info).cast(),
                &raw mut count,
            )
        };
        assert_eq!(status, 0);
        info.resident_size
    }
}
