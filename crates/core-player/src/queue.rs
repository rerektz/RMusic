//! Owned playback queue (Paket E).
//!
//! One owner, one source of truth for *transition decisions*: which entry plays
//! after the current one. The frontend keeps the track list + metadata, but no
//! longer decides next/prev itself — it asks the core via `queue_next` /
//! `queue_prev` and plays whatever id comes back.
//!
//! Entries use a stable occurrence id distinct from the track id so a duplicated
//! song stays two valid entries. The original order is kept forever so turning
//! shuffle off restores it without re-shuffling.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Single-source-of-truth repeat mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

/// A queue entry: stable occurrence `id` + backing `video_id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueEntry {
    pub id: u64,
    pub video_id: String,
}

/// Pure transition logic. No I/O, no tokio — unit-testable as a table.
#[derive(Debug, Clone)]
pub struct PlayQueue {
    /// Build order, the permanent source of truth ("shuffle off" = play this).
    order: Vec<u64>,
    /// Order actually scheduled: identical to `order` when shuffle is off,
    /// a stored permutation when on (never re-derived per request).
    play_order: Vec<u64>,
    entries: HashMap<u64, String>,
    repeat: RepeatMode,
    current: Option<u64>,
    next_id: u64,
}

impl PlayQueue {
    /// Build from track ids in user order. Duplicate ids become distinct entries.
    pub fn from_ids(video_ids: Vec<String>) -> Self {
        let mut q = Self {
            order: Vec::with_capacity(video_ids.len()),
            play_order: Vec::with_capacity(video_ids.len()),
            entries: HashMap::with_capacity(video_ids.len()),
            repeat: RepeatMode::Off,
            current: None,
            next_id: 1,
        };
        for v in video_ids {
            q.push(v);
        }
        q
    }

    pub fn push(&mut self, video_id: String) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.insert(id, video_id);
        self.order.push(id);
        self.play_order.push(id);
        id
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    pub fn current(&self) -> Option<u64> {
        self.current
    }

    pub fn set_current(&mut self, entry_id: u64) {
        self.current = Some(entry_id);
    }

    pub fn video_id(&self, entry_id: u64) -> Option<&str> {
        self.entries.get(&entry_id).map(String::as_str)
    }

    fn position_of(&self, entry_id: u64) -> Option<usize> {
        self.play_order.iter().position(|&e| e == entry_id)
    }

    /// Entry id matching the first occurrence of `video_id`, if any.
    pub fn entry_for_video(&self, video_id: &str) -> Option<u64> {
        self.entries
            .iter()
            .find(|(_, v)| v.as_str() == video_id)
            .map(|(&id, _)| id)
    }

    /// The entry scheduled to play after the one at `current_id`, honouring
    /// repeat + shuffle. `None` = end of queue with no wrap (caller stops).
    pub fn peek_next(&self, current_id: u64) -> Option<u64> {
        if self.repeat == RepeatMode::One {
            return Some(current_id);
        }
        let pos = self.position_of(current_id)?;
        if pos + 1 < self.play_order.len() {
            Some(self.play_order[pos + 1])
        } else if self.repeat == RepeatMode::All {
            self.play_order.first().copied()
        } else {
            None
        }
    }

    /// Entry scheduled before the one at `current_id` (wrap to last).
    pub fn peek_prev(&self, current_id: u64) -> Option<u64> {
        let pos = self.position_of(current_id)?;
        if pos > 0 {
            Some(self.play_order[pos - 1])
        } else {
            self.play_order.last().copied()
        }
    }

    /// Append a track. Returns the new entry id.
    pub fn add_to_end(&mut self, video_id: String) -> u64 {
        self.push(video_id)
    }

    /// Remove an entry. Returns the id of the entry that should become current
    /// (the next one after `removed`, or the previous one at the tail), or `None`
    /// when the queue is now empty. The caller keeps `self.current` in sync.
    pub fn remove_entry(&mut self, entry_id: u64) -> Option<u64> {
        let pos = self.position_of(entry_id)?;
        self.play_order.remove(pos);
        self.order.retain(|&e| e != entry_id);
        self.entries.remove(&entry_id);
        let was_current = self.current == Some(entry_id);
        if was_current {
            self.current = None;
            return self.play_order.get(pos).or_else(|| self.play_order.last()).copied();
        }
        // Entry ids above us shifted down one position.
        self.current = self.current.map(|c| {
            if self.position_of(c).is_some() {
                c
            } else {
                c
            }
        });
        None
    }

    /// Move the entry at `from` to `to` (positional, in scheduled order).
    /// Mirrors the frontend reorder semantic: the entry's logical position wins.
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from >= self.play_order.len() || to >= self.play_order.len() {
            return;
        }
        let e = self.play_order.remove(from);
        self.play_order.insert(to, e);
    }

    /// Schedule a shuffled order. `seed` makes it deterministic for tests.
    /// Off restores the original order verbatim (no re-shuffle).
    pub fn set_shuffle(&mut self, shuffle_on: bool, seed: u64) {
        if !shuffle_on {
            self.play_order = self.order.clone();
            return;
        }
        let mut idx: Vec<usize> = (0..self.order.len()).collect();
        let mut state = seed;
        for i in (1..idx.len()).rev() {
            // xorshift64 — deterministic, no dependency.
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let j = (state as usize) % (i + 1);
            idx.swap(i, j);
        }
        self.play_order = idx.into_iter().map(|i| self.order[i]).collect();
    }

    pub fn is_shuffled(&self) -> bool {
        self.play_order != self.order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q3() -> PlayQueue {
        PlayQueue::from_ids(vec!["a".into(), "b".into(), "c".into()])
    }

    #[test]
    fn duplicate_tracks_are_distinct_entries() {
        let mut q = PlayQueue::from_ids(vec!["x".into(), "x".into()]);
        // from_ids assigns ids 1,2 in order — first occurrence is a distinct slot.
        q.set_current(1);
        let next = q.peek_next(1).unwrap();
        assert_eq!(next, 2, "duplicate must advance to the second occurrence");
        assert_eq!(q.video_id(next), Some("x"));
        assert!(!q.is_empty());
        // Advancing again must *not* re-enter the first copy: second is the tail.
        assert_eq!(q.peek_next(next), None);
    }

    #[test]
    fn natural_next_stops_at_end_without_repeat() {
        let q = q3();
        let a = q.entry_for_video("a").unwrap();
        let b = q.entry_for_video("b").unwrap();
        let c = q.entry_for_video("c").unwrap();
        assert_eq!(q.peek_next(a), Some(b));
        assert_eq!(q.peek_next(b), Some(c));
        assert_eq!(q.peek_next(c), None, "off = clean end, no auto-wrap");
    }

    #[test]
    fn repeat_all_wraps_to_first() {
        let mut q = q3();
        q.set_repeat(RepeatMode::All);
        let c = q.entry_for_video("c").unwrap();
        let a = q.entry_for_video("a").unwrap();
        assert_eq!(q.peek_next(c), Some(a));
    }

    #[test]
    fn repeat_one_loops_current_entry() {
        let mut q = q3();
        q.set_repeat(RepeatMode::One);
        let b = q.entry_for_video("b").unwrap();
        assert_eq!(q.peek_next(b), Some(b));
    }

    #[test]
    fn previous_wraps_to_last() {
        let q = q3();
        let a = q.entry_for_video("a").unwrap();
        let c = q.entry_for_video("c").unwrap();
        assert_eq!(q.peek_prev(a), Some(c));
        assert_eq!(q.peek_prev(c), Some(q.entry_for_video("b").unwrap()));
    }

    #[test]
    fn shuffle_off_restores_original_without_reshuffle() {
        let q = q3();
        let order_before = q.play_order.clone();
        let mut q = q;
        q.set_shuffle(true, 42);
        assert!(q.is_shuffled());
        // Second toggle off must reproduce the exact build order (stable).
        q.set_shuffle(false, 99);
        assert_eq!(q.play_order, order_before);
        assert!(!q.is_shuffled());
    }

    #[test]
    fn shuffle_is_deterministic_for_seed() {
        let mut q1 = q3();
        let mut q2 = q3();
        q1.set_shuffle(true, 7);
        q2.set_shuffle(true, 7);
        assert_eq!(q1.play_order, q2.play_order);
        // The same seed must always reproduce the same order (stable across calls).
        q1.set_shuffle(true, 7);
        let mut again = q3();
        again.set_shuffle(true, 7);
        assert_eq!(q1.play_order, again.play_order);
        // Toggle off returns to build order, then a new seed re-shuffles from it.
        q2.set_shuffle(false, 0);
        assert_eq!(q2.play_order, q2.order.clone());
    }

    #[test]
    fn remove_current_adopts_next_entry() {
        let mut q = q3();
        let b = q.entry_for_video("b").unwrap();
        q.set_current(b);
        let adopted = q.remove_entry(b).unwrap();
        assert_eq!(q.video_id(adopted), Some("c"));
        assert_eq!(q.len(), 2);
    }

    #[test]
    fn remove_tail_adopts_previous_entry() {
        let mut q = q3();
        let c = q.entry_for_video("c").unwrap();
        q.set_current(c);
        let adopted = q.remove_entry(c).unwrap();
        assert_eq!(q.video_id(adopted), Some("b"));
    }

    #[test]
    fn reorder_moves_entry_and_keeps_next_consistent() {
        let mut q = q3();
        // [a, b, c] -> move a to position 2 => [b, c, a]
        q.reorder(0, 2);
        let b = q.entry_for_video("b").unwrap();
        let c = q.entry_for_video("c").unwrap();
        let a = q.entry_for_video("a").unwrap();
        assert_eq!(q.peek_next(b), Some(c));
        assert_eq!(q.peek_next(c), Some(a));
        assert_eq!(q.peek_next(a), None);
    }
}
