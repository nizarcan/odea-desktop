//! How long an answer from the server is trusted, and the pages held to show again.
use crate::model::Page;
use crate::navidrome::api::{Album, ArtistInfo, Collection};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const FRESH: Duration = Duration::from_secs(5 * 60);
const PAGES: usize = 64;

/// When the server last answered. The default has no answer to trust.
#[derive(Clone, Copy, Default)]
pub struct Age(Option<Instant>);

impl Age {
    pub fn now() -> Self {
        Self(Some(Instant::now()))
    }
    pub fn known(self) -> bool {
        self.0.is_some()
    }
    pub fn fresh(self) -> bool {
        self.0.is_some_and(|at| at.elapsed() < FRESH)
    }
    #[cfg(test)]
    pub fn expired() -> Self {
        Self(Instant::now().checked_sub(FRESH))
    }
}

pub enum Held {
    Album(Album),
    Collection {
        collection: Collection,
        appearances: Option<Vec<Album>>,
        info: Option<ArtistInfo>,
    },
}

/// Pages out of view, most recently left last. The open page is not in here.
#[derive(Default)]
pub struct Pages(VecDeque<(Page, Age, Held)>);

impl Pages {
    pub fn put(&mut self, page: Page, age: Age, held: Held) {
        self.remove(&page);
        self.0.push_back((page, age, held));
        if self.0.len() > PAGES {
            self.0.pop_front();
        }
    }
    pub fn take(&mut self, page: &Page) -> Option<(Age, Held)> {
        let index = self.0.iter().position(|(held, ..)| held == page)?;
        self.0.remove(index).map(|(_, age, held)| (age, held))
    }
    pub fn remove(&mut self, page: &Page) {
        self.0.retain(|(held, ..)| held != page);
    }
    #[cfg(test)]
    pub fn expire(&mut self) {
        for (_, age, _) in &mut self.0 {
            *age = Age::expired();
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
