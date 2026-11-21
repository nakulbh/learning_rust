pub struct NaiveCache<K, V> {
    capacity: usize,
    entries: Vec<K, V>,
}

impl <K:Eq, V: Clone> NaiveCache<K, V> {
    pub fn new(capacity:usize) -> Self {
        
    }    
}