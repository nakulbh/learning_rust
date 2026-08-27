# LRU Cache  
from Scratch

A complete Least-Recently-Used cache, built from the ground up in Rust. We start with a slow-but-correct `Vec` and work up to an O(1) cache that stores its entries in a doubly-linked list you write yourself — first in 100% safe Rust using array indices, then the unsafe raw-pointer version that production crates ship. Along the way: why caches exist at all, why Belady's 1966 paper still matters, why a "read" in an LRU cache is secretly a write, and why Redis, PostgreSQL, Linux, and your CPU *all* refuse to implement true LRU.

**Time** ~40 min **Level** Comfortable with basic Rust (`struct`, `impl`, `HashMap`) **Prereqs** You can read a `match` and have seen `Option` before **Freshness** You should already suspect that "cache eviction" is a real problem with a real answer

## Contents

1. [Why caches exist](#why)
2. [A short history of replacement](#history)
3. [The problem, stated precisely](#problem)
4. [The naïve cache](#naive)
5. [Three structures that each almost work](#three)
6. [The core insight: hash map + doubly-linked list](#insight)
7. [Why doubly, why sentinels, why the node stores the key](#whydll)
8. [Rust's ownership problem](#ownership)
9. [Version 1: the safe arena](#arena)
10. [Version 2: unsafe raw pointers](#unsafe)
11. [Testing it](#testing)
12. [Thread safety](#threads)
13. [Beyond LRU](#beyond)
14. [How real systems do it](#real)
15. [Pitfalls](#pitfalls)
16. [What's next](#next)
17. [Sources](#sources)

---

## 01Why caches exist

Every program you write already runs on top of a hierarchy of caches it never thinks about. Your CPU has an L1 cache the size of a small text file, an L2 cache the size of a large one, an L3 cache measured in megabytes. Below those sits main memory, then an SSD, then a spinning disk. The reason the hierarchy exists is that the faster a storage medium is, the more it costs per byte, and the two numbers diverge by orders of magnitude:

| Where the data lives | Approximate latency | Relative to L1 |
| --- | --- | --- |
| L1 cache | ~1 ns | 1× |
| L2 cache | ~4 ns | 4× |
| L3 cache | ~10–40 ns | 10–40× |
| Main memory (RAM) | ~100 ns | 100× |
| NVMe SSD | ~10–100 µs | 10,000–100,000× |
| Spinning disk seek | ~10 ms | 10,000,000× |

These are the classic order-of-magnitude numbers (Norvig, Dean), and the exact values shift every few years, but the *shape* never changes: the gap between each tier is enormous. Reading from main memory is a hundred times slower than L1. Reading from disk is a *million* times slower than L1. A program that can keep its working set in a small fast tier instead of a large slow one wins by an order of magnitude, and that is the entire reason caching exists.

A cache is any smaller, faster store that keeps a subset of a larger, slower store, on the bet that you'll want that subset again soon. That bet has a name:

**Temporal locality.** If you accessed a piece of data once, you're likely to access it again soon. Your program loops over the same `Vec` repeatedly. A user refreshes the same news feed. A database query for a popular user runs thousands of times a minute. If memory accesses were uniformly random, caches would be useless — every item would be equally likely and there'd be nothing to predict. Locality is what makes the prediction possible.

The catch: a cache is *small*. It cannot hold everything. When it's full and you need to bring something new in, you must throw something old out. Choosing *what* to throw out is the **replacement policy**, and it is the entire subject of this tutorial. Get it right and your cache hits almost every time. Get it wrong and you might as well not have a cache at all.

---

## 02A short history of replacement

Replacement policies didn't start in web frameworks or databases. They started in the operating systems of the 1960s, and the single most important paper is older than the author of this tutorial.

**1966 — Belady publishes "A study of replacement algorithms for a virtual-storage computer"**[¹](#cite-belady). IBM was building virtual-memory systems where a program's address space was larger than physical memory, and the OS had to decide which *page* to evict from RAM when a new one was demanded. Belady classified the known algorithms, and — crucially — introduced **MIN/OPT**, the theoretically *optimal* replacement policy: evict the page whose next use is farthest in the future. It's provably the best possible choice. It's also unusable, because it requires knowing the future.

**1969 — Belady's anomaly.** Belady, Nelson, and Shedler showed something unsettling: for some policies, *adding more memory makes the cache perform worse*[²](#cite-belady-anomaly). The FIFO policy (evict the oldest-inserted item) can suffer more evictions with more space than with less. The reason, and why it matters, is in §13.

**1970 — Mattson et al. prove OPT is optimal.** "Evaluation techniques for storage hierarchies"[³](#cite-mattson) gave the first rigorous proof that OPT minimizes misses, and introduced the notion of a **stack policy**: a policy where the contents of a cache of size *j* are always a subset of the cache of size *j+1*. Stack policies never exhibit Belady's anomaly. LRU is a stack policy. FIFO is not.

**1985 onward — LRU's relationship to optimal becomes precise.** A series of results (Puzak 1985, Lin & Reinhardt 2002, Brock et al. 2013) established a beautiful fact: **every hit that LRU gets is also a hit under OPT**[⁴](#cite-michaud). LRU can miss where OPT would hit — it's not optimal — but it never *wastes* a hit. That's a stronger guarantee than most heuristics enjoy, and it's one of the reasons LRU is the default answer to "what should my cache evict?" four decades later.

**1993–2003 — the descendants.** LRU has known weaknesses (a sequential scan can evict your entire working set), so a family of refinements appeared: **LRU-K** (O'Neil, O'Neil, Weikum, 1993)[⁵](#cite-lruk), **2Q** (Johnson & Shasha, 1994)[⁶](#cite-2q), and **ARC** (Megiddo & Modha, 2003)[⁷](#cite-arc). All of them try to fix LRU's scan-blindness while keeping its simplicity. We'll meet them in §13.

The takeaway for the rest of this tutorial: LRU is the *right default* because it's simple, it exploits temporal locality, it never exhibits Belady's anomaly, and it never wastes a hit that OPT would have gotten. Everything else you'll read about in §13 and §14 is either "LRU with an extra fix" or "an approximation of LRU that's cheaper to run."

---

## 03The problem, stated precisely

An LRU cache is a key-value store with a fixed capacity and one rule: **when it's full and you insert a new key, evict the key that was accessed least recently.** "Accessed" means either read or written — a `get` counts exactly as much as a `put`.

Here is the contract we'll implement. It's the classic formulation (LeetCode 146, but also just *the definition*):

```
LRUCache::new(capacity)   — an empty cache that holds at most `capacity` items
get(key) -> Option<&V>    — the value, if present; a miss returns None
                            (and a hit "touches" the key, making it most-recent)
put(key, value)           — insert or overwrite; evict the LRU item if full
```

And the constraint that makes the problem interesting:

> **Both `get` and `put` must run in O(1) time.**

If the "O(1)" constraint weren't there, this would be a ten-line exercise. With it, it's the problem that famously stumps interview candidates, because — as the next two sections will show — *no single obvious data structure satisfies both halves of the contract at once*.

Before we build the fast version, let's build the slow one, because "correct but slow" is always the right first move, and because the slow version tells you exactly *where* the time is going.

---

## 04The naïve cache

The simplest thing that could possibly work: a `Vec` of `(key, value)` pairs, kept in recency order with the most-recently-used item at index 0 and the least-recently-used at the end. Lookup is a linear scan; touching an item means removing it from the middle and re-inserting at the front; eviction is just `pop()` from the back.

```rust
/// The simplest LRU cache that could possibly work.
/// Entries are stored in a Vec in recency order:
/// index 0 = most recently used, last index = least recently used.
pub struct NaiveCache<K, V> {
    capacity: usize,
    entries: Vec<(K, V)>,
}

impl<K: Eq + Clone, V: Clone> NaiveCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        Self { capacity, entries: Vec::with_capacity(capacity) }
    }

    pub fn get(&mut self, key: &K) -> Option<V> {
        // O(n): find the key by scanning.
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        // O(n): remove from the middle, then O(n): insert at the front.
        let (k, v) = self.entries.remove(pos);
        self.entries.insert(0, (k, v.clone()));
        Some(v)
    }

    pub fn put(&mut self, key: K, value: V) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &key) {
            // Update: move the existing entry to the front.
            self.entries.remove(pos);
            self.entries.insert(0, (key, value));
            return;
        }
        // Insert: evict the least-recently-used (the back) if we're full.
        if self.entries.len() == self.capacity {
            self.entries.pop();
        }
        self.entries.insert(0, (key, value));
    }
}
```

This is correct. It passes every test an LRU cache can be given. It's also O(n) on every `get` and every `put`, because `position` scans and `remove`/`insert` shift half the vector. For a cache with a thousand entries that's fine. For a million, it's not, and a cache that gets slower as it grows defeats the point of being a cache.

Predict

Before the next section, look at the code above and name *why* each part is slow. The scan is obvious. But there's a second, sneakier cost: `Vec::remove` and `Vec::insert` in the middle have to *memmove* every element after the insertion point. You're paying for "keep things in order" by physically moving data. What data structure keeps things in order *without* moving them?

---

## 05Three structures that each almost work

The contract demands two things simultaneously: **O(1) lookup by key** and **O(1) maintenance of recency order**. Here is the uncomfortable truth — three obvious data structures each deliver exactly one of those, and fail at the other in the worst possible place.

**A hash map alone.** `HashMap<K, V>` gives you O(1) `get` and O(1) `put`. But it has *no ordering*. When the cache is full and you need the least-recently-used key, you have to scan every entry to find the one with the oldest access time. O(n) eviction. You built a cache that gets slower the fuller it gets.

**A linked list alone.** A doubly-linked list keeps items in recency order, and — given a pointer to a node — can move that node to the front in O(1) and evict from the back in O(1). But `get(key)` has to *find* the node first, and a linked list has no key-based index. You'd walk the whole list. O(n) lookup. The hit path — the *most common operation* — is the slow one.

**Sort by access timestamp.** Keep a timestamp per entry and evict the oldest. That's LRU in spirit, but finding the oldest requires either a sorted structure (O(log n) with a heap) or a full scan (O(n)). And on every `get` you'd have to update the timestamp *and* re-sort. O(log n) or O(n) per operation, when the contract says O(1).

Read those three failures again. Each structure fails at exactly one operation, and the failure is precisely the operation the other structure does well:

- The hash map does *lookup* well and *ordering* not at all.
- The linked list does *ordering* well and *lookup* not at all.

That observation is the whole design. The LRU cache is the canonical example of **composing two data structures so each one covers the other's blind spot**. The next section wires them together.

---

## 06The core insight: hash map + doubly-linked list

Keep *both* structures, and make them share the same nodes.

1. A **hash map** from key to node, for O(1) lookup.
2. A **doubly-linked list** of nodes in recency order — most-recently-used at the head, least-recently-used at the tail — for O(1) reordering and eviction.

The load-bearing detail: the hash map does *not* map key to value. It maps key to the *node itself* (or a pointer/index to it). That single choice is what makes everything O(1). When `get(key)` runs the map lookup, it gets back exactly the node it needs to splice to the head — no list walk, no search.

```
                    ┌─────────────────────────────────────────────┐
                    │               HashMap<K, Node>              │
                    │                                             │
                    │     "alice" ──────────► ┌────┐              │
                    │     "bob"   ──────────► │node│──┐           │
                    │     "carol" ──────────► └────┘  │           │
                    └──────────────────────────────────┼───────────┘
                                                       │
        recency order                                  ▼
    ┌──────────────────────────────────────────────────────────────┐
    │  head (MRU)                                            tail (LRU) │
    │   ┌──────┐    ┌──────┐    ┌──────┐                                 │
    │   │ carol│◄──►│ bob  │◄──►│ alice│                                 │
    │   └──────┘    └──────┘    └──────┘                                 │
    └──────────────────────────────────────────────────────────────┘
```

Every node lives in *both* structures at once. The map points at it so we can find it by key. The list threads it so we know its recency. Neither structure owns the node exclusively; they cooperate on it.

The two hot paths collapse to a handful of O(1) pointer operations:

- **`get(key)` hit:** map lookup (O(1)) → splice node out of the list (O(1)) → splice into the head (O(1)) → return the value. Three constant-time steps.
- **`put(key, value)` miss at capacity:** pop the tail node (O(1)) → delete its key from the map (O(1)) → create a new node, splice at head (O(1)) → insert into map (O(1)). Four constant-time steps.

That's the entire algorithm. The rest of this tutorial is about the three details that make the difference between "almost works" and "correct and fast": why the list must be *doubly* linked, why you want *sentinel* nodes, and why every node has to remember its own *key*.

---

## 07Why doubly, why sentinels, why the node stores the key

Three details, each of which looks like trivia and each of which is load-bearing.

**Why doubly-linked?** Because eviction and promotion both require removing a node from the *middle* of the list, and removing an arbitrary node in O(1) requires knowing its predecessor. A singly-linked list stores only a forward pointer, so to unlink node *x* you'd have to scan from the head to find the node whose `next` is *x* — O(n). With a `prev` pointer on every node, unlinking *x* is two assignments: `x.prev.next = x.next` and `x.next.prev = x.prev`. That's the whole reason the list is doubly-linked.

**Why sentinel nodes?** A sentinel (dummy) node is a node that holds no data and is never evicted. Put one permanent sentinel at the head (before the MRU) and one at the tail (after the LRU). Now the list is *structurally never empty*: even with zero real entries, `head.next` and `tail.prev` are always real nodes. Every splice — insert, remove, evict — becomes the same four pointer assignments with no `if` branches for "is this the first node?" or "am I removing the last node?". Without sentinels, those edge cases multiply, and one of them is always wrong.

**Why does the node store the key?** When you evict the tail node, you have to remove its entry from the hash map too, or the map grows without bound and your "bounded" cache leaks memory. But at eviction time you hold only the *node*, not the key — unless the node remembers it. So every node stores `key`, `value`, `prev`, `next`. The key exists twice (once in the map, once in the node) specifically so that eviction can look up and delete the map entry. A node that stores only the value cannot be evicted correctly, ever.

Here is the pointer surgery in four lines, which is the entire data-structure half of an LRU cache:

```rust
// Unlink a node from anywhere in the list (middle, head, tail — no
// difference, thanks to sentinels).
fn detach(node: &mut Node) {
    node.prev.next = node.next;
    node.next.prev = node.prev;
}

// Splice a node in just after the head sentinel (making it MRU).
fn push_front(head: &mut Node, node: &mut Node) {
    node.next = head.next;
    node.prev = head;
    head.next.prev = node;
    head.next = node;
}
```

Every operation in the cache is built out of these two verbs plus a hash-map operation. That's the good news. The bad news is that in Rust, those four little lines are where the compiler pushes back hardest.

---

## 08Rust's ownership problem

If you've seen LRU caches before, it was probably in Python or Java, where the doubly-linked list is ten lines and nothing complains. If you take that same design into Rust and write it with `Box` or `Rc`, the borrow checker stops you, and — this is the important part — it stops you for a *good reason*.

The problem is the shape of the data. A doubly-linked list is a graph where nodes point at each other: node *x* owns a pointer to node *y*, and node *y* owns a pointer back to node *x*. Rust's ownership model assumes every value has exactly one owner, and references must not form cycles you could mutate. A doubly-linked list is *by definition* a cycle of mutable references. "Which node owns which?" has no clean answer, and so:

- `Box<Node>` where `Node { prev: Box<Node>, next: Box<Node> }` can't even be constructed — `Node` would recursively contain itself, and you'd need `Option<Box<Node>>`, which gets you a singly-*owned* tree, not a list where two neighbors both reference the middle.
- `Rc<RefCell<Node>>` works — this is the "safe Rust" answer for many small graphs — but `Rc` is reference-counted (runtime cost), `RefCell` moves borrow-checking to runtime (panics if you slip), and you still haven't solved the cycle: a doubly-linked list of `Rc`s is a cycle of strong references that will *leak* unless you remember to use `Weak` for one direction. It works, but you've fought the language to a draw and paid a per-node cost for the privilege.
- `std::collections::LinkedList` exists and *is* doubly-linked, but it deliberately doesn't expose the internal nodes. You can't get a handle to "the node for this key" to splice it to the front in O(1); its `remove` is O(n). It's the right structure with the wrong API for this problem.

There are exactly two serious ways to build an O(1) LRU cache in Rust, and this tutorial implements both:

1. **Safe Rust: replace pointers with indices into a `Vec`.** The list lives inside an array. `prev` and `next` are `usize` indices, not references. The borrow checker is happy because there are no references at all — just numbers — and we get better cache locality as a free bonus. (§9)

2. **Unsafe Rust: raw pointers.** Do exactly what C would do, but contain it inside a safe API and document the invariant that makes it sound. This is what the production `lru` crate actually ships. (§10)

The reason to learn both: the arena version is what you write first, and it's genuinely good. The raw-pointer version is what you graduate to when you need zero allocation per node and no `Clone` bound on your key. Reading both teaches you more about Rust than a hundred `struct` exercises.

---

## 09Version 1: the safe arena

Here's the idea in one sentence: instead of pointers, store the linked list inside a `Vec`, and let `prev`/`next` be **indices into that `Vec`**. Indices are just numbers — `Copy`, no ownership, no borrow-checking drama. The `Vec` is the "arena" that owns all the nodes; the indices are our homemade pointers.

We use `usize::MAX` as a sentinel value meaning "no neighbor" (call it `NIL`). Two fields, `head` and `tail`, hold the index of the most-recent and least-recent real nodes, or `NIL` when the cache is empty. When we evict a node, we don't shrink the `Vec` — we push the freed index onto a **free list** and reuse it later, so we never allocate more than `capacity` nodes total.

```rust
use std::collections::HashMap;
use std::hash::Hash;

/// `usize::MAX` means "no neighbor". It can never be a real index into a Vec
/// you could actually allocate, so it's a safe sentinel.
const NIL: usize = usize::MAX;

/// One node of the recency list. `prev`/`next` are indices into the arena,
/// NOT pointers. That's the trick that keeps this 100% safe Rust.
struct Node<K, V> {
    key: K,
    value: V,
    prev: usize,
    next: usize,
}

/// A Least-Recently-Used cache with O(1) get and put, built entirely in safe
/// Rust. The hash map maps key -> index, and the doubly-linked list lives in
/// `nodes` with the MRU at `head` and the LRU at `tail`.
pub struct LruCache<K, V> {
    capacity: usize,
    /// key -> index into `nodes`. Owns one copy of the key.
    map: HashMap<K, usize>,
    /// The arena. Every node, live or free, lives here forever.
    nodes: Vec<Node<K, V>>,
    /// Indices that were evicted and can be reused.
    free: Vec<usize>,
    /// Index of the most-recently-used node, or NIL if empty.
    head: usize,
    /// Index of the least-recently-used node, or NIL if empty.
    tail: usize,
}

impl<K: Eq + Hash + Clone, V> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        Self {
            capacity,
            map: HashMap::with_capacity(capacity),
            nodes: Vec::with_capacity(capacity),
            free: Vec::with_capacity(capacity),
            head: NIL,
            tail: NIL,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Look up a value WITHOUT changing recency order. Useful for "does this
    /// key exist?" checks that shouldn't count as a use.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.map.get(key).map(|&idx| &self.nodes[idx].value)
    }

    /// The classic get: O(1). A hit promotes the key to most-recently-used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let &idx = self.map.get(key)?;
        self.detach(idx);
        self.push_front(idx);
        Some(&self.nodes[idx].value)
    }

    /// The classic put: O(1). Insert or overwrite, evicting the LRU entry
    /// when we're at capacity and the key is new.
    pub fn put(&mut self, key: K, value: V) {
        // Update an existing key: overwrite value, move to front, done.
        if let Some(&idx) = self.map.get(&key) {
            self.nodes[idx].value = value;
            self.detach(idx);
            self.push_front(idx);
            return;
        }

        // The key is new. If we're full, evict the least-recently-used entry
        // (the tail) and recycle its slot.
        if self.map.len() == self.capacity {
            let victim = self.tail;
            self.detach(victim);
            self.map.remove(&self.nodes[victim].key);
            self.free.push(victim);
        }

        // Allocate a slot: reuse a freed one, or push a fresh node. Note we
        // clone the key once into the node; the original moves into the map.
        let idx = if let Some(idx) = self.free.pop() {
            let node = &mut self.nodes[idx];
            node.key = key.clone();
            node.value = value;
            node.prev = NIL;
            node.next = NIL;
            idx
        } else {
            self.nodes.push(Node { key: key.clone(), value, prev: NIL, next: NIL });
            self.nodes.len() - 1
        };

        self.map.insert(key, idx);
        self.push_front(idx);
    }

    /// Unlink node `idx` from wherever it is in the recency list. Does NOT
    /// reset the node's own pointers; the caller re-links or frees it next.
    fn detach(&mut self, idx: usize) {
        // Copy the neighbors out first, so we can mutate the arena freely.
        let (prev, next) = {
            let node = &self.nodes[idx];
            (node.prev, node.next)
        };

        if prev == NIL {
            self.head = next;          // idx was the head
        } else {
            self.nodes[prev].next = next;
        }

        if next == NIL {
            self.tail = prev;          // idx was the tail
        } else {
            self.nodes[next].prev = prev;
        }
    }

    /// Insert node `idx` at the front, making it the most-recently-used.
    fn push_front(&mut self, idx: usize) {
        self.nodes[idx].prev = NIL;
        self.nodes[idx].next = self.head;

        if self.head == NIL {
            self.tail = idx;           // the list was empty
        } else {
            self.nodes[self.head].prev = idx;
        }

        self.head = idx;
    }
}
```

Read `detach` and `push_front` slowly — they are the whole data structure. `detach` handles all three positions (head, middle, tail) with the same four lines because it checks "is my neighbor `NIL`?" instead of special-casing. `push_front` handles both "empty list" and "non-empty list" the same way.

**Why the arena is genuinely good.** Because all nodes live in one contiguous `Vec`, walking the list touches cache lines that are likely already hot — no pointer-chasing across a heap. Indices are bounds-checked by `Vec` for free, so a bug becomes a clean `panic!` instead of a segfault. And it's `#![forbid(unsafe_code)]` clean.

**Why you might still want the unsafe version.** Two real costs hide here. First, `K: Clone` — the key must be copied into both the map and the node. For most keys (integers, `String`s) that's fine; for a huge key it's a real second copy. Second, the `Vec` never shrinks: evicted nodes leave stale key/value bytes sitting in the arena, and the key/value are *not* dropped until you reuse the slot or the cache is dropped. For a bounded cache of a known capacity that's usually acceptable, but it's a real difference from the pointer version, which frees a node the instant it's evicted.

---

## 10Version 2: unsafe raw pointers

Now the version a production crate ships. Nodes are individually `Box`-allocated, and the list threads `NonNull` raw pointers through them. This drops the `Clone` bound's *necessity* (we still use it here for symmetry, but it can be removed with hashbrown's raw-entry API) and frees each node the moment it's evicted, but it puts the soundness of the whole thing on *your* shoulders.

The safety argument, in one paragraph, because unsafe Rust is only acceptable when you can state the invariant it upholds:

> **Invariant:** the `map` holds exactly one `NonNull` per live node, every live node is reachable by walking `head → next → … → tail`, no node is reachable twice, and the only code that frees a node is eviction (which requires `&mut self`) and `Drop` (which runs once, after the cache is gone). Therefore a pointer read through `NonNull` in `get`/`put` is always valid and never aliased by a concurrent writer, because all mutation goes through `&mut self`, which the borrow checker guarantees is exclusive.

That invariant is why the `unsafe` blocks are sound: we never hand out a reference that could outlive the node, and we never mutate through two paths at once.

```rust
use std::collections::HashMap;
use std::hash::Hash;
use std::ptr::NonNull;

/// A node of the recency list, with real pointer neighbors. The `prev`/`next`
/// are `Option<NonNull<...>>` — `None` means "end of the list".
struct Node<K, V> {
    key: K,
    value: V,
    prev: Option<NonNull<Node<K, V>>>,
    next: Option<NonNull<Node<K, V>>>,
}

pub struct LruCache<K, V> {
    capacity: usize,
    /// key -> node pointer. Owns one copy of the key.
    map: HashMap<K, NonNull<Node<K, V>>>,
    /// Most-recently-used node, if any.
    head: Option<NonNull<Node<K, V>>>,
    /// Least-recently-used node, if any.
    tail: Option<NonNull<Node<K, V>>>,
}

impl<K: Eq + Hash + Clone, V> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        Self {
            capacity,
            map: HashMap::with_capacity(capacity),
            head: None,
            tail: None,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let &node = self.map.get(key)?;
        self.detach(node);
        self.push_front(node);
        // SAFETY: `node` is a live node (invariant above); `get` requires
        // `&mut self`, so no other reference to it exists while we borrow it.
        unsafe { Some(&(*node.as_ptr()).value) }
    }

    pub fn put(&mut self, key: K, value: V) {
        // Update an existing key.
        if let Some(&node) = self.map.get(&key) {
            // SAFETY: same invariant — exclusive access via &mut self.
            unsafe { (*node.as_ptr()).value = value; }
            self.detach(node);
            self.push_front(node);
            return;
        }

        // Evict the LRU (tail) if we're at capacity.
        if self.map.len() == self.capacity {
            if let Some(lru) = self.tail {
                self.detach(lru);
                // SAFETY: `lru` was just detached and is now unreachable via
                // the list. Remove its key from the map BEFORE freeing it,
                // because the key we read out of the node must be valid.
                unsafe {
                    let key = &(*lru.as_ptr()).key;
                    self.map.remove(key);
                    drop(Box::from_raw(lru.as_ptr()));
                }
            }
        }

        // Allocate and link the new node.
        let boxed = Box::new(Node { key: key.clone(), value, prev: None, next: None });
        let node = NonNull::new(Box::into_raw(boxed)).unwrap();
        self.map.insert(key, node);
        self.push_front(node);
    }

    /// Unlink `node` from the list. Uses raw-pointer reads/writes; the
    /// borrow checker can't see these, which is the whole point of unsafe.
    fn detach(&mut self, node: NonNull<Node<K, V>>) {
        unsafe {
            let prev = (*node.as_ptr()).prev;
            let next = (*node.as_ptr()).next;

            match prev {
                Some(p) => (*p.as_ptr()).next = next,
                None => self.head = next,          // node was the head
            }
            match next {
                Some(n) => (*n.as_ptr()).prev = prev,
                None => self.tail = prev,          // node was the tail
            }

            (*node.as_ptr()).prev = None;
            (*node.as_ptr()).next = None;
        }
    }

    /// Make `node` the new head (MRU).
    fn push_front(&mut self, node: NonNull<Node<K, V>>) {
        unsafe {
            (*node.as_ptr()).prev = None;
            (*node.as_ptr()).next = self.head;

            match self.head {
                Some(h) => (*h.as_ptr()).prev = Some(node),
                None => self.tail = Some(node),    // the list was empty
            }

            self.head = Some(node);
        }
    }
}

impl<K, V> Drop for LruCache<K, V> {
    fn drop(&mut self) {
        // The HashMap will drop its keys automatically, but it holds
        // NonNull (which doesn't drop anything), so we must free the
        // nodes ourselves or we leak every Box.
        let mut cur = self.head;
        while let Some(node) = cur {
            unsafe {
                let next = (*node.as_ptr()).next;
                drop(Box::from_raw(node.as_ptr()));
                cur = next;
            }
        }
    }
}
```

**Why `Drop` is necessary.** `NonNull` is a raw pointer with no destructor. When the `HashMap` is dropped, its keys (the `K`s) are freed, but the `Box`es behind the `NonNull`s are *not* — raw pointers don't own anything. Without the manual `Drop`, every node the cache ever allocated would leak. This is the single most common bug in hand-rolled unsafe collections, and it's worth internalizing: **if you `Box::into_raw`, something must `Box::from_raw`.**

**Which version should you write?** For a learning project or a small bounded cache: the arena version. It's safe, it's fast enough, and its failure mode is a panic, not memory corruption. For a serious cache that needs to free memory promptly, drop the `Clone` bound, or integrate with an allocator: the raw-pointer version (or, in real life, the well-audited `lru` crate, which uses exactly this design plus hashbrown's raw-entry API to avoid the key clone). The point of writing both is that you now understand what the crate is doing under the hood.

---

## 11Testing it

An LRU cache has exactly one invariant, and every good test is a variation on it: **at all times, the list order is the true recency order, and eviction always removes the true least-recently-used key.** The classic acceptance test is the LeetCode 146 example, which is conveniently designed to catch the two most common bugs (forgetting to promote on `get`, and forgetting to remove the map entry on evict):

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_example() {
        let mut c = LruCache::new(2);
        c.put(1, 1);
        c.put(2, 2);
        assert_eq!(c.get(&1), Some(&1));  // promotes 1 to MRU
        c.put(3, 3);                       // evicts 2 (now the LRU)
        assert_eq!(c.get(&2), None);
        c.put(4, 4);                       // evicts 1
        assert_eq!(c.get(&1), None);
        assert_eq!(c.get(&3), Some(&3));
        assert_eq!(c.get(&4), Some(&4));
    }

    #[test]
    fn update_is_a_use_and_does_not_evict() {
        let mut c = LruCache::new(2);
        c.put(1, 10);
        c.put(2, 20);
        c.put(1, 11);        // update, not insert — must NOT evict anything
        assert_eq!(c.len(), 2);
        assert_eq!(c.get(&1), Some(&11));
        assert_eq!(c.get(&2), Some(&20));
    }

    #[test]
    fn peek_does_not_reorder() {
        let mut c = LruCache::new(2);
        c.put(1, 1);
        c.put(2, 2);
        assert_eq!(c.peek(&1), Some(&1)); // look, don't touch
        c.put(3, 3);                       // 1 was NOT re-promoted, so it goes
        assert_eq!(c.get(&1), None);
        assert_eq!(c.get(&3), Some(&3));
    }
}
```

Here is the state of the list after each step of the classic example, so you can eyeball the invariant directly (capacity 2, head on the left):

```
put(1,1)   [1]
put(2,2)   [2]<->[1]        map {1,2}
get(1)     [1]<->[2]        1 promoted to MRU
put(3,3)   [3]<->[1]        evict 2 (LRU)   map {1,3}
get(2)     miss
put(4,4)   [4]<->[3]        evict 1 (LRU)   map {3,4}
get(1)     miss
get(3)     [3]<->[4]
get(4)     [4]<->[3]
```

For a deeper check, add a test that walks the list and asserts the *entire* order, not just the head and tail — a helper that collects keys from `head` to `tail` and compares against the expected `Vec`. If your `detach`/`push_front` have a subtle middle-of-list bug, this is the test that finds it, and the one an interview will effectively be running against you by hand.

---

## 12Thread safety

Making a cache thread-safe is usually a one-line `Mutex::new(...)` job — but LRU has a twist that surprises people.

**A "read" is not read-only.** In most caches, `get` doesn't mutate anything, so you'd reach for `RwLock`: many concurrent readers, one writer. But in an LRU cache, `get` *moves the node to the head*, which mutates the recency list. So `get` must take the *write* lock too. A `RwLock` buys you nothing here — every operation is a write. The honest, simple answer is a plain `Mutex`:

```rust
use std::sync::Mutex;

pub struct ThreadSafeLru<K, V> {
    inner: Mutex<LruCache<K, V>>,
}

impl<K: Eq + Hash + Clone, V: Clone> ThreadSafeLru<K, V> {
    pub fn get(&self, key: &K) -> Option<V> {
        // `lock()` needs &mut even for get, because get reorders.
        self.inner.lock().unwrap().get(key).cloned()
    }

    pub fn put(&self, key: K, value: V) {
        self.inner.lock().unwrap().put(key, value);
    }
}
```

(Note the `V: Clone` and `.cloned()`: you can't return `&V` out of a mutex guard, because the guard — and therefore the `&V` it produces — would have to outlive the lock. Returning an owned clone is the standard workaround.)

**When a single mutex isn't enough**, the next step is **sharding**, the same trick job systems use to stop every worker fighting over one queue. Keep *N* independent LRU caches, each with its own lock, and pick which one a key belongs to by hashing the key:

```rust
pub struct ShardedLru<K, V> {
    shards: Vec<Mutex<LruCache<K, V>>>,
}

impl<K: Eq + Hash + Clone, V> ShardedLru<K, V> {
    pub fn get(&self, key: &K) -> Option<V> {
        let shard = self.shard_of(key);
        self.shards[shard].lock().unwrap().get(key).cloned()
    }

    fn shard_of(&self, key: &K) -> usize {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut h);
        (h.finish() as usize) % self.shards.len()
    }
}
```

The tradeoff is exactly the one from the job-system chapter on sharding queues: contention drops by a factor of N, but eviction becomes *slightly* wrong, because a hot key in one shard can be evicted while a cold key in another shard survives. Each shard is a perfect LRU; the *union* of shards is not. For most real workloads the approximation is invisible and the throughput win is real. (And note that the shard selection must itself be cheap and independent of the locks — hashing the key before touching any shard is the point.)

For a production cache in Rust you'd normally not write any of this yourself — crates like `moka` implement concurrent caches with per-shard eviction and TTLs. The value of this section is knowing *what* they're doing when they say "concurrent LRU", and why the sharding approximation exists.

---

## 13Beyond LRU

LRU is the right default, but it has two famous blind spots, and knowing them is what separates "uses a cache" from "understands caches."

**Blind spot 1: sequential scans.** Imagine a cache of size 100 and a workload that sequentially reads 10,000 items once each (a table scan, a log replay, a full-text search). Every read is a miss that inserts a new item and evicts the least-recently-used — which is, at that moment, a *perfectly good resident item*. By the end of the scan, your entire working set has been evicted by data that will never be read again. This is called **cache pollution** or **scan resistance**, and pure LRU has none.

**Blind spot 2: frequency vs. recency.** LRU asks "how long since I last saw this?" not "how often do I see it?" A key accessed once a minute, every minute, is always "recently used" and always survives — which is fine — but a key that was accessed a thousand times yesterday and not today is evicted, even though it's the most valuable entry in the cache. LFU (Least-Frequently-Used) asks the frequency question instead, and answers it correctly, at the cost of needing a decaying counter so that "frequently used in 2019" doesn't stick around forever.

The family tree of fixes:

- **FIFO** — evict the oldest *inserted*. Simple, but exhibits Belady's anomaly: more capacity can mean *more* evictions, because FIFO is not a stack policy. LRU is, which is a concrete reason to prefer it.
- **LFU** — evict the least *frequently* used. Good for stable working sets with occasional scans; needs counter decay.
- **MRU** — evict the most-recently used. Usually a bad idea; correct only when the access pattern is "read once, never again" (e.g. a media player).
- **Second chance / clock** — a FIFO queue where each item has a "used recently?" bit. On eviction, scan forward; if the bit is set, clear it and move on (giving the item a "second chance"). A one-bit-per-item approximation of LRU that's dramatically cheaper to run, used by real operating systems and databases (§14).
- **LRU-K** — track the time of the *K*-th most recent access, not the most recent, and evict by that. A scan reads each item once, so their K-th access is "never" and they get evicted first. Fixes scan pollution.
- **2Q** — two queues: new items go into a small FIFO buffer; if they're accessed again while there, they're promoted to the main LRU list. Cheap, scan-resistant.
- **ARC** — two lists (one for recency, one for frequency) whose relative size *adapts* to the workload. The gold standard for hit ratio on mixed workloads, at the cost of more bookkeeping.

The deeper lesson is the one from §2: LRU sits in a sweet spot. It's a stack policy (no Belady's anomaly), it never wastes a hit that OPT would get, and it's one simple data structure. The moment you need more, you're trading simplicity for scan-resistance (2Q, LRU-K) or frequency-awareness (LFU, ARC). The data structure you just built — hash map plus doubly-linked list — is the *substrate* that most of these fancier policies still build on; they differ in what they do with the ordering, not in how they store it.

---

## 14How real systems do it

Here is the punchline of the whole tutorial, and the part that surprises people: **almost no production system implements true LRU.** True LRU requires either a per-item timestamp you can sort, or the doubly-linked-list-move-on-every-access we just built — and at the scale of a Redis server, a database buffer pool, or a CPU cache, that per-access cost is too high or the per-item pointer overhead is too much. So everyone approximates. Each of these is a case study in what "good enough" costs:

**Redis — sample-and-evict.** Redis objects carry a 24-bit "LRU clock" field (the low bits of the Unix time at last access; it overflows after 194 days, which antirez decided was fine). When Redis needs to evict, it does *not* scan for the true oldest key. It samples `maxmemory-samples` random keys (default 5), and evicts the stalest *of the sample*, feeding a small eviction pool (16 entries) that persists good candidates across evictions[⁸](#cite-redis-lru). No linked list, no O(n) scan — just a 24-bit clock per object and a few random probes. antirez's measurements: with 10 samples, the approximation is "almost as accurate as theoretical LRU"[⁹](#cite-antirez). The memory argument is decisive: a doubly-linked list would add two fat pointers per key to a data structure that exists precisely because memory is scarce.

**PostgreSQL — clock sweep with usage counts.** The shared buffer cache is scanned by a single rotating "clock" hand over a circular list of buffers. Each buffer has a small usage count (capped at `BM_MAX_USAGE_COUNT` = 5). The sweep looks for a buffer with count zero; any buffer it passes with a nonzero count gets its count decremented. A hot page that has reached count 5 survives *five* full passes before it's evictable[¹⁰](#cite-pg-buffer). It's LRU-ish, scan-resistant, and — crucially — it never does a per-access list move; the cost is a counter increment on the hot path.

**Linux — two lists, not one.** The page cache maintains `active_list` and `inactive_list`, a design the kernel authors explicitly describe as a simplified **2Q** with a clock twist. New pages start on the inactive list; being accessed moves them toward the active list; reclamation drains the inactive list first. The "recently used" signal is a single reference bit per page, checked by a clock hand — again, one bit instead of a pointer-chase[¹¹](#cite-linux).

**Your CPU — pseudo-LRU.** A hardware cache with 16-way associativity can't afford true LRU: tracking a total order of 16 ways per set would need ~4 bits per set plus a comparison network, and the silicon cost balloons. So CPUs use **tree-PLRU**: a binary tree of bits per set (n−1 bits for n ways) that *approximates* the least-recently-used way. The Intel 486 and PowerPC G4 used it; reverse-engineering has shown modern Intel parts use randomized variants of it[¹²](#cite-plru). It is deliberately *not* exact — sometimes it evicts the second-least-recently-used — because the approximation is within a few percent of true LRU at a fraction of the transistor cost.

The pattern across all four: **measure age in a few bits, and approximate the eviction decision rather than maintaining a perfect order.** The doubly-linked list you built in §9–§10 is the *conceptually correct* model — and it's exactly what Redis, Linux, and your CPU decided was too expensive to run. That's a useful thing to know when your own cache hits a million entries: at some point you graduate from the linked list to a clock, exactly the way those systems did.

---

## 15Pitfalls

The failure modes, collected, because every one of these has shipped in real code:

1. **Forgetting to promote on `get`.** If a hit returns the value but doesn't move the node to the head, your recency order silently diverges from reality. The cache returns correct values and evicts the *wrong* keys. It passes every test that checks return values and fails every test that checks eviction order. The quietest bug, and the most common.

2. **Forgetting the key in the node.** If a node stores only `value`, eviction can't find and delete the map entry. The map grows without bound and your "bounded" cache is a leak. This is why §7 insists on `key` in the node.

3. **Using a singly-linked list.** You need O(1) removal of an arbitrary node. A singly-linked list can't do that — removing node *x* requires finding *x*'s predecessor, which is a scan. The moment you think "I'll just use a singly-linked list to save memory," you've reintroduced O(n).

4. **Getting the splice order wrong.** In `push_front`, if you assign `head.next = node` *before* saving the old `head.next`, you lose the reference to the node that now needs its `prev` updated. Always save the old neighbors first, then overwrite.

5. **Evicting before checking for an update.** `put` on an *existing* key must not evict anything — it's an overwrite, not an insert. Check "does this key already exist?" *before* the "am I full?" check, or you'll throw away a live entry to make room for an entry that was already there.

6. **Unsafe: leaking on drop.** `NonNull` has no destructor. If you `Box::into_raw` a node and never `Box::from_raw` it, every allocation leaks. Every unsafe collection needs a `Drop` that walks and frees. (This is the bug that takes down long-running servers, because it looks fine in a benchmark.)

7. **Unsafe: use-after-free on the key during eviction.** Read the node's key *before* freeing the node, and use it to `map.remove` *before* the `drop(Box::from_raw(...))`. Free first and you're reading freed memory.

8. **Assuming a `RwLock` helps.** In an LRU cache, `get` mutates recency, so "read" operations still need the write lock. A `RwLock` serializes identically to a `Mutex` but with more overhead and a false sense of concurrency. (§12)

9. **Zero or one capacity.** `capacity == 0` makes eviction logic incoherent (you'd evict the item you're about to insert, forever). Assert on construction. And test `capacity == 1` explicitly — it's where single-node head/tail edge cases hide.

10. **Believing LRU is always the answer.** On sequential-scan workloads, LRU evicts your whole working set (§13). If your access pattern is "scan everything once," LRU is worse than FIFO or random. Know the workload before you pick the policy.

---

## 16What's next

The natural extensions, in the order you'd actually build them:

- **`get_mut`, `pop`, `peek` family.** A real cache wants to mutate a value in place, pop a specific key, and inspect without reordering. All three are two-line variations on the verbs you already have.
- **TTL / expiry.** Let entries carry an optional deadline and lazily expire them on access, the way Redis does (§14). This turns the cache into a general memoization tool.
- **Weighted capacity.** Bound by *bytes*, not *count* — track each entry's size and evict until you're under budget. Useful when values vary wildly in size.
- **The `lru` crate.** Read its source now that you know the design. You'll recognize every piece, and you'll see the one thing this tutorial glossed: hashbrown's raw-entry API, which lets it avoid the `K: Clone` bound entirely.
- **Implement the clock algorithm.** A one-bit-per-item FIFO approximation of LRU, in about thirty lines. It's the thing Redis, Linux, and your CPU all do instead of the linked list, and building it makes §14 concrete.
- **Benchmark against `HashMap` + `VecDeque`.** The "cheat" version (a map plus a `VecDeque` of keys) is O(n) on promotion but has great cache behavior. Measure where the arena version wins and loses as capacity grows — you'll learn more from the crossover point than from either implementation alone.

And a thought to leave on: the LRU cache is the answer to the same question every cache in your computer answers — *when I run out of room, what do I throw away?* — and it answers with a single bet on human (and program) behavior: **whatever you touched most recently, you'll probably touch again.** It's a terrible heuristic for a lot of life, and a startlingly good one for software. Belady proved in 1966 that you can't do better than "evict what you'll need furthest in the future" *unless you can see the future*; LRU is what you get when you give up the oracle and bet on the past instead. Now you can build it, both the honest safe way and the production unsafe way, and you know why everyone at scale quietly replaces it with a clock.

---

## 17Sources

1. <a id="cite-belady"></a>Belady, L. A. "A study of replacement algorithms for a virtual-storage computer." *IBM Systems Journal* 5, no. 2 (1966): 78–101.
2. <a id="cite-belady-anomaly"></a>Belady, L. A., R. A. Nelson, and G. S. Shedler. "An anomaly in space-time characteristics of certain programs running in a paging machine." *Communications of the ACM* 12, no. 6 (1969).
3. <a id="cite-mattson"></a>Mattson, R. L., J. Gecsei, D. R. Slutz, and I. L. Traiger. "Evaluation techniques for storage hierarchies." *IBM Systems Journal* 9, no. 2 (1970).
4. <a id="cite-michaud"></a>Michaud, Pierre. "Some mathematical facts about optimal cache replacement." *ACM Transactions on Architecture and Code Optimization* (2016). (For "every LRU hit is also an OPT hit," attributing the result to Puzak 1985, Lin & Reinhardt 2002, and Brock et al. 2013.)
5. <a id="cite-lruk"></a>O'Neil, Elizabeth J., Patrick E. O'Neil, and Gerhard Weikum. "The LRU-K page replacement algorithm for database disk buffering." *ACM SIGMOD* (1993).
6. <a id="cite-2q"></a>Johnson, Theodore, and Dennis Shasha. "2Q: A low overhead high performance buffer management replacement algorithm." *VLDB* (1994).
7. <a id="cite-arc"></a>Megiddo, Nimrod, and Dharmendra S. Modha. "ARC: A self-tuning, low overhead replacement cache." *USENIX FAST* (2003).
8. <a id="cite-redis-lru"></a>Redis documentation. "Key eviction." <https://redis.io/docs/latest/develop/reference/eviction/>
9. <a id="cite-antirez"></a>Sanfilippo, Salvatore (antirez). "Random notes on improving the Redis LRU algorithm." (2016). <https://antirez.com/news/109>
10. <a id="cite-pg-buffer"></a>Smith, Greg. "Inside the PostgreSQL Shared Buffer Cache" (2008).
11. <a id="cite-linux"></a>Gorman, Mel. *Understanding the Linux Virtual Memory Manager*. "Page Frame Reclamation" (2004). <https://www.kernel.org/doc/gorman/html/understand/understand013.html>
12. <a id="cite-plru"></a>Wikipedia. "Pseudo-LRU." <https://en.wikipedia.org/wiki/Pseudo-LRU>; Abel, Andreas, and Jan Reineke. "Reverse Engineering of Cache Replacement Policies in Intel Microprocessors and Their Evaluation." *ISPASS* (2014).
