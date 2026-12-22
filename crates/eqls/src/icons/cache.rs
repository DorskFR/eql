use axum::body::Bytes;
use std::collections::HashMap;

/// A read that started before an upload must not put back what the upload
/// replaced, so loads are tagged with the generation they began under.
#[derive(Default)]
pub struct IconCache {
    pngs: HashMap<i32, Bytes>,
    generation: u64,
}

impl IconCache {
    pub fn get(&self, icon: i32) -> Option<Bytes> {
        self.pngs.get(&icon).cloned()
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn insert_loaded(&mut self, icon: i32, png: Bytes, loaded_under: u64) {
        if loaded_under == self.generation {
            self.pngs.insert(icon, png);
        }
    }

    pub fn invalidate(&mut self, icons: &[i32]) {
        self.generation += 1;
        for icon in icons {
            self.pngs.remove(icon);
        }
    }
}
