//! Thread-safe in-memory storage shared by every connection.

use crate::protocol::{Command, Response};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Cheap to clone: every clone shares the same map.
#[derive(Clone, Default)]
pub struct Store {
    map: Arc<Mutex<HashMap<String, String>>>,
}

impl Store {
    pub fn new() -> Self {
        Self::default()
    }

    /// Executes one command. The lock is held only for this call and
    /// never across an `.await`, so a `std` mutex is the right choice.
    pub fn apply(&self, cmd: Command) -> Response {
        let mut map = self.map.lock().expect("store lock poisoned");
        match cmd {
            Command::Get(key) => match map.get(&key) {
                Some(value) => Response::Value(value.clone()),
                None => Response::NotFound,
            },
            Command::Set(key, value) => {
                map.insert(key, value);
                Response::Ok
            }
            Command::Del(key) => match map.remove(&key) {
                Some(_) => Response::Ok,
                None => Response::NotFound,
            },
            Command::Count => Response::Count(map.len()),
            Command::Quit => Response::Bye,
        }
    }
}
