use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    //Arc<Mutex<T>>
    // Arc lets same resource be shared with multiple threads
    // Mutex makes sure that the data is only accesseed by one thread
    let counter = Arc::new(Mutex::new(0));

    let mut handles = vec![];

    for _ in 0..2 {
        let counter = Arc::clone(&counter);

        let handle = thread::spawn(move || {
            let mut num = counter.lock().unwrap();

            *num += 1;
        });

        handles.push(handle);
    }

    for handle in handles {
        handle.join().unwrap();
    }

    println!("Final counter: {}", *counter.lock().unwrap());
}