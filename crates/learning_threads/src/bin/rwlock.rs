use std::sync::RwLock;

fn main() {
    let data = RwLock::new(100);

    // Acquire read lock
    {
        let reader = data.read().unwrap();

        println!("Value: {}", *reader);
    }

    // Acquire write lock
    {
        let mut writer = data.write().unwrap();

        *writer += 50;
    }

    println!("Final: {}", *data.read().unwrap());
}