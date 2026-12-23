//! Cover reads: memory first, then disk, then the server.
use super::{
    api::{Client, CoverBytes, CoverSize, RequestError},
    backend::{Cover, decode_cover},
};
use std::sync::Arc;

mod store;

/// Local covers never wait for the network, and fetches release their slot before decoding.
pub(super) struct Covers {
    store: store::Store,
    fetches: tokio::sync::Semaphore,
    decodes: tokio::sync::Semaphore,
}

struct LocalCover {
    size: CoverSize,
    saved: store::Saved,
    cover: Cover,
}

impl Covers {
    pub fn new(root: std::path::PathBuf) -> Self {
        Self {
            store: store::Store::new(root),
            fetches: tokio::sync::Semaphore::new(4),
            decodes: tokio::sync::Semaphore::new(4),
        }
    }

    pub async fn clear(self: &Arc<Self>) {
        self.blocking(|store| store.clear()).await;
    }

    async fn blocking<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&store::Store) -> T + Send + 'static,
    ) -> Option<T> {
        let _permit = self.decodes.acquire().await.ok()?;
        let this = self.clone();
        tokio::task::spawn_blocking(move || work(&this.store))
            .await
            .ok()
    }

    pub async fn run(
        self: &Arc<Self>,
        size: CoverSize,
        client: Client,
        id: &str,
        cached: Option<Arc<[u8]>>,
        publish: impl Fn(Result<Cover, RequestError>),
    ) {
        if let Some(bytes) = cached {
            return publish(self.decode(bytes, size).await);
        }
        if size == CoverSize::Original {
            return publish(match self.fetch(&client, id, size, None).await {
                Ok(Some(reply)) => self.decode(reply.bytes.into(), size).await,
                Ok(None) => return,
                Err(error) => Err(error),
            });
        }
        if let Some(local) = self.local(&client, id, size).await {
            let revalidate = local.saved.revalidate;
            publish(Ok(local.cover));
            if revalidate
                && let Some(changed) = self
                    .revalidate(&client, id, local.size, local.saved, size)
                    .await
            {
                publish(Ok(changed));
            }
            return;
        }
        match self.fetch(&client, id, size, None).await {
            Ok(Some(reply)) => {
                let bytes: Arc<[u8]> = reply.bytes.into();
                let result = self.decode(bytes.clone(), size).await;
                let store = result.is_ok() && reply.storable;
                publish(result);
                if store {
                    let key = store::key(&client.scope, id, size);
                    self.blocking(move |store| store.write(&key, &bytes, reply.etag.as_deref()))
                        .await;
                }
            }
            Ok(None) => {}
            Err(error) => publish(Err(error)),
        }
    }

    async fn fetch(
        &self,
        client: &Client,
        id: &str,
        size: CoverSize,
        etag: Option<&str>,
    ) -> Result<Option<CoverBytes>, RequestError> {
        let _permit = self
            .fetches
            .acquire()
            .await
            .map_err(|_| RequestError::Unsent("Artwork loading stopped.".into()))?;
        client.cover(id, size, etag).await
    }

    async fn decode(
        self: &Arc<Self>,
        bytes: Arc<[u8]>,
        size: CoverSize,
    ) -> Result<Cover, RequestError> {
        self.blocking(move |_| decode_cover(bytes, size))
            .await
            .unwrap_or_else(|| Err("Artwork could not be decoded.".into()))
            .map_err(RequestError::Rejected)
    }

    /// Prefer the exact size, then shrink the closest larger one. Offline, a smaller
    /// copy is better than a placeholder.
    async fn local(
        self: &Arc<Self>,
        client: &Client,
        id: &str,
        size: CoverSize,
    ) -> Option<LocalCover> {
        let mut sizes: Vec<_> = std::iter::once(size).chain(size.larger()).collect();
        if client.is_offline() {
            sizes.extend(
                [CoverSize::Detail, CoverSize::Sleeve, CoverSize::Thumbnail]
                    .into_iter()
                    .filter(|other| other.pixels() < size.pixels()),
            );
        }
        let mutable = !client.is_offline() && !store::content_addressed(id);
        let keys: Vec<_> = sizes
            .into_iter()
            .filter(|size| *size != CoverSize::Original)
            .map(|size| (size, store::key(&client.scope, id, size)))
            .collect();
        self.blocking(move |store| {
            keys.into_iter().find_map(|(source, key)| {
                let saved = store.read(&key, mutable)?;
                match decode_cover(saved.bytes.clone(), size) {
                    Ok(cover) => Some(LocalCover {
                        size: source,
                        saved,
                        cover,
                    }),
                    Err(_) => {
                        store.remove(&key);
                        None
                    }
                }
            })
        })
        .await?
    }

    /// Returns a cover only when the server's image differs from the saved one.
    async fn revalidate(
        self: &Arc<Self>,
        client: &Client,
        id: &str,
        source: CoverSize,
        saved: store::Saved,
        size: CoverSize,
    ) -> Option<Cover> {
        let reply = self
            .fetch(client, id, source, saved.etag.as_deref())
            .await
            .ok()??;
        let key = store::key(&client.scope, id, source);
        self.blocking(move |store| {
            let bytes: Arc<[u8]> = reply.bytes.into();
            let changed = bytes != saved.bytes;
            let cover = decode_cover(bytes.clone(), size).ok()?;
            if reply.storable {
                store.write(&key, &bytes, reply.etag.as_deref());
            } else {
                store.remove(&key);
            }
            changed.then_some(cover)
        })
        .await?
    }
}

#[cfg(test)]
mod tests;
