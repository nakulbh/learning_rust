//! Short notes from the class's bonus list.
//!
//! Each note is a custody question. This module does not explain how to move
//! funds through any of these systems.

/// Bonus topics from the class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BonusTopic {
    /// A token that tries to hold a peg.
    Stablecoin,
    /// A pool that makes the public link between deposit and withdraw harder.
    Mixer,
    /// A lock on one chain and a representation on another.
    Bridge,
}

/// One sentence on where the key problem sits.
#[must_use]
pub const fn custody_note(topic: BonusTopic) -> &'static str {
    match topic {
        BonusTopic::Stablecoin => {
            "A stablecoin is a token plus a peg. The keys that can mint it are a treasury problem."
        }
        BonusTopic::Mixer => {
            "A mixer hides the easy public link between a deposit and a withdrawal. The secret that can spend the withdrawal is still a key you have to keep."
        }
        BonusTopic::Bridge => {
            "A bridge locks an asset on one chain and represents it on another. Who can unlock it is the custody question."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BonusTopic, custody_note};

    #[test]
    fn task_10_bonus_each_topic_is_a_custody_question() {
        assert!(custody_note(BonusTopic::Stablecoin).contains("mint"));
        assert!(custody_note(BonusTopic::Mixer).contains("key"));
        assert!(custody_note(BonusTopic::Bridge).contains("unlock"));
    }
}
