# LRU Cache
from Scratch

A Least-Recently-Used cache, built step by step in Rust. We start with a simple `Vec` that works but is slow, and we finish with a cache where every operation is O(1). You will write a doubly-linked list twice: once in safe Rust (using array positions instead of pointers), and once in unsafe Rust (using real pointers), which is what production libraries ship. Along the way you'll learn why caches exist, what Belady figured out in 1966, why a "read" in an LRU cache is secretly a write, and why Redis, PostgreSQL, Linux, and your CPU all *refuse* to use true LRU.

**Time** ~45 min **Level** Comfortable with basic Rust (`struct`, `impl`, `HashMap`) **Prereqs** You've seen `Option` and `match` before

What you'll have by the end

An O(1) LRU cache in two versions: one in 100% safe Rust, and one using raw pointers. You'll know why a hash map alone isn't enough, why the other half has to be a doubly-linked list, why every node must remember its own key, why `get` changes the cache, and why Redis keeps 24 bits per object instead of two pointers. The whole thing reads in one sitting.

## Contents

1. [Why caches exist](#01why-caches-exist)
2. [A short history of replacement](#02a-short-history-of-replacement)
3. [The problem, stated precisely](#03the-problem-stated-precisely)
4. [The naïve cache](#04the-naïve-cache)
5. [Three structures that each almost work](#05three-structures-that-each-almost-work)
6. [The core insight: hash map + doubly-linked list](#06the-core-insight-hash-map--doubly-linked-list)
7. [Why doubly, why sentinels, why the node stores the key](#07why-doubly-why-sentinels-why-the-node-stores-the-key)
8. [A walk through one capacity-2 cache](#08a-walk-through-one-capacity-2-cache)
9. [Rust's ownership problem](#09rusts-ownership-problem)
10. [Version 1: the safe arena](#10version-1-the-safe-arena)
11. [Version 2: unsafe raw pointers](#11version-2-unsafe-raw-pointers)
12. [Testing it](#12testing-it)
13. [Thread safety](#13thread-safety)
14. [Beyond LRU](#14beyond-lru)
15. [How real systems do it](#15how-real-systems-do-it)
16. [Pitfalls](#16pitfalls)
17. [What's next](#17whats-next)
18. [Sources](#18sources)

---

## 01Why caches exist

Memory is vastly faster than storage. A database cache tries to keep the data you're likely to need in memory. Because the cache cannot hold everything, it eventually has to throw something away. The **replacement policy** decides what gets thrown away. A good policy throws away something you won't need again soon. A bad one throws away something you'll need right away, and that mistake is expensive.

Every program you write already runs on top of a stack of caches it never thinks about. Your CPU has an L1 cache the size of a small text file, an L2 cache the size of a large one, and an L3 cache measured in tens of megabytes. Below those sits main memory, then an SSD, then a spinning disk. The faster a storage medium is, the more it costs per byte — and those two numbers grow apart dramatically:

| Where the data lives | Approximate latency | Relative to L1 |
| --- | --- | --- |
| L1 cache | ~1 ns (3–5 cycles) | 1× |
| L2 cache | ~4 ns | 4× |
| L3 cache | ~10–15 ns | 10–15× |
| Main memory (DDR5) | ~50–80 ns | ~60× |
| NVMe SSD (random) | ~10–100 µs | 10,000–100,000× |
| Spinning disk seek | ~5–15 ms | ~10,000,000× |

These numbers are approximate and change every few years, but the shape never does. The classic table comes from Norvig and Jeff Dean (about 100 ns for RAM, 10 ms for a disk seek)[¹](#cite-norvig); modern DDR5 and NVMe shift the exact values but not the pattern. Reading from RAM is tens of times slower than L1. Reading from disk is a *million* times slower. A program that keeps the data it needs in a small fast place instead of a large slow one wins by a huge margin. That is the whole reason caching exists.

A cache is any smaller, faster store that keeps a *part* of a larger, slower store, betting that you'll want that part again soon. That bet has a name:

**Temporal locality.** If you used a piece of data once, you'll probably use it again soon. Your program loops over the same `Vec` repeatedly. A user refreshes the same news feed. A database query for a popular user runs thousands of times a minute. If memory access were totally random, caches would be pointless — there'd be nothing to predict. Locality is what makes the prediction possible.

There is a twin idea, **spatial locality**: if you touched address `x`, you'll probably touch `x+1` next. CPU caches and disk prefetchers use that one. Software LRU caches like the one we'll build mostly use the *temporal* one.

What's a "working set"?

Peter Denning gave this idea a name in his 1968 paper "The Working Set Model for Program Behavior"[²](#cite-denning). The **working set** of a program is, roughly, the set of pages it has touched in the last little while. If the OS can keep that set in memory, the program runs smoothly. If it can't, the program **thrashes**: it spends all its time waiting for pages it just threw away. Denning's point is that LRU is a cheap way to approximate "keep the working set." Throw away whatever hasn't been touched recently, and you've thrown away something that is, by definition, outside the working set.

The catch: a cache is *small*. It can't hold everything. When it's full and you bring in something new, you must throw something old out. Choosing *what* to throw out is the **replacement policy**, and it's the whole subject of this tutorial. Get it right and your cache almost always has what you need. Get it wrong and the cache is worse than useless.

---

## 02A short history of replacement

Replacement policies didn't start in web frameworks or database config files. They started in the operating systems of the 1960s, and the most important paper is older than most of the people who cite it in interviews.

**1966 — Belady writes "A study of replacement algorithms for a virtual-storage computer."**[³](#cite-belady) IBM was building virtual-memory systems where a program's address space was bigger than physical RAM, so the OS had to pick which *page* to throw away when a new one was needed. Belady sorted the known algorithms into groups, and — most importantly — described **MIN** (now usually called **OPT**): throw away the page whose next use is *farthest in the future*. That's provably the best possible choice. It's also unusable, because it requires knowing the future.

**1968 — Two papers that still run your laptop.** Denning publishes the working-set model[²](#cite-denning). In the same year, Fernando Corbató describes the paging algorithm Multics actually used: a one-bit approximation of LRU that walks a circular list and skips anything recently touched[⁴](#cite-corbato). That one-bit idea would later be named **CLOCK**, and it's what real systems use instead of true LRU (§15).

**1969 — Belady's anomaly.** Belady, Nelson, and Shedler showed something that still surprises people: for some policies, *adding more memory makes the cache miss more often*[⁵](#cite-belady-anomaly). FIFO (throw away the oldest-inserted item) can have more misses with 4 slots than with 3. There's a worked example in §14.

**1970 — Mattson and others prove OPT is optimal**, and introduce **stack algorithms**[⁶](#cite-mattson). A stack policy is one where a cache of size *j* always contains a cache of size *j+1*. Stack policies never hit Belady's anomaly: more memory can never hurt. LRU is a stack policy. FIFO is not. This is the first solid reason to prefer LRU over "just throw out the oldest thing."

**1985 onward — LRU's relationship to optimal becomes precise.** A series of results (Puzak 1985, Lin & Reinhardt 2002, Brock et al. 2013), gathered in Michaud's 2016 paper[⁷](#cite-michaud), prove a nice fact: **every hit that LRU gets, OPT also gets.** LRU can miss where OPT would hit — it's not perfect — but it never *wastes* a hit. That's a stronger guarantee than most heuristics have, and one reason LRU is still the default answer to "what should my cache throw away?" decades later.

**1993–2003 — The descendants.** LRU has a known weakness: a sequential scan can throw away your entire working set (§14). A family of fixes appears: **LRU-K** (O'Neil, O'Neil, Weikum, 1993)[⁸](#cite-lruk), **2Q** (Johnson & Shasha, 1994)[⁹](#cite-2q), and **ARC** (Megiddo & Modha, 2003)[¹⁰](#cite-arc). All of them fix LRU's scan problem while keeping its speed.

The takeaway for the rest of this tutorial: LRU is the *right default* because it's simple, it uses temporal locality, it never hits Belady's anomaly, and it never wastes a hit that OPT would have gotten. Everything in §14 and §15 is either "LRU with an extra fix" or "a cheaper approximation of LRU."

---

## 03The problem, stated precisely

An LRU cache is a key-value store with a fixed capacity and one rule: **when it's full and you insert a new key, throw away the key that was used least recently.** "Used" means either read or written — a `get` counts exactly as much as a `put`.

That last sentence is the important one, and it's the sentence most first attempts get wrong.

The rule

**A read is a write.** In an LRU cache, `get` is not a read-only operation. A hit has to move the key to the front of the "recently used" order, which changes the cache. This is why `get` takes `&mut self` in Rust, why a `RwLock` doesn't help in §13, and why Redis updates a small clock on every `GET`. If you remember one sentence from this tutorial, remember this one.

Here is the contract we'll implement. It's the classic version (LeetCode 146, but also just *the definition*):

```
LRUCache::new(capacity)   — an empty cache that holds at most `capacity` items
get(key) -> Option<&V>    — the value, if present; a miss returns None
                            (and a hit "touches" the key, making it most-recent)
put(key, value)           — insert or overwrite; throw away the LRU item if full
```

And the rule that makes the problem interesting:

> **Both `get` and `put` must run in O(1) time.**

What does O(1) mean?

O(1) means "takes a small, constant amount of time no matter how big the cache is." It doesn't mean instant; it means the work doesn't *grow* as the cache grows. (Technically `HashMap` is *expected* O(1): a very unlucky hash could make a lookup O(n). Everyone ignores that worst case, and so will we. We also pre-size the map so inserts never resize it once the cache is warm — a small real win that's free.)

If the O(1) rule weren't there, this would be a ten-line exercise. With it, it's the problem that famously trips up interview candidates, because — as the next two sections show — *no single obvious data structure satisfies both halves of the contract at once*.

Before we build the fast version, let's build the slow one. "Correct but slow" is always the right first move, and the slow version shows you exactly *where* the time goes.

---

## 04The naïve cache

The simplest thing that could possibly work: a `Vec` of `(key, value)` pairs, kept in order so the most-recently-used item is at index 0 and the least-recently-used is at the end. Lookup is a linear scan. Touching an item means removing it from the middle and putting it back at the front. Throwing something away is just `pop()` from the back.

```rust
/// The simplest LRU cache that could possibly work.
/// Entries live in a Vec in recency order:
/// index 0 = most recently used, last index = least recently used.
pub struct NaiveCache<K, V> {
    capacity: usize,
    entries: Vec<(K, V)>,
}

impl<K: Eq, V: Clone> NaiveCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        Self {
            capacity,
            ntries: Vec::with_capacity(capacity),
        }
    }

    pub fn get(&mut self, key: &K) -> Option<V> {
        // O(n): find the key by scanning the whole Vec.
        let pos = self.entries.iter().position(|(k, _)| k == key)?;
        // O(n): remove() moves every element after `pos`.
        let (k, v) = self.entries.remove(pos);
        // O(n): insert(0, ...) moves every element forward.
        self.entries.insert(0, (k, v.clone()));
        Some(v)
    }

    pub fn put(&mut self, key: K, value: V) {
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &key) {
            // Update: this is a use, so it has to move to the front.
            // Check for an existing key BEFORE considering eviction —
            // overwriting must not throw a live entry away.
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

This is correct. It passes every test an LRU cache can be given. It's also O(n) on every `get` and `put`, because `position` scans the whole vector and `remove`/`insert` shift half of it. For a cache with a thousand entries that's fine. For a million, it isn't — and a cache that gets slower as it grows defeats the point of being a cache.

We clone `V` on `get` so we can return an owned value after putting the pair back in the Vec. The fast versions return `&V` instead, and that choice will have a Rust-shaped consequence in §10.

Predict

Before the next section, look at the code above and name *why* each part is slow. The scan is obvious. There's a second, sneakier cost: `Vec::remove` and `Vec::insert` in the middle have to *shift* every element after the insertion point. You're paying for "keep things in order" by physically moving data around. What data structure keeps things in order *without* moving them?

---

## 05Three structures that each almost work

The contract wants two things at once: **O(1) lookup by key** and **O(1) keeping of recency order**. Here's the uncomfortable truth — three obvious data structures each give you exactly one of those, and fail at the other in the worst possible place.

**A hash map alone.** `HashMap<K, V>` gives you O(1) `get` and O(1) `put`. But it has *no order*. When the cache is full and you need the least-recently-used key, you have to scan every entry to find the one with the oldest access time. O(n) eviction. You built a cache that gets slower the fuller it gets.

**A linked list alone.** A doubly-linked list keeps items in recency order, and — given a pointer to a node — can move that node to the front in O(1) and throw away from the back in O(1). But `get(key)` has to *find* the node first, and a linked list has no way to look things up by key. You'd walk the whole list. O(n) lookup. The hit path — the *most common operation* — is the slow one.

**Sort by access time.** Keep a timestamp per entry and throw away the oldest. That's LRU in spirit, but finding the oldest needs either a sorted structure (O(log n) with a heap) or a full scan (O(n)). And on every `get` you'd have to update the timestamp *and* re-sort. O(log n) or O(n) per operation, when the contract says O(1).

Read those three failures again. Each structure fails at exactly one operation, and the failure is exactly the operation the *other* structure does well:

- The hash map does *lookup* well and *ordering* not at all.
- The linked list does *ordering* well and *lookup* not at all.

That observation is the whole design. The LRU cache is the classic example of **putting two data structures together so each one covers the other's weakness**. The next section wires them together.

Other languages cheat

Python's `collections.OrderedDict` and Java's `java.util.LinkedHashMap` are this combination, shipped in the standard library. `OrderedDict.move_to_end(key)` plus `popitem(last=False)` is an LRU in four lines. Java's `new LinkedHashMap<>(cap, 0.75f, true)` turns on **access-order**; override `removeEldestEntry` and you have a bounded cache. Both are a hash map plus a doubly-linked list under the hood. Rust's standard library gives you the hash map and a `LinkedList` that deliberately does *not* let you reach its inner nodes, so you can't move an arbitrary element to the front in O(1). That's why we have to build this ourselves — and why the `lru` crate exists.

---

## 06The core insight: hash map + doubly-linked list

Keep *both* structures, and make them share the same nodes.

1. A **hash map** from key to node, for O(1) lookup.
2. A **doubly-linked list** of nodes in recency order — most-recently-used at the head, least-recently-used at the tail — for O(1) reordering and eviction.

The important detail: the hash map does *not* map key to value. It maps key to the *node itself* (or a pointer/index to it). That single choice is what makes everything O(1). When `get(key)` runs the map lookup, it gets back exactly the node it needs to move to the head — no list walk, no search.

```
                    HashMap<K, handle-to-node>
                    ┌─────────────────────────────────────┐
                    │  "alice"  ──────────────────┐       │
                    │  "bob"    ────────────┐     │       │
                    │  "carol"  ──────┐     │     │       │
                    └─────────────────┼─────┼─────┼───────┘
                                      │     │     │
                                      ▼     ▼     ▼
         MRU (head)                                      LRU (tail)
           ┌────────┐     ┌────────┐     ┌────────┐
           │ carol  │◄───►│  bob   │◄───►│ alice  │
           └────────┘     └────────┘     └────────┘
```

Every node lives in *both* structures at once. The map points at it so we can find it by key. The list threads it so we know its recency. Neither structure owns the node by itself; they cooperate.

The two hot paths collapse to a handful of O(1) pointer moves:

- **`get(key)` hit:** map lookup (O(1)) → unlink the node (O(1)) → link it in at the head (O(1)) → return the value. Three constant-time steps.
- **`put(key, value)` miss at capacity:** pop the tail node (O(1)) → delete its key from the map (O(1)) → make a new node and link it at the head (O(1)) → insert into the map (O(1)). Four constant-time steps.

That's the whole algorithm. The rest of this tutorial is about three details that make the difference between "almost works" and "correct and fast": why the list must be *doubly* linked, why you want *sentinel* nodes, and why every node has to remember its own *key*.

---

## 07Why doubly, why sentinels, why the node stores the key

Three details, each of which looks like trivia and each of which matters.

**Why doubly-linked?** Because both throwing away and promoting require removing a node from the *middle* of the list, and removing any node in O(1) requires knowing its predecessor. A singly-linked list only stores a forward pointer, so to unlink node *x* you'd have to scan from the head to find the node whose `next` is *x* — O(n). With a `prev` pointer on every node, unlinking *x* is two assignments: `x.prev.next = x.next` and `x.next.prev = x.prev`. That's the whole reason the list is doubly-linked. The extra pointer per node is the price of O(1) removal from the middle.

**Why sentinel nodes?** A sentinel (dummy) node holds no data and is never thrown away. Put one permanent sentinel at the head (before the MRU) and one at the tail (after the LRU). Now the list is *never truly empty*: even with zero real entries, `head.next` and `tail.prev` are always real nodes — each other, if nothing else.

```
  empty cache, two sentinels:

    ┌──────┐                 ┌──────┐
    │ HEAD │◄───────────────►│ TAIL │
    └──────┘                 └──────┘

  one real entry ("bob"):

    ┌──────┐    ┌─────┐    ┌──────┐
    │ HEAD │◄──►│ bob │◄──►│ TAIL │
    └──────┘    └─────┘    └──────┘
```

Every link-and-unlink — insert, remove, evict — becomes the same four pointer assignments, with no `if` checks for "is this the first node?" or "am I removing the last node?". Without sentinels, those edge cases multiply, and one of them is always wrong. We'll use sentinels in the unsafe version in §11. The safe arena in §10 uses a `NIL` index instead (a special "no neighbor" value), which keeps the `Vec` from wasting two slots. Both are the same idea: never let the list be "empty" in a way that needs special handling on the first insert.

**Why does the node store the key?** When you throw away the tail node, you have to remove its entry from the hash map too, or the map grows forever and your "bounded" cache leaks memory. But at eviction time you only hold the *node*, not the key — unless the node remembers it. So every node stores `key`, `value`, `prev`, `next`. The key lives twice (once in the map, once in the node) specifically so that eviction can find and delete the map entry. A node that stores only the value can never be evicted correctly.

The production `lru` crate gets rid of that second copy with a trick we'll meet in §11. For our first version, we clone the key. That's honest, and it's the thing you'll want to fix second.

Here is the pointer surgery in four lines — the whole data-structure half of an LRU cache. This is the sentinel version, so there are no `None` checks:

```rust
// Unlink a node from anywhere in the list. Head, middle, tail —
// no difference, because the neighbors are always real nodes
// (either another entry, or a sentinel).
fn detach(node: &mut Node) {
    node.prev.next = node.next;
    node.next.prev = node.prev;
}

// Splice a node in just after the head sentinel, making it MRU.
fn push_front(head: &mut Node, node: &mut Node) {
    node.next = head.next;
    node.prev = head;
    head.next.prev = node;
    head.next = node;
}
```

Every operation in the cache is built out of these two moves plus a hash-map operation. That's the good news. The bad news is that in Rust, those four little lines are where the compiler pushes back hardest.

---

## 08A walk through one capacity-2 cache

Before we fight the borrow checker, let's walk through the whole thing by hand. Capacity 2, the LeetCode 146 example. Head is on the left (MRU), tail on the right (LRU). After each step, both the list order *and* the map keys have to be right. If either is wrong, the cache is wrong — even if every `get` still returns the right value.

```
put(1, 1)     list [1]              map {1}
put(2, 2)     list [2] ↔ [1]        map {1, 2}
get(1)        list [1] ↔ [2]        1 promoted; 2 is now LRU
put(3, 3)     list [3] ↔ [1]        evict 2 (the tail); map {1, 3}
get(2)        miss
put(4, 4)     list [4] ↔ [3]        evict 1; map {3, 4}
get(1)        miss
get(3)        list [3] ↔ [4]        3 promoted
get(4)        list [4] ↔ [3]
```

Two bugs this trace is designed to catch, and that every broken LRU implementation hits:

1. **Forgetting to promote on `get(1)`.** If the first `get` returns `1` but leaves the list as `[2] ↔ [1]`, then `put(3, 3)` throws away 1 instead of 2. The cache still returns values. It just throws away the wrong keys. Tests that only check return values pass. Tests that check eviction order fail.
2. **Forgetting to delete the map entry on evict.** `put(3, 3)` unlinks 2 from the list but leaves `2` in the map. `get(2)` then finds a node that's no longer in the list — or worse, a freed one. The "bounded" cache has quietly become unbounded.

If you can replay this trace on paper and keep the list and the map in sync, you already understand the data structure. The rest is just writing it in a language that doesn't want two structures to share a node.

---

## 09Rust's ownership problem

If you've seen LRU caches before, it was probably in Python or Java, where the doubly-linked list is ten lines and nothing complains. If you take that same design into Rust and write it with `Box` or `Rc`, the borrow checker stops you — and it stops you for a *good reason*.

The problem is the shape of the data. A doubly-linked list is a graph where nodes point at each other: node *x* points to node *y*, and node *y* points back to node *x*. Rust's ownership model assumes every value has exactly one owner. A doubly-linked list is, by definition, a circle of pointers. "Which node owns which?" has no clean answer. So:

- `Box<Node>` where `Node { prev: Box<Node>, next: Box<Node> }` can't even be written — `Node` would contain itself. `Option<Box<Node>>` gets you a singly-*owned* tree, not a list where two neighbors both point at the middle.
- `Rc<RefCell<Node>>` works — this is the "safe Rust" answer for many small graphs — but `Rc` keeps a reference count (a cost on every clone and drop), `RefCell` moves the borrow rules to runtime (it panics if you mess up), and you still haven't solved the circle: a doubly-linked list of `Rc`s is a circle of strong references that will *leak* unless you remember to use `Weak` for one direction. It works, but you've paid a per-node cost for the privilege.
- `std::collections::LinkedList` exists and *is* doubly-linked, but it deliberately doesn't expose its inner nodes. You can't get a handle to "the node for this key" to move it to the front in O(1); its `remove` is O(n). It's the right structure with the wrong API for this problem.

There are exactly two serious ways to build an O(1) LRU cache in Rust, and this tutorial does both:

1. **Safe Rust: replace pointers with positions in a `Vec`.** The list lives inside an array. `prev`/`next` are `usize` positions, not references. The borrow checker is happy because there are no references at all — just numbers — and we get better cache locality as a free bonus. (§10)

2. **Unsafe Rust: raw pointers.** Do exactly what C would do, but keep it inside a safe API and write down the rule that makes it sound. This is what the production `lru` crate ships. (§11)

Why learn both? The arena version is what you write first, and it's genuinely good. The raw-pointer version is what you graduate to when you need no extra copy of the key and immediate freeing on eviction. Reading both teaches you more about Rust than a hundred `struct` exercises.

What's interior mutability, again?

`RefCell<T>` lets you mutate through a shared `&` by checking the borrow rules at *runtime* instead of compile time. Combined with `Rc`, it's how you build graphs in safe Rust: many owners, mutation when you need it, a panic if you make a mistake.

It's the wrong tool here. An LRU cache's hot path is "look up, unlink, relink." Paying a reference-count bump, a runtime borrow check, and a `Weak` upgrade on every one of those steps is the cost of refusing to pick an owner. The arena picks an owner (the `Vec`). The unsafe version picks an owner (the cache, via `Box`) and carefully tells the compiler a small lie about the pointers. Both are cheaper than `Rc<RefCell<_>>` on the path that runs millions of times a second.

---

## 10Version 1: the safe arena

Here's the idea in one sentence: instead of pointers, store the linked list inside a `Vec`, and let `prev`/`next` be **positions in that `Vec`**. Positions are just numbers — cheap to copy, no ownership, no borrow-checker drama. The `Vec` is the "arena" that owns all the nodes; the positions are our homemade pointers.

We use `usize::MAX` as a special value meaning "no neighbor" (we'll call it `NIL`). Two fields, `head` and `tail`, hold the position of the most-recent and least-recent real nodes, or `NIL` when the cache is empty. When we throw a node away, we don't shrink the `Vec` — we push the freed position onto a **free list** and reuse it next time, so we never allocate more than `capacity` nodes total.

```rust
use std::collections::HashMap;
use std::hash::Hash;

/// `usize::MAX` means "no neighbor". It can never be a real index into a
/// Vec you could actually allocate, so it's a safe sentinel value.
const NIL: usize = usize::MAX;

/// One node of the recency list. `prev`/`next` are indices into the arena,
/// NOT pointers. That's the trick that keeps this 100% safe Rust.
struct Node<K, V> {
    key: K,
    value: V,
    prev: usize,
    next: usize,
}

/// A Least-Recently-Used cache with O(1) get and put, built entirely in
/// safe Rust. The hash map maps key → index; the doubly-linked list lives
/// in `nodes` with the MRU at `head` and the LRU at `tail`.
pub struct LruCache<K, V> {
    capacity: usize,
    /// key → index into `nodes`. Owns one copy of the key.
    map: HashMap<K, usize>,
    /// The arena. Every node, live or sitting on the free list, lives here.
    nodes: Vec<Node<K, V>>,
    /// Indices that were evicted and can be reused. Length ≤ capacity.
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
            // Pre-size so we never rehash while the cache is at capacity.
            // That's what makes the "O(1)" honest in practice.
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

    /// Look up a value WITHOUT changing recency order. Use this for
    /// "does this key exist?" checks that shouldn't count as a use.
    pub fn peek(&self, key: &K) -> Option<&V> {
        self.map.get(key).map(|&idx| &self.nodes[idx].value)
    }

    /// The classic get: O(1). A hit promotes the key to most-recently-used.
    /// Takes `&mut self` because a hit mutates the recency list.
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
        // This check MUST come before the "are we full?" check, or an
        // overwrite of a resident key would evict some other innocent entry.
        if let Some(&idx) = self.map.get(&key) {
            self.nodes[idx].value = value;
            self.detach(idx);
            self.push_front(idx);
            return;
        }

        // The key is new. If we're full, evict the least-recently-used
        // entry (the tail) and recycle its slot.
        if self.map.len() == self.capacity {
            let victim = self.tail;
            debug_assert_ne!(victim, NIL, "full cache must have a tail");
            self.detach(victim);
            self.map.remove(&self.nodes[victim].key);
            self.free.push(victim);
        }

        // Allocate a slot: reuse a freed one, or push a fresh node.
        // We clone the key once into the node; the original moves into the map.
        // Reusing a slot assigns into the old Node, which drops the previous
        // K and V — so eviction's destructor runs here, one insert later.
        let idx = if let Some(idx) = self.free.pop() {
            let node = &mut self.nodes[idx];
            node.key = key.clone();
            node.value = value;
            node.prev = NIL;
            node.next = NIL;
            idx
        } else {
            self.nodes.push(Node {
                key: key.clone(),
                value,
                prev: NIL,
                next: NIL,
            });
            self.nodes.len() - 1
        };

        self.map.insert(key, idx);
        self.push_front(idx);
    }

    /// Unlink node `idx` from wherever it is in the recency list.
    /// Copies the neighbor indices out first so we can mutate the arena
    /// without fighting overlapping borrows of `self.nodes`.
    fn detach(&mut self, idx: usize) {
        let (prev, next) = {
            let node = &self.nodes[idx];
            (node.prev, node.next)
        };

        if prev == NIL {
            self.head = next; // idx was the head
        } else {
            self.nodes[prev].next = next;
        }

        if next == NIL {
            self.tail = prev; // idx was the tail
        } else {
            self.nodes[next].prev = prev;
        }
    }

    /// Insert node `idx` at the front, making it the most-recently-used.
    fn push_front(&mut self, idx: usize) {
        self.nodes[idx].prev = NIL;
        self.nodes[idx].next = self.head;

        if self.head == NIL {
            self.tail = idx; // the list was empty
        } else {
            self.nodes[self.head].prev = idx;
        }

        self.head = idx;
    }
}
```

Read `detach` and `push_front` slowly — they are the whole data structure. `detach` handles all three positions (head, middle, tail) with the same four lines because it checks "is my neighbor `NIL`?" instead of special-casing. `push_front` handles "empty list" and "non-empty list" the same way. Those `if prev == NIL` checks are exactly the checks sentinels would delete; we accepted them so the arena doesn't have to hold two dummy nodes whose `K` and `V` we'd have to invent.

**Why `get` takes `&mut self` and returns `&V`.** A hit reorders, so the method needs exclusive access. It then hands you a reference into the arena. Rust's borrow checker will not let you call `put` (or even another `get`) while you still hold that `&V`:

```rust
let mut cache = LruCache::new(2);
cache.put("a", 1);
let v = cache.get(&"a");   // cache is mutably borrowed
cache.put("b", 2);         // error: cannot borrow `cache` as mutable
println!("{v:?}");
```

That's not a bug. The `&V` points at a `Node` that `put` might throw away and overwrite. The compiler is stopping a use-after-free that a garbage-collected language would silently turn into "you got the new occupant's value." If you need the value *and then* more cache operations, clone it — or use `peek` when you don't want to count the access. Production APIs (`lru::LruCache::get`) have the same signature for the same reason.

**Why the arena is genuinely good.** All nodes live in one contiguous `Vec`, so walking the list touches memory that's likely already hot — no pointer-chasing across the heap. Positions are bounds-checked by `Vec` for free, so a bug becomes a clean panic instead of a segfault. And it's 100% safe Rust.

**Why you might still want the unsafe version.** Two real costs hide here. First, `K: Clone` — the key is copied into both the map and the node. For integers and `String`s that's fine; for a huge key it's a real second copy. Second, throwing a node away doesn't drop its `K`/`V` until the slot is reused (the very next `put`, when the cache is full). For a bounded cache of a known size that's usually fine. For a cache of `File` handles, you want the cleanup to run *now*, which is what the pointer version does.

---

## 11Version 2: unsafe raw pointers

Now the version a production library ships. Nodes are individually `Box`-allocated, and the list threads `NonNull` raw pointers through them. We use two sentinel nodes so `detach` and `push_front` have no empty-list branches — the four-line pointer surgery from §7, written out literally. This can drop the `Clone` bound (the `lru` crate does; we show how at the end) and frees each node the moment it's thrown away, but it puts the soundness of the whole thing on *your* shoulders.

The safety argument, in one paragraph, because unsafe Rust is only acceptable when you can state the rule it upholds:

> **Invariant:** the two sentinels are allocated for the lifetime of the cache and never freed until `Drop`. Every live (non-sentinel) node is in the hash map exactly once and is reachable by walking `head.next → … → tail`. No live node is reachable twice. The only code that frees a live node is eviction (which needs `&mut self`) and `Drop` (which runs once, after the cache is gone). Therefore a pointer read through `NonNull` in `get`/`put` is always valid and never shared with a concurrent writer, because all mutation goes through `&mut self`, which the borrow checker guarantees is exclusive.

That rule is why the `unsafe` blocks are sound: we never hand out a reference that could outlive the node, and we never mutate through two paths at once.

```rust
use std::collections::HashMap;
use std::hash::Hash;
use std::ptr::NonNull;

/// A node of the recency list. Sentinels have `key`/`value` as None;
/// real entries always have Some. `prev`/`next` are never None: the
/// list is a closed chain HEAD ↔ … ↔ TAIL.
struct Node<K, V> {
    key: Option<K>,
    value: Option<V>,
    prev: NonNull<Node<K, V>>,
    next: NonNull<Node<K, V>>,
}

pub struct LruCache<K, V> {
    capacity: usize,
    /// key → node pointer. Owns one copy of the key.
    map: HashMap<K, NonNull<Node<K, V>>>,
    /// Dummy node sitting before the MRU. Never holds data.
    head: NonNull<Node<K, V>>,
    /// Dummy node sitting after the LRU. Never holds data.
    tail: NonNull<Node<K, V>>,
}

impl<K: Eq + Hash + Clone, V> LruCache<K, V> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");

        // Allocate two dummy nodes. We temporarily set prev/next to
        // dangling and then immediately point them at each other;
        // nothing reads the dangling values in between.
        let mut head = NonNull::from(Box::leak(Box::new(Node {
            key: None,
            value: None,
            prev: NonNull::dangling(),
            next: NonNull::dangling(),
        })));
        let mut tail = NonNull::from(Box::leak(Box::new(Node {
            key: None,
            value: None,
            prev: NonNull::dangling(),
            next: NonNull::dangling(),
        })));

        // SAFETY: both pointers come from Box::leak of a fully
        // initialized Node. We have exclusive access; this is
        // the setup of the invariant, not a use of it.
        unsafe {
            head.as_mut().next = tail;
            tail.as_mut().prev = head;
        }

        Self {
            capacity,
            map: HashMap::with_capacity(capacity),
            head,
            tail,
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn get(&mut self, key: &K) -> Option<&V> {
        let node = *self.map.get(key)?;
        self.detach(node);
        self.push_front(node);
        // SAFETY: `node` is a live non-sentinel (it came from the map).
        // `get` takes `&mut self`, so no other reference exists. The
        // value is Some for every live node.
        unsafe { (*node.as_ptr()).value.as_ref() }
    }

    pub fn put(&mut self, key: K, value: V) {
        if let Some(&node) = self.map.get(&key) {
            // SAFETY: same exclusive-access invariant as get().
            unsafe {
                (*node.as_ptr()).value = Some(value);
            }
            self.detach(node);
            self.push_front(node);
            return;
        }

        if self.map.len() == self.capacity {
            // The LRU is the node just before the tail sentinel.
            // SAFETY: the invariant says tail.prev is always a real
            // node when the map is non-empty, which it is at capacity.
            let lru = unsafe { (*self.tail.as_ptr()).prev };
            self.detach(lru);
            unsafe {
                // Read the key *before* freeing, and remove it from
                // the map *before* the Box drops. Reverse that order
                // and you either double-free K or read freed memory.
                let stolen_key = (*lru.as_ptr()).key.take();
                if let Some(ref k) = stolen_key {
                    self.map.remove(k);
                }
                drop(Box::from_raw(lru.as_ptr()));
            }
        }

        let node = NonNull::from(Box::leak(Box::new(Node {
            key: Some(key.clone()),
            value: Some(value),
            prev: NonNull::dangling(),
            next: NonNull::dangling(),
        })));
        self.map.insert(key, node);
        self.push_front(node);
    }

    /// Unlink `node` from the list. With sentinels this is four
    /// assignments and no branches — the §7 pseudocode, verbatim.
    fn detach(&mut self, node: NonNull<Node<K, V>>) {
        unsafe {
            let prev = (*node.as_ptr()).prev;
            let next = (*node.as_ptr()).next;
            (*prev.as_ptr()).next = next;
            (*next.as_ptr()).prev = prev;
        }
    }

    /// Make `node` the new MRU: splice it in just after the head sentinel.
    fn push_front(&mut self, node: NonNull<Node<K, V>>) {
        unsafe {
            let next = (*self.head.as_ptr()).next;
            (*node.as_ptr()).prev = self.head;
            (*node.as_ptr()).next = next;
            (*next.as_ptr()).prev = node;
            (*self.head.as_ptr()).next = node;
        }
    }
}

impl<K, V> Drop for LruCache<K, V> {
    fn drop(&mut self) {
        // Walk the real entries (skip the two sentinels) and free each
        // Box. The HashMap then drops its cloned keys; those are
        // separate allocations, so this is not a double-free of K.
        unsafe {
            let mut cur = (*self.head.as_ptr()).next;
            while cur != self.tail {
                let next = (*cur.as_ptr()).next;
                drop(Box::from_raw(cur.as_ptr()));
                cur = next;
            }
            drop(Box::from_raw(self.head.as_ptr()));
            drop(Box::from_raw(self.tail.as_ptr()));
        }
    }
}
```

**Why `Drop` is necessary.** `NonNull` is a raw pointer with no destructor. `Box::leak` / `Box::into_raw` detaches the allocation from Rust's cleanup. When the `HashMap` is dropped, its keys (the cloned `K`s) are freed, but the `Box`es behind the `NonNull`s are *not* — raw pointers don't own anything. Without the manual `Drop`, every node the cache ever allocated would leak. This is the single most common bug in hand-rolled unsafe collections, and it's worth remembering: **if you `Box::into_raw` (or `Box::leak`), something must `Box::from_raw`.**

**The `KeyRef` trick, which drops `K: Clone`.** The `lru` crate does not store `K` in the HashMap. It stores a `KeyRef<K> { k: *const K }` whose `Hash` and `Eq` implementations follow the pointer and hash/compare the `K` living *in the node*[¹¹](#cite-lru). The key lives once, in the node; the map holds a pointer to it. That's also why the crate's `Drop` must be careful not to let the HashMap drop first while those pointers still dangle. The clone in our version is a teaching simplification, not a requirement of the design.

**Which version should you write?** For a learning project or a small bounded cache: the arena version. It's safe, fast enough, and its failure mode is a panic, not memory corruption. For a serious cache that needs to free memory right away or drop the `Clone` bound: the raw-pointer version — or, in real life, the well-audited `lru` crate, which is this design plus `KeyRef` and a few refinements. The point of writing both is that you now understand what the crate is doing under the hood.

What's intentionally missing

This implementation is meant to read clearly, not to be the one you publish. Production versions:

- Use `KeyRef` (or hashbrown's raw table) so `K` is stored once.
- Use `MaybeUninit<K>` / `MaybeUninit<V>` on sentinel nodes so you don't pay for `Option`'s tag byte.
- Add `get_mut`, `pop`, `pop_lru`, `peek_mut`, `resize`, and `iter` (oldest to newest).
- Mark `Send`/`Sync` correctly: the cache is `Send` if `K` and `V` are, and `Sync` if they are, because `&LruCache` can't mutate.
- Take `NonZeroUsize` for `capacity` so a zero-size cache can't be written at all.

---

## 12Testing it

An LRU cache has exactly one rule to check, and every good test is a version of it: **at all times, the list order is the true recency order, and eviction always removes the true least-recently-used key.** The classic acceptance test is the LeetCode 146 example, which is designed to catch the two most common bugs (forgetting to promote on `get`, and forgetting to remove the map entry on evict):

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_example() {
        let mut c = LruCache::new(2);
        c.put(1, 1);
        c.put(2, 2);
        assert_eq!(c.get(&1), Some(&1)); // promotes 1 to MRU
        c.put(3, 3);                     // evicts 2 (now the LRU)
        assert_eq!(c.get(&2), None);
        c.put(4, 4);                     // evicts 1
        assert_eq!(c.get(&1), None);
        assert_eq!(c.get(&3), Some(&3));
        assert_eq!(c.get(&4), Some(&4));
    }

    #[test]
    fn update_is_a_use_and_does_not_evict() {
        let mut c = LruCache::new(2);
        c.put(1, 10);
        c.put(2, 20);
        c.put(1, 11); // overwrite, not insert — must NOT evict 2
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
        c.put(3, 3);                      // 1 was NOT re-promoted, so it goes
        assert_eq!(c.get(&1), None);
        assert_eq!(c.get(&3), Some(&3));
    }

    #[test]
    fn capacity_one_evicts_on_every_new_key() {
        let mut c = LruCache::new(1);
        c.put(1, 1);
        c.put(2, 2);
        assert_eq!(c.get(&1), None);
        assert_eq!(c.get(&2), Some(&2));
        c.get(&2); // promote the only element; still the only element
        c.put(3, 3);
        assert_eq!(c.get(&2), None);
        assert_eq!(c.get(&3), Some(&3));
    }
}
```

Here is the state of the list after each step of the classic example, so you can check the rule directly (capacity 2, head on the left) — the same walk as §8:

```
put(1,1)   [1]
put(2,2)   [2] ↔ [1]        map {1, 2}
get(1)     [1] ↔ [2]        1 promoted to MRU
put(3,3)   [3] ↔ [1]        evict 2 (LRU)   map {1, 3}
get(2)     miss
put(4,4)   [4] ↔ [3]        evict 1 (LRU)   map {3, 4}
get(1)     miss
get(3)     [3] ↔ [4]
get(4)     [4] ↔ [3]
```

For a deeper check, add a test that walks the list and asserts the *entire* order, not just the head and tail — a helper that collects keys from `head` to `tail` and compares against the expected `Vec`. If your `detach`/`push_front` have a subtle middle-of-list bug, this is the test that finds it. Also test `capacity == 1` explicitly: it's where single-node head/tail edge cases hide.

---

## 13Thread safety

Making a cache thread-safe is usually a one-line `Mutex::new(...)` job — but LRU has a twist that surprises people, and it's the same twist as §3.

**A "read" is not read-only.** In most maps, `get` doesn't change anything, so you'd reach for `RwLock`: many readers at once, one writer. But in an LRU cache, `get` *moves the node to the head*, which changes the list. So `get` must take the *write* lock too. A `RwLock` buys you nothing here — every operation is a write. The honest, simple answer is a plain `Mutex`:

```rust
use std::sync::Mutex;

pub struct ThreadSafeLru<K, V> {
    inner: Mutex<LruCache<K, V>>,
}

impl<K: Eq + Hash + Clone, V: Clone> ThreadSafeLru<K, V> {
    pub fn get(&self, key: &K) -> Option<V> {
        // lock() is required even for get, because get reorders.
        self.inner.lock().unwrap().get(key).cloned()
    }

    pub fn put(&self, key: K, value: V) {
        self.inner.lock().unwrap().put(key, value);
    }
}
```

Note the `V: Clone` and `.cloned()`: you can't return `&V` out of a mutex guard, because the guard — and therefore the `&V` it produces — would have to outlive the lock. Returning an owned clone is the standard workaround.

**When a single mutex isn't enough**, the next step is **sharding**: keep *N* independent LRU caches, each with its own lock, and pick which one a key belongs to by hashing the key.

```rust
pub struct ShardedLru<K, V> {
    shards: Vec<Mutex<LruCache<K, V>>>,
}

impl<K: Eq + Hash + Clone, V: Clone> ShardedLru<K, V> {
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

The tradeoff: contention drops by a factor of N, but eviction becomes *slightly* wrong, because a hot key in one shard can be thrown away while a cold key in another shard survives. Each shard is a perfect LRU; the *whole cache* is not. For most real workloads the approximation is invisible and the speed win is real. Hash the key *before* touching any lock — that's the point of sharding.

For a production cache in Rust you'd normally not write any of this yourself. Crates like `moka` implement concurrent caches with per-shard eviction, expiry, and so on. The value of this section is knowing *what* they're doing when they say "concurrent LRU", and why the sharding approximation exists.

CLOCK, the lock-friendly cousin

There's a deeper reason CLOCK (and not linked-list LRU) shows up in kernels and databases. Moving a node to the head of a linked list is a write to *two neighboring nodes' pointers* plus the head pointer. Under a lock, that's a single shared point that every hit has to fight over. CLOCK's hit path is just "set a bit on this page" — a write to *this* page's metadata, not to a shared list head. Corbató's 1968 paper already made this point; Bansal and Modha's CAR paper[¹³](#cite-car) restates it for modern caches: **the reason to approximate LRU is often concurrency, not memory.**

---

## 14Beyond LRU

LRU is the right default, but it has two famous blind spots, and knowing them is what separates "uses a cache" from "understands caches."

**Blind spot 1: sequential scans.** Imagine a cache of size 100 and a workload that reads 10,000 items once each, one after another (a table scan, a log replay, a full-text search). Every read is a miss that inserts a new item and throws away the least-recently-used — which is, at that moment, a *perfectly good* item you still need. By the end of the scan, your whole working set has been thrown away by data you'll never read again. This is called **cache pollution**, and pure LRU has no defense against it. PostgreSQL's answer, which we'll see in §15, is to not use the main cache at all for a big sequential scan.

**Blind spot 2: frequency vs. recency.** LRU asks "how long since I last saw this?" not "how often do I see it?" A key used once a minute, every minute, is always "recently used" and always survives — which is fine — but a key that was used a thousand times yesterday and not today gets thrown away, even though it may be the most valuable entry in the cache. LFU (Least-Frequently-Used) asks the frequency question instead, and answers it correctly, at the cost of needing a counter that fades over time so "frequently used in 2019" doesn't stick around forever.

### Belady's anomaly, worked

FIFO is the policy that looks like LRU if you squint (both throw away "something old") and is the policy you must not confuse with it. The classic counterexample[⁵](#cite-belady-anomaly) is this sequence of page requests:

```
1, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5
```

Run FIFO with 3 slots: **9 misses**. Run it with 4 slots: **10 misses**. More memory, more misses. The extra slot changes *which* page sits at the front of the queue when the later requests arrive, so a page that would have been gone (and re-requested at a convenient time) is still around, which pushes a *different* page out just in time for it to be needed.

LRU cannot do this. Because LRU is a stack algorithm, a size-3 LRU cache is always a subset of the size-4 one. A hit at size 3 is a hit at size 4. Adding a slot never kicks out something the smaller cache would have kept. That's the theorem, and it's the cleanest argument in this whole tutorial for why "just use FIFO, it's simpler" is wrong.

### The family tree

- **FIFO** — throw away the oldest *inserted*. Simple. Hits Belady's anomaly. Not a stack policy.
- **LFU** — throw away the least *frequently* used. Good for stable working sets with occasional scans; needs a fading counter.
- **MRU** — throw away the most-recently used. Usually a bad idea; correct only when the pattern is "read once, never again" (a media-player buffer is the textbook case).
- **Second chance / CLOCK** — a circular list where each item has a "used recently?" bit. On eviction, walk forward; if the bit is set, clear it and move on (a "second chance"). A one-bit-per-item approximation of LRU that's much cheaper to run, and what real operating systems and databases ship. Corbató, 1968[⁴](#cite-corbato).
- **LRU-K** — track the time of the *K*-th most recent use, not the most recent, and throw away by that. A scan reads each item once, so their 2nd-most-recent use is "never" and they get thrown away first. Fixes scan pollution. LRU-1 *is* LRU.
- **2Q** — two queues: new items go into a small FIFO; if they're used again while there, they're promoted to the main LRU list. Cheap, scan-resistant. Linux's active/inactive lists are this idea with a clock twist.
- **ARC** — two lists (one for recency, one for frequency) whose relative size *adapts* to the workload, plus "ghost" lists of recently-thrown-away keys that tell it which way to lean. The gold standard for hit ratio on mixed workloads, at the cost of more bookkeeping.

The deeper lesson is the one from §2: LRU sits in a sweet spot. It's a stack policy (no Belady's anomaly), it never wastes a hit that OPT would get, and it's one simple data structure. The moment you need more, you're trading simplicity for scan-resistance (2Q, LRU-K) or frequency-awareness (LFU, ARC). The data structure you just built — hash map plus doubly-linked list — is the foundation most of these fancier policies still build on; they differ in what they do with the ordering, not in how they store it.

### CLOCK, in forty lines

Because §15 is going to tell you that nobody runs true LRU at scale, here is the thing they run instead. A circular buffer, one reference bit per slot, a hand that only moves on eviction. Hits are "set a bit." Eviction is "spin until you see a bit that's already clear."

```rust
pub struct ClockCache<K, V> {
    capacity: usize,
    /// The ring. `referenced` is the CLOCK bit.
    slots: Vec<Option<Slot<K, V>>>,
    /// Where the hand is. Only advances on eviction, never on hit.
    hand: usize,
    map: HashMap<K, usize>,
}

struct Slot<K, V> {
    key: K,
    value: V,
    referenced: bool,
}

impl<K: Eq + Hash + Clone, V> ClockCache<K, V> {
    pub fn get(&mut self, key: &K) -> Option<&V> {
        let &idx = self.map.get(key)?;
        // A hit is one store. No list splice, no pointer writes
        // to neighbors, no shared head to bounce between cores.
        self.slots[idx].as_mut().unwrap().referenced = true;
        self.slots[idx].as_ref().map(|s| &s.value)
    }

    pub fn put(&mut self, key: K, value: V) {
        if let Some(&idx) = self.map.get(&key) {
            let slot = self.slots[idx].as_mut().unwrap();
            slot.value = value;
            slot.referenced = true;
            return;
        }
        if self.map.len() == self.capacity {
            self.evict();
        }
        // First empty slot, or the hole evict() just opened.
        let idx = self.slots.iter().position(|s| s.is_none()).unwrap_or(self.hand);
        if idx == self.slots.len() {
            self.slots.push(None);
        }
        self.map.insert(key.clone(), idx);
        self.slots[idx] = Some(Slot { key, value, referenced: true });
    }

    fn evict(&mut self) {
        // The clock hand. Give every referenced page a second chance
        // by clearing its bit and moving on. Stop at the first page
        // whose bit was already clear: that's our LRU approximation.
        loop {
            if self.hand == self.slots.len() {
                self.hand = 0;
            }
            match &mut self.slots[self.hand] {
                Some(slot) if slot.referenced => {
                    slot.referenced = false;
                    self.hand += 1;
                }
                Some(slot) => {
                    self.map.remove(&slot.key);
                    self.slots[self.hand] = None;
                    return;
                }
                None => return,
            }
        }
    }
}
```

If every bit is set, CLOCK falls back to FIFO: the hand walks all the way around, clears everything, and throws away the first page it saw. If hits keep resetting bits, hot pages survive many sweeps. That is the entire algorithm, and it is what PostgreSQL, Linux, and (in a hardware costume) your CPU are doing.

---

## 15How real systems do it

Here is the punchline of the whole tutorial, and the part that surprises people: **almost no production system implements true LRU.** True LRU needs either a per-item timestamp you can sort, or the move-a-node-on-every-access linked list we just built — and at the scale of a Redis server, a database buffer pool, or a CPU cache, that per-access cost is too high or the per-item pointer overhead is too much. So everyone approximates. Each of these is a case study in what "good enough" costs.

**Redis — sample-and-evict.** Redis objects carry a 24-bit "LRU clock" field (the low bits of Unix time in seconds; it overflows after 194 days, which antirez decided was fine because keys are touched much more often than that)[¹⁴](#cite-antirez). When Redis needs to throw something away, it does *not* scan for the true oldest key, and it does *not* keep a linked list. It samples `maxmemory-samples` random keys (default 5) and throws away the stalest *of the sample*, feeding a small pool of 16 entries that keeps good candidates across evictions so a great candidate found on this sample isn't wasted before the next[¹⁵](#cite-redis-lru). No linked list, no O(n) scan — just a 24-bit clock per object and a few random probes. antirez's measurements: with 10 samples, the approximation is "almost as accurate as theoretical LRU." The memory argument is decisive: a doubly-linked list would add two fat pointers per key to a data structure that exists precisely because memory is scarce. Redis 4.0 later packed LFU into the same 24 bits (16-bit last-decrement time + 8-bit logarithmic counter), because what you actually want is the keys *most likely to be requested again*, and recency is only a rough proxy for that[¹⁴](#cite-antirez).

**PostgreSQL — clock-sweep with usage counts.** The shared buffer cache is a circular array of buffers. Each buffer has a usage count, incremented (up to `BM_MAX_USAGE_COUNT`, which is 5) whenever the buffer is used, and a clock hand that walks the ring looking for a victim[¹⁶](#cite-pg-buffer). The sweep skips pinned buffers; a buffer with a nonzero count gets its count lowered and skipped; a buffer with count zero is the victim. A hot page that reached count 5 survives *five* full passes before it can be thrown away. It's LRU-ish, mildly scan-resistant, and — crucially — it never does a per-access list move; the cost on the hit path is a counter bump that was happening anyway.

PostgreSQL also cheats on the scan problem directly. A large sequential scan or `VACUUM` does **not** dump pages into the main clock. It uses a small **ring buffer** of its own, a few dozen pages recycled in a circle, so a 200 GB table scan can't throw away your working set[¹⁶](#cite-pg-buffer). That's the most honest engineering in this section: if the policy can't survive a scan, don't feed the scan to the policy.

**Linux — two lists, not one.** The page cache keeps an `active_list` and an `inactive_list`, a design the kernel authors describe as a simplified **2Q** with a clock twist. New pages start on the inactive list; being used a second time moves them toward the active list; reclamation drains the inactive list first. The "recently used" signal is a single reference bit per page, checked by a clock hand — one bit instead of a pointer-chase[¹⁷](#cite-linux). Pages touched once (a use-once read) die on the inactive list without ever polluting the active one. That's the scan fix, in two lists.

**Your CPU — pseudo-LRU.** A hardware cache with 16-way associativity can't afford true LRU: tracking a full order of 16 ways per set would need a comparison network in the hit path, and the silicon cost balloons. So CPUs use **tree-PLRU**: a binary tree of bits per set (*n*−1 bits for *n* ways) that *approximates* the least-recently-used way. Each bit says "the LRU is in my left half" or "in my right half"; an access flips the bits on the path so they point *away* from the way you just touched; eviction walks the bits toward the LRU[¹⁸](#cite-plru). The Intel 486 and PowerPC G4 used it; reverse-engineering has shown modern Intel L1/L2 still do, sometimes with a randomized low bit[¹⁸](#cite-plru). It's deliberately *not* exact — a known 4-way pattern can throw away the second-least-recently-used instead of the true LRU — because the approximation is within a few percent of true LRU at a fraction of the transistor cost.

The pattern across all four: **measure age in a few bits, and approximate the eviction decision rather than keeping a perfect order.** The doubly-linked list you built in §10–§11 is the *conceptually correct* model — and it's exactly what Redis, Linux, and your CPU decided was too expensive to run. That's worth knowing when your own cache hits a million entries: at some point you graduate from the linked list to a clock, exactly the way those systems did.

---

## 16Pitfalls

The failure modes, collected, because every one of these has shipped in real code:

1. **Forgetting to promote on `get`.** If a hit returns the value but doesn't move the node to the head, your recency order silently drifts from reality. The cache returns correct values and throws away the *wrong* keys. It passes every test that checks return values and fails every test that checks eviction order. The quietest bug, and the most common.

2. **Forgetting the key in the node.** If a node stores only `value`, eviction can't find and delete the map entry. The map grows forever and your "bounded" cache is a leak. This is why §7 insists on `key` in the node.

3. **Using a singly-linked list.** You need O(1) removal of any node. A singly-linked list can't do that — removing node *x* requires finding *x*'s predecessor, which is a scan. The moment you think "I'll just use a singly-linked list to save memory," you've brought back O(n).

4. **Getting the splice order wrong.** In `push_front`, if you assign `head.next = node` *before* saving the old `head.next`, you lose the reference to the node that now needs its `prev` updated. Always save the old neighbors first, then overwrite. Sentinels don't save you from this; they only save you from the empty-list form of it.

5. **Evicting before checking for an update.** `put` on an *existing* key must not throw anything away — it's an overwrite, not an insert. Check "does this key already exist?" *before* the "am I full?" check, or you'll throw away a live entry to make room for one that was already there.

6. **Unsafe: leaking on drop.** `NonNull` has no destructor. If you `Box::into_raw` a node and never `Box::from_raw` it, every allocation leaks. Every unsafe collection needs a `Drop` that walks and frees. This is the bug that takes down long-running servers, because it looks fine in a unit test.

7. **Unsafe: use-after-free on the key during eviction.** Read the node's key *before* freeing the node, and use it to `map.remove` *before* the `drop(Box::from_raw(...))`. Free first and you're reading freed memory.

8. **Assuming a `RwLock` helps.** In an LRU cache, `get` changes the order, so "read" operations still need the write lock. A `RwLock` serializes identically to a `Mutex` but with more overhead and a false sense of concurrency. (§13)

9. **Zero or one capacity.** `capacity == 0` makes eviction nonsense (you'd throw away the item you're about to insert, forever). Assert on construction, or take `NonZeroUsize`. And test `capacity == 1` explicitly — it's where single-node head/tail edge cases hide.

10. **Holding `&V` across a `put`.** The compiler will stop you if you still have the reference in scope. If you `clone()` to work around it and then `put` throws away that key, you have a stale copy, not a stale pointer. That's fine. What isn't fine is `unsafe`ly keeping a pointer from `get` and using it after a later `put`. The safe API exists to make that a compile error.

11. **Believing LRU is always the answer.** On sequential-scan workloads, LRU throws away your whole working set (§14). If your pattern is "scan everything once," LRU is worse than FIFO or random. Know the workload before you pick the policy. PostgreSQL's ring buffer for sequential scans is the proof that sometimes the right fix is to *not use the cache*.

---

## 17What's next

The natural extensions, in the order you'd actually build them:

- **`get_mut`, `pop`, `peek` family.** A real cache wants to change a value in place, remove a specific key, and look without reordering. All three are two-line variations on the moves you already have.
- **TTL / expiry.** Let entries carry an optional deadline and expire them on access, the way Redis does. This turns the cache into a general memoization tool.
- **Weighted capacity.** Bound by *bytes*, not *count* — track each entry's size and throw things away until you're under budget. Useful when values vary wildly in size.
- **The `lru` crate.** Read its source now that you know the design. You'll recognize every piece: dummy head/tail, `NonNull<LruEntry>`, `detach`/`attach`, and the `KeyRef` wrapper that lets it avoid `K: Clone`[¹¹](#cite-lru).
- **Implement CLOCK for real.** §14's sketch is the thing Redis, Linux, and your CPU all do instead of the linked list. Tighten it (pre-allocate the ring, skip the `position` scan on insert) and measure it against the arena LRU as capacity grows.
- **Benchmark against `HashMap` + `VecDeque`.** The "cheat" version (a map plus a `VecDeque` of keys) is O(n) on promotion but has great cache behavior at small *n*. Measure where the arena version wins and loses as capacity grows — you'll learn more from the crossover point than from either implementation alone.
- **Then go concurrent.** Wrap the arena in a `Mutex`, then shard it. Then read `moka`. You'll recognize the shards.

And a thought to leave on: the LRU cache is the answer to the same question every cache in your computer answers — *when I run out of room, what do I throw away?* — and it answers with a single bet on human (and program) behavior: **whatever you touched most recently, you'll probably touch again.** It's a terrible rule for a lot of life, and a surprisingly good one for software. Belady proved in 1966 that you can't do better than "throw away what you'll need furthest in the future" *unless you can see the future*; LRU is what you get when you give up the oracle and bet on the past instead. Now you can build it, both the honest safe way and the production unsafe way, and you know why everyone at scale quietly replaces it with a clock.

---

## 18Sources

1. <a id="cite-norvig"></a>Norvig, Peter. "Teach Yourself Programming in Ten Years" (latency table); Dean, Jeff. "Designs, Lessons and Advice from Building Large Distributed Systems" (2009). Updated ballpark numbers for DDR5 / NVMe from contemporary memory-hierarchy tables.
2. <a id="cite-denning"></a>Denning, Peter J. "The working set model for program behavior." *Communications of the ACM* 11, no. 5 (1968): 323–333.
3. <a id="cite-belady"></a>Belady, L. A. "A study of replacement algorithms for a virtual-storage computer." *IBM Systems Journal* 5, no. 2 (1966): 78–101.
4. <a id="cite-corbato"></a>Corbató, F. J. "A paging experiment with the Multics system." MIT Project MAC, MAC-M-384 (1968).
5. <a id="cite-belady-anomaly"></a>Belady, L. A., R. A. Nelson, and G. S. Shedler. "An anomaly in space-time characteristics of certain programs running in a paging machine." *Communications of the ACM* 12, no. 6 (1969).
6. <a id="cite-mattson"></a>Mattson, R. L., J. Gecsei, D. R. Slutz, and I. L. Traiger. "Evaluation techniques for storage hierarchies." *IBM Systems Journal* 9, no. 2 (1970).
7. <a id="cite-michaud"></a>Michaud, Pierre. "Some mathematical facts about optimal cache replacement." *ACM Transactions on Architecture and Code Optimization* 13, no. 4 (2016). (For "every LRU hit is also an OPT hit," attributing the result to Puzak 1985, Lin & Reinhardt 2002, and Brock et al. 2013.)
8. <a id="cite-lruk"></a>O'Neil, Elizabeth J., Patrick E. O'Neil, and Gerhard Weikum. "The LRU-K page replacement algorithm for database disk buffering." *ACM SIGMOD* (1993).
9. <a id="cite-2q"></a>Johnson, Theodore, and Dennis Shasha. "2Q: A low overhead high performance buffer management replacement algorithm." *VLDB* (1994).
10. <a id="cite-arc"></a>Megiddo, Nimrod, and Dharmendra S. Modha. "ARC: A self-tuning, low overhead replacement cache." *USENIX FAST* (2003).
11. <a id="cite-lru"></a>Froelich, Jerome. `lru` crate (`jeromefroe/lru-rs`). HashMap of `KeyRef<K>` (`*const K`) to `NonNull<LruEntry<K, V>>`, dummy head/tail sigils. <https://github.com/jeromefroe/lru-rs>
12. <a id="cite-schnellru"></a>`schnellru`. Stores entries in hashbrown's `RawTable` and threads the LRU list with indices, so `K` lives once. <https://docs.rs/schnellru>
13. <a id="cite-car"></a>Bansal, Sorav, and Dharmendra S. Modha. "CAR: Clock with Adaptive Replacement." *USENIX FAST* (2004).
14. <a id="cite-antirez"></a>Sanfilippo, Salvatore (antirez). "Random notes on improving the Redis LRU algorithm" (2016). 24-bit LRU clock, 194-day overflow, sample-and-pool, later LFU in the same 24 bits. <https://antirez.com/news/109>
15. <a id="cite-redis-lru"></a>Redis documentation. "Key eviction." Sampled LRU, `maxmemory-samples` (default 5), eviction pool of 16 since Redis 3.0. <https://redis.io/docs/latest/develop/reference/eviction/>
16. <a id="cite-pg-buffer"></a>PostgreSQL source, `src/backend/storage/buffer/README` and `buf_internals.h`. Clock-sweep, `BM_MAX_USAGE_COUNT = 5`, ring buffer for sequential scans / `VACUUM`. Greg Smith, "Inside the PostgreSQL Shared Buffer Cache" (2008) is a readable walkthrough.
17. <a id="cite-linux"></a>Gorman, Mel. *Understanding the Linux Virtual Memory Manager*. "Page Frame Reclamation" (2004). <https://www.kernel.org/doc/gorman/html/understand/understand013.html> — plus the kernel's active/inactive LRU lists (a 2Q/CLOCK hybrid).
18. <a id="cite-plru"></a>Wikipedia, "Pseudo-LRU"; Abel, Andreas, and Jan Reineke. "Reverse Engineering of Cache Replacement Policies in Intel Microprocessors and Their Evaluation." *ISPASS* (2014). Tree-PLRU: *n*−1 bits for *n* ways, used on the 486, PowerPC G4, and modern Intel L1/L2.
