//! Kerning across the weights. The Regular sets a pair; the other weights follow it, and any of
//! them can be set by hand.

use crate::family::{position, WEIGHTS};
use crate::names;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Where the Regular is among the eight weights.
pub const REGULAR: usize = 2;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kerning {
    /// Two letters and the units between them, in the Regular. A pair of plain letters also goes for their accents.
    pub regular: BTreeMap<String, f64>,
    /// Weights set by hand, for each pair; the Regular's place stays empty.
    pub by_hand: BTreeMap<String, [Option<f64>; 8]>,
    /// Whether other weights take more or less than the Regular, or just the same.
    pub progressive: bool,
    /// The share of the Regular's value at each end.
    pub thin: f64,
    pub heavy: f64,
    /// Pairs that weren’t set by hand are kerned too, by how their letters look, this strongly.
    pub auto: bool,
    pub strength: f64,
}

/// Of eight open families, most keep one value for all weights. The two that scale it, Inter and Source Sans, average this.
pub const THIN: f64 = 0.94;
pub const HEAVY: f64 = 1.15;

impl Default for Kerning {
    fn default() -> Self { Kerning { regular: BTreeMap::new(), by_hand: BTreeMap::new(), progressive: true, thin: THIN, heavy: HEAVY, auto: false, strength: 1.0 } }
}

pub fn pair(l: char, r: char) -> String { [l, r].iter().collect() }

pub fn letters(pair: &str) -> Option<(char, char)> { let mut c = pair.chars(); Some((c.next()?, c.next()?)) }

/// The place among the eight that is nearest to a weight.
pub fn stop(weight: f64) -> usize { (((weight - 200.0) / 100.0).round().max(0.0) as usize).min(7) }

impl Kerning {
    pub fn is_empty(&self) -> bool { self.regular.is_empty() && self.by_hand.is_empty() }

    pub fn pairs(&self) -> BTreeSet<&String> { self.regular.keys().chain(self.by_hand.keys()).collect() }

    /// The entry that decides for two letters: their own, or the one of the plain letters.
    pub fn find(&self, l: char, r: char) -> Option<String> {
        if self.is_empty() { return None; }
        let (bl, br) = (names::last(l), names::first(r));
        [(l, r), (l, br), (bl, r), (bl, br)].into_iter().map(|(a, b)| pair(a, b)).find(|k| self.regular.contains_key(k) || self.by_hand.contains_key(k))
    }

    /// An entry's value at one of the eight weights.
    pub fn value(&self, key: &str, stop: usize) -> f64 {
        if let Some(v) = self.by_hand.get(key).and_then(|h| h[stop]).filter(|_| stop != REGULAR) { return v; }
        let base = self.regular.get(key).copied().unwrap_or(0.0);
        (base * self.share(WEIGHTS[stop].1 as f64)).round()
    }

    pub fn is_by_hand(&self, key: &str, stop: usize) -> bool { stop != REGULAR && self.by_hand.get(key).is_some_and(|h| h[stop].is_some()) }

    /// What part of the Regular's value a weight takes.
    pub fn share(&self, weight: f64) -> f64 {
        if !self.progressive { return 1.0; }
        let p = position(weight);
        if p < 0.0 { 1.0 + (self.thin - 1.0) * -p } else { 1.0 + (self.heavy - 1.0) * p }
    }

    /// The units between two letters at any weight. Between two of the eight, a mix of both.
    pub fn at(&self, l: char, r: char, weight: f64) -> f64 {
        let Some(key) = self.find(l, r) else { return 0.0 };
        let w = (weight.clamp(200.0, 900.0) - 200.0) / 100.0;
        let i = (w as usize).min(6);
        let (a, b) = (self.value(&key, i), self.value(&key, i + 1));
        a + (b - a) * (w - i as f64)
    }

    /// Which entry a change to these letters belongs to: the plain letters', unless only this pair is meant or it already has its own.
    pub fn target(&self, l: char, r: char, only: bool) -> String {
        if only { return pair(l, r); }
        self.find(l, r).unwrap_or_else(|| pair(names::last(l), names::first(r)))
    }

    pub fn set(&mut self, key: &str, stop: usize, v: f64) {
        let v = v.round().clamp(-500.0, 500.0);
        let Some((l, r)) = letters(key) else { return };
        // An entry of its own starts from what the pair had.
        if !self.regular.contains_key(key) && !self.by_hand.contains_key(key) {
            if let Some(from) = self.find(l, r) {
                if let Some(v) = self.regular.get(&from).copied() { self.regular.insert(key.into(), v); }
                if let Some(h) = self.by_hand.get(&from).copied() { self.by_hand.insert(key.into(), h); }
            }
        }
        if stop == REGULAR { self.regular.insert(key.into(), v); } else { self.by_hand.entry(key.into()).or_default()[stop] = Some(v); }
        self.tidy(key);
    }

    /// Lets a weight follow the Regular again; every weight when none is given.
    pub fn follow(&mut self, key: &str, stop: Option<usize>) {
        match stop { Some(s) => { if let Some(h) = self.by_hand.get_mut(key) { h[s] = None; } } None => { self.by_hand.remove(key); } }
        self.tidy(key);
    }

    pub fn remove(&mut self, key: &str) { self.regular.remove(key); self.by_hand.remove(key); }

    /// Zero needs saying only where weights differ from it, or where the plain letters say something else.
    fn tidy(&mut self, key: &str) {
        if self.by_hand.get(key).is_some_and(|h| h.iter().all(Option::is_none)) { self.by_hand.remove(key); }
        // Set to nothing by hand, a pair would otherwise get a suggestion again.
        if self.auto { return; }
        if self.regular.get(key) == Some(&0.0) && !self.by_hand.contains_key(key) {
            self.regular.remove(key);
            if let Some((l, r)) = letters(key) { if self.find(l, r).is_some() { self.regular.insert(key.into(), 0.0); } }
        }
    }
}

/// Files from before weights could differ have only the Regular's pairs.
pub fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Kerning, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either { Old(BTreeMap<String, f64>), New(Kerning) }
    Ok(match Either::deserialize(d)? {
        // Those pairs were made for every weight alike, so they stay so.
        Either::Old(regular) => Kerning { progressive: regular.is_empty(), regular, ..Default::default() },
        Either::New(k) => k,
    })
}
