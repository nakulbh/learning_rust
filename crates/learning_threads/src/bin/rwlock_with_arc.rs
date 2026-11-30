use std::sync::{Arc, RwLock};
use std::thread;

fn main() {
    let data = Arc::new(RwLock::new(100));

    let mut handles = vec![];

    // Spawn reader threads
    for i in 0..3 {
        let data = Arc::clone(&data);

        let handle = thread::spawn(move || {
            let reader = data.read().unwrap();

            println!("Thread {}: {}", i, *reader);
        });

        handles.push(handle);
    }

    // Spawn a writer thread
    {
        let data = Arc::clone(&data);

        let handle = thread::spawn(move || {
            let mut writer = data.write().unwrap();

            *writer += 50;

            println!("Updated value: {}", *writer);
        });

        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }
}