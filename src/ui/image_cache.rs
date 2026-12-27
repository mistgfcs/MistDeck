use std::collections::HashMap;
use std::sync::Arc;

use gpui::{
    App, Context, ImageCache, ImageCacheError, ImageCacheItem, RenderImage, Resource, Window, hash,
};

pub struct LruImageCache {
    max_items: usize,
    usages: Vec<u64>,
    cache: HashMap<u64, ImageCacheItem>,
}

impl LruImageCache {
    pub fn new(max_items: usize, cx: &mut Context<Self>) -> Self {
        cx.on_release(|cache, cx| {
            for (_, item) in std::mem::take(&mut cache.cache) {
                if let Some(Ok(image)) = item.get() {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();

        Self {
            max_items,
            usages: Vec::with_capacity(max_items),
            cache: HashMap::with_capacity(max_items),
        }
    }

    /// Starts decoding `resource` into the cache in the background if not already present.
    pub fn preload(&mut self, resource: &Resource, cx: &mut App) {
        let key = hash(resource);
        if self.cache.contains_key(&key) {
            if let Some(pos) = self.usages.iter().position(|k| *k == key) {
                self.usages.remove(pos);
            }
            self.usages.insert(0, key);
            return;
        }

        if self.usages.len() >= self.max_items
            && let Some(oldest) = self.usages.pop()
            && let Some(item) = self.cache.remove(&oldest)
            && let Some(Ok(image)) = item.get()
        {
            cx.drop_image(image, None);
        }

        let item = ImageCacheItem::new(resource, cx);
        self.cache.insert(key, item);
        self.usages.insert(0, key);
    }

    /// Returns `true` if `resource` is cached and decoded without error.
    pub fn is_loaded(&self, resource: &Resource) -> bool {
        let key = hash(resource);
        matches!(self.cache.get(&key).and_then(ImageCacheItem::get), Some(Ok(_)))
    }
}

impl ImageCache for LruImageCache {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let key = hash(resource);

        if let Some(item) = self.cache.get_mut(&key) {
            if let Some(pos) = self.usages.iter().position(|k| *k == key) {
                self.usages.remove(pos);
            }
            self.usages.insert(0, key);
            return item.use_image(window);
        }

        if self.usages.len() >= self.max_items
            && let Some(oldest) = self.usages.pop()
            && let Some(item) = self.cache.remove(&oldest)
            && let Some(Ok(image)) = item.get()
        {
            cx.drop_image(image, Some(window));
        }

        let item = ImageCacheItem::new(resource, cx);
        let result = item.use_image(window);
        self.cache.insert(key, item);
        self.usages.insert(0, key);

        result
    }
}
