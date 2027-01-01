//! Makes sounds on a thread of its own, the most urgent first, and keeps only what the current fight needs.

use super::cue::Cue;
use super::tape::Clip;
use bevy::log::warn;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

const WORKERS: usize = 2;

type Key = (Cue, u8);

#[derive(Default)]
struct Shelf {
    ready: HashMap<Key, Arc<Clip>>,
    waiting: VecDeque<Key>,
}

#[derive(Clone, Default)]
pub struct Library {
    shelf: Arc<(Mutex<Shelf>, Condvar)>,
}

pub fn locked<Content>(mutex: &Mutex<Content>) -> MutexGuard<'_, Content> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Library {
    pub fn open() -> Self {
        let library = Self::default();
        for number in 0..WORKERS {
            let worker = library.clone();
            let started = std::thread::Builder::new().name(format!("sound maker {number}")).spawn(move || worker.make_sounds());
            if let Err(error) = started {
                warn!("sounds cannot be made: {error}");
            }
        }
        library
    }

    fn make_sounds(&self) {
        let (shelf, bell) = &*self.shelf;
        loop {
            let mut guard = locked(shelf);
            let key = loop {
                match guard.waiting.pop_front() {
                    Some(key) => break key,
                    None => guard = bell.wait(guard).unwrap_or_else(PoisonError::into_inner),
                }
            };
            drop(guard);
            let clip = Arc::new(key.0.record(key.1));
            locked(shelf).ready.insert(key, clip);
        }
    }

    /// Everything that is not wanted any more is forgotten.
    pub fn want(&self, cues: &[Cue]) {
        let (shelf, bell) = &*self.shelf;
        let mut guard = locked(shelf);
        let shelf = &mut *guard;
        let mut seen = HashSet::new();
        let keys: Vec<Key> = cues.iter().flat_map(|cue| (0..cue.variants()).map(|variant| (*cue, variant))).filter(|key| seen.insert(*key)).collect();
        shelf.ready.retain(|key, _| seen.contains(key));
        shelf.waiting = keys.into_iter().filter(|key| !shelf.ready.contains_key(key)).collect();
        bell.notify_all();
    }

    pub fn find(&self, cue: Cue, variant: u8) -> Option<Arc<Clip>> {
        locked(&self.shelf.0).ready.get(&(cue, variant)).cloned()
    }

    #[cfg(any(test, feature = "rehearsal"))]
    pub fn waiting_count(&self) -> usize {
        locked(&self.shelf.0).waiting.len()
    }

    #[cfg(feature = "rehearsal")]
    pub fn bytes(&self) -> usize {
        locked(&self.shelf.0).ready.values().map(|clip| clip.bytes()).sum()
    }
}
