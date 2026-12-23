//! Piece generation: MINSTD numbers, Fisher-Yates shuffles, bag order Z L O S I J T.
use std::collections::VecDeque;

const M: u64 = 2_147_483_647;

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let t = seed % M;
        Rng(if t == 0 { M - 1 } else { t })
    }
    pub fn next(&mut self) -> u64 {
        self.0 = 16807 * self.0 % M;
        self.0
    }
    pub fn float(&mut self) -> f64 { (self.next() - 1) as f64 / (M - 1) as f64 }
    fn below(&mut self, n: usize) -> usize { (self.float() * n as f64) as usize }
    fn shuffle(&mut self, a: &mut [usize]) {
        for i in (1..a.len()).rev() {
            let r = self.below(i + 1);
            a.swap(i, r);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bag { Seven, Fourteen, Classic, Pairs, Mayhem }

pub struct Queue { bag: Bag, rng: Rng, items: VecDeque<usize>, last: Option<usize> }

impl Queue {
    pub fn new(bag: Bag, seed: u64, no_szo: bool) -> Self {
        let mut q = Queue { bag, rng: Rng::new(seed), items: VecDeque::new(), last: None };
        q.fill();
        // Z, O and S are 0, 2 and 3.
        while no_szo && matches!(q.items[0], 0 | 2 | 3) { q.pop(); }
        q
    }
    pub fn pop(&mut self) -> usize {
        let k = self.items.pop_front().unwrap();
        self.fill();
        k
    }
    pub fn peek(&self, n: usize) -> impl Iterator<Item = usize> + '_ { self.items.iter().take(n).copied() }

    fn fill(&mut self) {
        while self.items.len() < 14 {
            match self.bag {
                Bag::Seven => {
                    let mut b = [0, 1, 2, 3, 4, 5, 6];
                    self.rng.shuffle(&mut b);
                    self.items.extend(b);
                }
                Bag::Fourteen => {
                    let mut b = [0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3, 4, 5, 6];
                    self.rng.shuffle(&mut b);
                    self.items.extend(b);
                }
                Bag::Classic => {
                    let mut i = self.rng.below(8);
                    if i == 7 || Some(i) == self.last { i = self.rng.below(7); }
                    self.last = Some(i);
                    self.items.push_back(i);
                }
                Bag::Pairs => {
                    let mut s = [0, 1, 2, 3, 4, 5, 6];
                    self.rng.shuffle(&mut s);
                    let mut p = [s[0], s[0], s[0], s[1], s[1], s[1]];
                    self.rng.shuffle(&mut p);
                    self.items.extend(p);
                }
                Bag::Mayhem => {
                    let i = self.rng.below(7);
                    self.items.push_back(i);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_published_minstd_check_value() {
        let mut r = Rng::new(1);
        let mut v = 0;
        for _ in 0..10_000 { v = r.next(); }
        assert_eq!(v, 1_043_618_065);
    }

    #[test]
    fn every_seven_pieces_are_a_full_set() {
        for seed in 0..200 {
            let mut q = Queue::new(Bag::Seven, seed, false);
            for _ in 0..20 {
                let mut b: Vec<usize> = (0..7).map(|_| q.pop()).collect();
                b.sort();
                assert_eq!(b, [0, 1, 2, 3, 4, 5, 6]);
            }
        }
    }

    #[test]
    fn stride_never_opens_with_s_z_or_o() {
        for seed in 0..500 { assert!(![0, 2, 3].contains(&Queue::new(Bag::Seven, seed, true).pop())); }
    }
}
