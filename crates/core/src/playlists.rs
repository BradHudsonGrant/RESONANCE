use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistNameError {
    Empty,
    ControlCharacter,
}

impl fmt::Display for PlaylistNameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("Playlist name cannot be empty."),
            Self::ControlCharacter => {
                f.write_str("Playlist name cannot contain line breaks or control characters.")
            }
        }
    }
}

impl std::error::Error for PlaylistNameError {}

/// Validates and trims a user-supplied playlist name.
pub fn normalise_playlist_name(raw: &str) -> Result<String, PlaylistNameError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PlaylistNameError::Empty);
    }
    if trimmed.chars().any(char::is_control) {
        return Err(PlaylistNameError::ControlCharacter);
    }
    Ok(trimmed.to_owned())
}

/// `base`, or `base 2`, `base 3` and on, whichever `taken` does not hold yet.
pub fn free_playlist_name<E>(
    base: &str,
    mut taken: impl FnMut(&str) -> Result<bool, E>,
) -> Result<String, E> {
    let base = normalise_playlist_name(base).unwrap_or_else(|_| "Playlist".to_owned());
    let mut name = base.clone();
    let mut number = 2;
    while taken(&name)? {
        name = format!("{base} {number}");
        number += 1;
    }
    Ok(name)
}

/// Where tracks go when the user moves them inside a playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistMove {
    Up,
    Down,
    ToTop,
    ToBottom,
    /// In front of this track.
    Before(i64),
}

/// The playlist's tracks after moving some of them. The moved tracks keep the order they had among
/// themselves, whatever order they were picked in.
pub fn move_tracks(order: &[i64], moving: &[i64], to: PlaylistMove) -> Vec<i64> {
    let picked: HashSet<i64> = moving.iter().copied().collect();
    let mut next = order.to_vec();
    let place = match to {
        PlaylistMove::Up => {
            for at in 1..next.len() {
                if picked.contains(&next[at]) && !picked.contains(&next[at - 1]) {
                    next.swap(at, at - 1);
                }
            }
            return next;
        }
        PlaylistMove::Down => {
            for at in (1..next.len()).rev() {
                if picked.contains(&next[at - 1]) && !picked.contains(&next[at]) {
                    next.swap(at, at - 1);
                }
            }
            return next;
        }
        PlaylistMove::ToTop => 0,
        PlaylistMove::ToBottom => order.len(),
        PlaylistMove::Before(track_id) => match order.iter().position(|id| *id == track_id) {
            Some(at) => at,
            None => return next,
        },
    };
    let (moved, rest): (Vec<i64>, Vec<i64>) = order.iter().partition(|id| picked.contains(id));
    let ahead = order[..place]
        .iter()
        .filter(|id| !picked.contains(id))
        .count();
    next = rest;
    next.splice(ahead..ahead, moved);
    next
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    #[test]
    fn normalises_trimmed_names_and_rejects_blank_or_control_input() {
        assert_eq!(
            normalise_playlist_name("  Warm Up \t ").as_deref(),
            Ok("Warm Up")
        );
        assert_eq!(
            normalise_playlist_name("Café Terrace").as_deref(),
            Ok("Café Terrace")
        );
        assert_eq!(
            normalise_playlist_name("   \t "),
            Err(PlaylistNameError::Empty)
        );
        assert_eq!(
            normalise_playlist_name("Warm\nUp"),
            Err(PlaylistNameError::ControlCharacter)
        );
    }

    #[test]
    fn a_taken_name_gets_the_first_free_number() {
        let held = ["Warm up", "Warm up 2"];
        let free = |base| {
            free_playlist_name(base, |name| Ok::<_, Infallible>(held.contains(&name))).unwrap()
        };
        assert_eq!(free("Warm up"), "Warm up 3");
        assert_eq!(free(" Peak "), "Peak");
        assert_eq!(free(""), "Playlist");
    }

    #[test]
    fn up_and_down_move_each_track_one_place_and_stop_at_the_ends() {
        let order = [1, 2, 3, 4, 5];
        assert_eq!(move_tracks(&order, &[3], PlaylistMove::Up), [1, 3, 2, 4, 5]);
        assert_eq!(
            move_tracks(&order, &[5, 3], PlaylistMove::Up),
            [1, 3, 2, 5, 4]
        );
        assert_eq!(move_tracks(&order, &[1, 2], PlaylistMove::Up), order);
        assert_eq!(
            move_tracks(&order, &[1, 3], PlaylistMove::Up),
            [1, 3, 2, 4, 5]
        );
        assert_eq!(
            move_tracks(&order, &[2, 3], PlaylistMove::Down),
            [1, 4, 2, 3, 5]
        );
        assert_eq!(move_tracks(&order, &[4, 5], PlaylistMove::Down), order);
    }

    #[test]
    fn tracks_go_to_a_place_together_in_the_order_they_had() {
        let order = [1, 2, 3, 4, 5];
        assert_eq!(
            move_tracks(&order, &[4, 2], PlaylistMove::ToTop),
            [2, 4, 1, 3, 5]
        );
        assert_eq!(
            move_tracks(&order, &[4, 2], PlaylistMove::ToBottom),
            [1, 3, 5, 2, 4]
        );
        assert_eq!(
            move_tracks(&order, &[1, 5], PlaylistMove::Before(3)),
            [2, 1, 5, 3, 4]
        );
        assert_eq!(move_tracks(&order, &[2, 3], PlaylistMove::Before(3)), order);
        assert_eq!(move_tracks(&order, &[2], PlaylistMove::Before(9)), order);
        assert_eq!(move_tracks(&order, &[9], PlaylistMove::ToTop), order);
    }
}
