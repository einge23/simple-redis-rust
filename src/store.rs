use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type SharedStore = Arc<Mutex<HashMap<String, Entry>>>;

#[derive(Clone)]
pub(crate) struct Entry {
    value: Vec<u8>,
    expires_at: Option<Instant>
}

pub fn new() -> SharedStore {
    Arc::new(Mutex::new(HashMap::new()))
}

pub fn set(store: &SharedStore, key: String, value: Vec<u8>, ttl_ms: Option<u64>) {
    if let Some(0) = ttl_ms {
        return;
    }

    let expires_at = ttl_ms.and_then(|ms| Instant::now().checked_add(Duration::from_millis(ms)));
    let mut db = store.lock().unwrap();

    db.insert(key, Entry { value, expires_at });}

pub fn get(store: &SharedStore, key: &str) -> Option<Vec<u8>> {
    let mut db = store.lock().unwrap();

    if let Some(entry) = db.get(key) {
        if let Some(expiry) = entry.expires_at {
            if Instant::now() >= expiry {
                db.remove(key);
                return None
            }
        }
        return Some(entry.value.clone())
    }
    None
}
