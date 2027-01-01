//! What happened while something grew or was hung, to find out why it is not as expected.

use std::fmt;

/// The tries that did not fit, by what was in the way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Misses {
    /// The pieces that it would be attached to. For a piece that joins, this usually means that a
    /// socket looks the wrong way, or is inside a solid or clearance.
    pub own: usize,
    /// Other pieces.
    pub others: usize,
    /// It would be where the field of `within` is 0.
    pub outside: usize,
}

/// What happened at the sockets of one rule.
///
/// Without pieces that were taken back, `places` is the sum of `joined`, `skipped`, `empty` and,
/// if it stopped at the most pieces, those that were not tried.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleReport {
    /// The name of the sockets.
    pub from: String,
    /// The places where something could join.
    pub places: usize,
    /// The places that the chance left out.
    pub skipped: usize,
    /// The places where nothing fitted.
    pub empty: usize,
    /// The pieces that joined, and are still there.
    pub joined: usize,
    /// The pieces that were taken back at a dead end.
    pub taken_back: usize,
    /// Every turn of every choice is a try, so there can be several at one place.
    pub misses: Misses,
}

/// Why a structure stopped growing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// Every place was tried.
    Finished,
    /// There were places left after the last generation.
    Generations,
    /// There were places left when it had the most pieces.
    Most,
}

/// What happened while a structure grew. As text, it is a summary to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrowthReport {
    /// In the order of the rules.
    pub rules: Vec<RuleReport>,
    pub stopped: Stopped,
}

/// What happened while lines were hung. As text, it is a summary to read.
///
/// Each pair of places is counted once: as a line, a miss, or one of `apart`, `distance` and
/// `taken`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HangingReport {
    /// The places where a line could be attached.
    pub places: usize,
    /// The places that the chance left out. They are in no pair.
    pub skipped: usize,
    /// The pairs on one piece, or on pieces that are not to be joined.
    pub apart: usize,
    /// The other pairs that are too close or too far away.
    pub distance: usize,
    /// The other pairs where a place had a line already, or a piece had the most.
    pub taken: usize,
    pub misses: Misses,
    pub lines: usize,
}

impl fmt::Display for GrowthReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for RuleReport { from, places, skipped, empty, joined, taken_back, misses } in &self.rules {
            if *places == 0 {
                writeln!(f, "{from}: no places, because no piece that could grow has a socket with this name")?;
                continue;
            }
            write!(f, "{from}: {places} places, {joined} with a piece, {skipped} left out by the chance, {empty} where nothing fits")?;
            if *taken_back > 0 {
                write!(f, ", and {taken_back} pieces taken back")?;
            }
            let Misses { own, others, outside } = misses;
            if own + others + outside > 0 {
                write!(f, ". Of the tries that did not fit, {own} overlap the piece they join, {others} overlap others, and {outside} are not within")?;
            }
            if *own > 0 && *joined == 0 {
                write!(f, ". A socket probably looks the wrong way, or is inside a solid or clearance")?;
            }
            writeln!(f)?;
        }
        f.write_str(match self.stopped {
            Stopped::Finished => "It stopped because every place was tried",
            Stopped::Generations => "It stopped after the last generation, with places left",
            Stopped::Most => "It stopped at the most pieces, with places left",
        })
    }
}

impl fmt::Display for HangingReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { places, skipped, apart, distance, taken, misses: Misses { own, others, outside }, lines } = self;
        write!(
            f,
            "{lines} lines between {places} places, with {skipped} left out by the chance. Of the other pairs of places, \
             {apart} are on pieces not to be joined, {distance} are too close or too far away, {taken} were full, \
             {own} would go through their own pieces, {others} through others, and {outside} are not within"
        )
    }
}
