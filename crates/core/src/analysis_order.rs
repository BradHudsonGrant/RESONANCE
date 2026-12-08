//! Which track an analysis job takes next. At about 15 s a track a large library takes days, so
//! the tracks the user is looking at go first.

use std::collections::HashMap;

/// What the user is looking at. The job reads it before each track, so a change takes effect as
/// soon as the track it is on is done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnalysisFocus {
    pub selected: Option<i64>,
    /// The tracks of the open playlist, in its order.
    pub playlist: Vec<i64>,
    /// The tracks the table shows, from the top.
    pub in_view: Vec<i64>,
}

/// The tracks a job has left.
#[derive(Debug)]
pub struct AnalysisQueue {
    /// Places in the list the queue was made from, newest track first.
    order: Vec<usize>,
    places: HashMap<i64, usize>,
    taken: Vec<bool>,
    /// Everything in `order` before this has been taken.
    next: usize,
}

impl AnalysisQueue {
    /// A queue over tracks given as their ID and when they were added, each once.
    pub fn new(tracks: &[(i64, i64)]) -> Self {
        let mut order: Vec<usize> = (0..tracks.len()).collect();
        // Tracks added by one scan keep the order they came in.
        order.sort_by_key(|place| std::cmp::Reverse(tracks[*place].1));
        Self {
            order,
            places: tracks
                .iter()
                .enumerate()
                .map(|(place, (track_id, _))| (*track_id, place))
                .collect(),
            taken: vec![false; tracks.len()],
            next: 0,
        }
    }

    /// Takes the next track and returns its place in the list the queue was made from: the
    /// selected track, then the open playlist, then the tracks in view, then the rest with the
    /// oldest last.
    pub fn take(&mut self, focus: &AnalysisFocus) -> Option<usize> {
        let place = focus
            .selected
            .iter()
            .chain(&focus.playlist)
            .chain(&focus.in_view)
            .filter_map(|track_id| self.places.get(track_id).copied())
            .find(|place| !self.taken[*place])
            .or_else(|| {
                while self.taken[*self.order.get(self.next)?] {
                    self.next += 1;
                }
                self.order.get(self.next).copied()
            })?;
        self.taken[place] = true;
        Some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tracks 1 to 6. 1 to 3 came in one scan, 4 to 6 in a later one.
    const TRACKS: [(i64, i64); 6] = [(1, 10), (2, 10), (3, 10), (4, 20), (5, 20), (6, 20)];

    fn rest(queue: &mut AnalysisQueue, focus: &AnalysisFocus) -> Vec<i64> {
        std::iter::from_fn(|| queue.take(focus))
            .map(|place| TRACKS[place].0)
            .collect()
    }

    #[test]
    fn with_nothing_in_focus_the_newest_tracks_go_first() {
        let mut queue = AnalysisQueue::new(&TRACKS);
        assert_eq!(
            rest(&mut queue, &AnalysisFocus::default()),
            [4, 5, 6, 1, 2, 3]
        );
        assert_eq!(queue.take(&AnalysisFocus::default()), None);
    }

    #[test]
    fn the_selected_track_then_the_playlist_then_the_view_go_before_the_rest() {
        let focus = AnalysisFocus {
            selected: Some(2),
            playlist: vec![3, 2, 1],
            in_view: vec![1, 6],
        };
        assert_eq!(
            rest(&mut AnalysisQueue::new(&TRACKS), &focus),
            [2, 3, 1, 6, 4, 5]
        );
    }

    #[test]
    fn a_track_selected_part_way_goes_next_and_only_once() {
        let mut queue = AnalysisQueue::new(&TRACKS);
        let mut focus = AnalysisFocus::default();
        assert_eq!(queue.take(&focus), Some(3));
        focus.selected = Some(1);
        assert_eq!(rest(&mut queue, &focus), [1, 5, 6, 2, 3]);
    }

    #[test]
    fn a_focus_on_tracks_the_job_does_not_cover_changes_nothing() {
        let focus = AnalysisFocus {
            selected: Some(99),
            playlist: vec![98],
            in_view: vec![97],
        };
        assert_eq!(
            rest(&mut AnalysisQueue::new(&TRACKS), &focus),
            [4, 5, 6, 1, 2, 3]
        );
        assert_eq!(AnalysisQueue::new(&[]).take(&focus), None);
    }
}
