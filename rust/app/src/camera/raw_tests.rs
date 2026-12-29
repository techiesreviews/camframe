use super::*;

const RAW: [FrameFormat; 5] =
    [FrameFormat::NV12, FrameFormat::YUYV, FrameFormat::RAWRGB, FrameFormat::RAWBGR, FrameFormat::GRAY];

// Keep the original full conversion and crop independent of the sampler. The old crop sliced a
// whole row before choosing columns. A partial last row used to panic if the crop reached it.
fn reference(source: &BgraFrame, view: OutputView) -> Option<DisplayFrame> {
    let (w, h) = (source.width, source.height);
    let (width, height) = (view.width.max(1), view.height.max(1));
    let (left, top, sw, sh) =
        visible_source_rect((w, h), (f64::from(width), f64::from(height)), view.position, view.zoom);
    let stride = w as usize * 4;
    let mut bytes = Vec::new();
    for dy in 0..height {
        let v = (dy as f32 + 0.5) / height as f32;
        let y = (top as f32 + v * sh as f32).clamp(0.0, (h - 1) as f32) as usize;
        let row = source.bytes.get(y * stride..(y + 1) * stride)?;
        for dx in 0..width {
            let u = (dx as f32 + 0.5) / width as f32;
            let u = if view.mirror { 1.0 - u } else { u };
            let x = (left as f32 + u * sw as f32).clamp(0.0, (w - 1) as f32) as usize;
            bytes.extend_from_slice(&row[x * 4..x * 4 + 4]);
        }
    }
    Some(DisplayFrame { source: (w, h), image: BgraFrame { width, height, bytes } })
}

fn check_frame(format: FrameFormat, data: &[u8], w: u32, h: u32, view: OutputView, expected: Option<DisplayFrame>) {
    let handoff = FrameHandoff::default();
    let slot = CameraSlot::default();
    *lock_unpoisoned(&slot.view) = Some(view);
    let (wake, woken) = async_channel::unbounded();
    let frame = Buffer::new(nokhwa::utils::Resolution::new(w, h), data, format);
    decode_and_show(0, frame, &handoff, &slot, &wake);
    let shown = lock_unpoisoned(&slot.frame).take();
    let context = || format!("{format:?} {w}x{h}, {} bytes, {view:?}", data.len());
    assert_eq!(lock_unpoisoned(&handoff.state).bad_frames, u32::from(expected.is_none()), "{}", context());
    assert_eq!(woken.len(), usize::from(expected.is_some()), "{}", context());
    assert_eq!(shown.is_some(), expected.is_some(), "{}", context());
    if let (Some(shown), Some(expected)) = (shown, expected) {
        assert_eq!(shown.source, expected.source, "{}", context());
        let (actual, wanted) = (shown.image, expected.image);
        assert_eq!((actual.width, actual.height), (wanted.width, wanted.height), "{}", context());
        assert!(actual.bytes == wanted.bytes, "different pixels for {}", context());
    }
}

#[test]
fn raw_frames_match_full_conversion_and_crop() {
    for format in RAW {
        for (w, h) in [(1u32, 1u32), (2, 2), (3, 4), (4, 3), (5, 5), (8, 6), (12, 16), (32, 18)] {
            let pixels = (w * h) as usize;
            let len = match format {
                FrameFormat::NV12 => pixels + pixels / 2,
                FrameFormat::YUYV => pixels * 2,
                FrameFormat::RAWRGB | FrameFormat::RAWBGR => pixels * 3,
                FrameFormat::GRAY => pixels,
                FrameFormat::MJPEG => unreachable!(),
            };
            let data: Vec<_> = (0..len + 7).map(|i| (i * 73 + i / 7 * 31 + 17) as u8).collect();
            for size in [len, len + 7, len - 1, pixels / 2, 0] {
                let data = &data[..size];
                let decoded = decode_to_bgra(format, data, w, h);
                let valid_size = format != FrameFormat::NV12 || (w.is_multiple_of(2) && h.is_multiple_of(2));
                assert_eq!(decoded.is_some(), size >= len && valid_size, "{format:?} {w}x{h}, {size} bytes");
                for (width, height) in [(0, 0), (1, 2), (3, 1), (4, 3), (3, 5), (9, 7)] {
                    for (x, y, zoom) in [(0., 0., 100), (50., 50., 100), (23.5, 81., 135), (100., 100., 250)] {
                        for mirror in [false, true] {
                            let view = OutputView { width, height, mirror, position: CameraPosition { x, y }, zoom };
                            check_frame(
                                format,
                                data,
                                w,
                                h,
                                view,
                                decoded.as_ref().and_then(|frame| reference(frame, view)),
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn invalid_frame_sizes_count_as_decode_failures() {
    let tiny = OutputView { width: 1, height: 1, ..OutputView::default() };
    let huge = OutputView { width: u32::MAX, height: u32::MAX, ..tiny };
    for format in RAW {
        for (w, h) in [(0, 2), (2, 0), (u32::MAX - 1, u32::MAX - 1), (u32::MAX, u32::MAX)] {
            check_frame(format, &[0; 12], w, h, tiny, None);
        }
        check_frame(format, &[0; 12], 2, 2, huge, None);
    }
}

#[test]
fn a_resize_during_conversion_uses_the_latest_view() {
    let data: Vec<u8> = (0..64).collect();
    let latest = OutputView { width: 3, height: 2, mirror: false, ..OutputView::default() };
    let decoded = decode_to_bgra(FrameFormat::GRAY, &data, 8, 8).unwrap();
    let expected = reference(&decoded, latest).unwrap();
    for width in [1, 8] {
        let first = OutputView { width, height: width, ..OutputView::default() };
        let mut views = [first, latest].into_iter();
        let shown = decode_for_display(FrameFormat::GRAY, &data, 8, 8, || views.next().unwrap()).unwrap();
        assert_eq!(shown.image.bytes, expected.image.bytes);
    }
}
