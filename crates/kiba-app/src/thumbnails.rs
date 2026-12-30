use crate::state::KibaApp;
use gpui::{Context, RenderImage};
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::Arc,
};
type Key = (PathBuf, i64, u64);

#[derive(Default)]
pub struct Thumbnails {
    pending: HashSet<Key>,
    ready: VecDeque<(Key, Option<Arc<RenderImage>>)>,
}
fn decode(path: &std::path::Path) -> Option<Arc<RenderImage>> {
    if path.is_dir() {
        let mut canvas = image::RgbaImage::new(320, 200);
        let mut found = 0;
        for file in std::fs::read_dir(path)
            .ok()?
            .flatten()
            .take(80)
            .filter(|e| {
                !e.file_name().to_string_lossy().starts_with('.')
                    && kiba_core::is_previewable_image(&e.path())
                    && e.file_type().is_ok_and(|t| t.is_file())
            })
            .take(4)
        {
            if let Some(img) = read_small(&file.path()) {
                let tile = img.resize_to_fill(156, 96, image::imageops::FilterType::Triangle);
                image::imageops::overlay(
                    &mut canvas,
                    &tile.to_rgba8(),
                    (found % 2) * 164,
                    (found / 2) * 104,
                );
                found += 1;
            }
        }
        if found == 0 {
            return None;
        }
        return Some(render_pixels(canvas));
    }
    Some(render_pixels(read_small(path)?.into_rgba8()))
}
fn read_small(path: &std::path::Path) -> Option<image::DynamicImage> {
    if !path.metadata().ok()?.is_file() {
        return None;
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    use image::ImageDecoder;
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok();
    let mut thumb = image::DynamicImage::from_decoder(decoder)
        .ok()?
        .thumbnail(320, 200);
    if let Some(o) = orientation {
        thumb.apply_orientation(o);
    }
    Some(thumb)
}
fn render_pixels(mut data: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in data.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(data)]))
}
impl Thumbnails {
    pub fn get(&mut self, key: Key, cx: &mut Context<KibaApp>) -> Option<Arc<RenderImage>> {
        if let Some(i) = self.ready.iter().position(|(k, _)| k == &key) {
            let entry = self.ready.remove(i)?;
            let result = entry.1.clone();
            self.ready.push_back(entry);
            return result;
        }
        if self.pending.len() >= 3 || !self.pending.insert(key.clone()) {
            return None;
        }
        let path = key.0.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { decode(&path) })
                .await;
            let _ = this.update(cx, |app, cx| {
                let cache = &mut app.thumbnails;
                cache.pending.remove(&key);
                cache.ready.push_back((key, result));
                if cache.ready.len() > 256 {
                    if let Some((_, Some(old))) = cache.ready.pop_front() {
                        cx.drop_image(old, None);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        None
    }
}

#[test]
fn scales_image_and_rejects_invalid_data() {
    let dir = std::env::temp_dir().join(format!("kiba-thumbs-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("file.png");
    image::RgbaImage::new(1024, 512).save(&path).unwrap();
    let thumb = decode(&path).unwrap();
    assert_eq!(thumb.size(0).width.0, 320);
    assert_eq!(thumb.size(0).height.0, 160);
    assert_eq!(decode(&dir).unwrap().size(0).height.0, 200);
    std::fs::rename(&path, dir.join(".private.png")).unwrap();
    assert!(decode(&dir).is_none());
    std::fs::write(&path, b"not an image").unwrap();
    assert!(decode(&path).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
