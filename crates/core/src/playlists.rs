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

/// A playlist or folder in the sidebar's tree. Siblings are listed in their order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaylistNode {
    pub id: i64,
    /// The folder it is in, or `None` at the top level.
    pub parent: Option<i64>,
    pub folder: bool,
}

/// Where a playlist or folder goes in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodePlace {
    /// One place up among the items in its folder, staying put at the top.
    Up,
    Down,
    /// In front of this item, in its folder.
    Before(i64),
    After(i64),
    /// At the end of this folder, or of the top level.
    Into(Option<i64>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeMoveError {
    /// The item, the item it goes beside or the folder it goes into is not there.
    Missing,
    /// It goes into something that is not a folder.
    NotAFolder,
    /// A folder can't go inside itself or a folder within it.
    IntoItself,
}

impl fmt::Display for NodeMoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Missing => "That playlist or folder is no longer there.",
            Self::NotAFolder => "Playlists can only go into a folder.",
            Self::IntoItself => "A folder can't go inside itself.",
        })
    }
}

impl std::error::Error for NodeMoveError {}

/// Whether `id` is `ancestor` or sits somewhere inside it.
fn is_within(nodes: &[PlaylistNode], id: i64, ancestor: i64) -> bool {
    let mut at = Some(id);
    // A tree that loops would never end, so stop after as many steps as there are items.
    for _ in 0..=nodes.len() {
        match at {
            Some(current) if current == ancestor => return true,
            Some(current) => {
                at = nodes
                    .iter()
                    .find(|n| n.id == current)
                    .and_then(|n| n.parent)
            }
            None => return false,
        }
    }
    false
}

/// The tree after moving one item. Siblings come out in their new order, so a position is the
/// place among the items with the same parent.
pub fn move_node(
    nodes: &[PlaylistNode],
    id: i64,
    to: NodePlace,
) -> Result<Vec<PlaylistNode>, NodeMoveError> {
    let at = nodes
        .iter()
        .position(|n| n.id == id)
        .ok_or(NodeMoveError::Missing)?;
    let moving = nodes[at];
    let mut next = nodes.to_vec();
    match to {
        NodePlace::Up | NodePlace::Down => {
            let siblings: Vec<usize> = (0..next.len())
                .filter(|&i| next[i].parent == moving.parent)
                .collect();
            let place = siblings.iter().position(|&i| i == at).unwrap_or(0);
            let other = match to {
                NodePlace::Up => place.checked_sub(1),
                _ => Some(place + 1).filter(|&p| p < siblings.len()),
            };
            if let Some(other) = other {
                next.swap(at, siblings[other]);
            }
            return Ok(next);
        }
        NodePlace::Into(Some(folder)) => {
            let target = nodes
                .iter()
                .find(|n| n.id == folder)
                .ok_or(NodeMoveError::Missing)?;
            if !target.folder {
                return Err(NodeMoveError::NotAFolder);
            }
            if is_within(nodes, folder, id) {
                return Err(NodeMoveError::IntoItself);
            }
            next.remove(at);
            next.push(PlaylistNode {
                parent: Some(folder),
                ..moving
            });
        }
        NodePlace::Into(None) => {
            next.remove(at);
            next.push(PlaylistNode {
                parent: None,
                ..moving
            });
        }
        NodePlace::Before(beside) | NodePlace::After(beside) => {
            let target = *nodes
                .iter()
                .find(|n| n.id == beside)
                .ok_or(NodeMoveError::Missing)?;
            if beside == id {
                return Ok(next);
            }
            if target
                .parent
                .is_some_and(|parent| is_within(nodes, parent, id))
            {
                return Err(NodeMoveError::IntoItself);
            }
            next.remove(at);
            let place = next
                .iter()
                .position(|n| n.id == beside)
                .unwrap_or(next.len());
            let place = if matches!(to, NodePlace::After(_)) {
                place + 1
            } else {
                place
            };
            next.insert(
                place,
                PlaylistNode {
                    parent: target.parent,
                    ..moving
                },
            );
        }
    }
    Ok(next)
}

/// The tree once a folder is gone: what it held takes its place, in the same order.
pub fn remove_folder(nodes: &[PlaylistNode], folder: i64) -> Vec<PlaylistNode> {
    let Some(at) = nodes.iter().position(|n| n.id == folder) else {
        return nodes.to_vec();
    };
    let parent = nodes[at].parent;
    let (held, mut rest): (Vec<PlaylistNode>, Vec<PlaylistNode>) = nodes
        .iter()
        .filter(|n| n.id != folder)
        .partition(|n| n.parent == Some(folder));
    let place = rest
        .iter()
        .position(|n| nodes.iter().position(|m| m.id == n.id) > Some(at))
        .unwrap_or(rest.len());
    rest.splice(
        place..place,
        held.into_iter().map(|n| PlaylistNode { parent, ..n }),
    );
    rest
}

/// The sidebar's order: each folder followed by what it holds, with how deep each item sits.
pub fn tree_order(nodes: &[PlaylistNode]) -> Vec<(i64, u32)> {
    fn visit(
        nodes: &[PlaylistNode],
        parent: Option<i64>,
        depth: u32,
        seen: &mut HashSet<i64>,
        out: &mut Vec<(i64, u32)>,
    ) {
        for node in nodes.iter().filter(|n| n.parent == parent) {
            // A folder already listed means the tree loops, which the moves never allow.
            if !seen.insert(node.id) {
                continue;
            }
            out.push((node.id, depth));
            if node.folder {
                visit(nodes, Some(node.id), depth + 1, seen, out);
            }
        }
    }
    let mut seen = HashSet::with_capacity(nodes.len());
    let mut out = Vec::with_capacity(nodes.len());
    visit(nodes, None, 0, &mut seen, &mut out);
    // An item whose folder is gone still shows, at the top level.
    for node in nodes {
        if seen.insert(node.id) {
            out.push((node.id, 0));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    fn node(id: i64, parent: Option<i64>, folder: bool) -> PlaylistNode {
        PlaylistNode { id, parent, folder }
    }

    /// 1 (folder: 2, 3 (folder: 4)), 5
    fn tree() -> Vec<PlaylistNode> {
        vec![
            node(1, None, true),
            node(2, Some(1), false),
            node(3, Some(1), true),
            node(4, Some(3), false),
            node(5, None, false),
        ]
    }

    fn shape(nodes: &[PlaylistNode]) -> Vec<(i64, Option<i64>)> {
        nodes.iter().map(|n| (n.id, n.parent)).collect()
    }

    #[test]
    fn the_tree_lists_each_folder_before_what_it_holds() {
        assert_eq!(
            tree_order(&tree()),
            [(1, 0), (2, 1), (3, 1), (4, 2), (5, 0)]
        );
        let orphan = [node(7, Some(99), false), node(5, None, false)];
        assert_eq!(tree_order(&orphan), [(5, 0), (7, 0)]);
    }

    #[test]
    fn up_and_down_stay_inside_the_folder() {
        let moved = move_node(&tree(), 3, NodePlace::Up).unwrap();
        assert_eq!(tree_order(&moved), [(1, 0), (3, 1), (4, 2), (2, 1), (5, 0)]);
        assert_eq!(move_node(&tree(), 2, NodePlace::Up).unwrap(), tree());
        assert_eq!(move_node(&tree(), 3, NodePlace::Down).unwrap(), tree());
        let moved = move_node(&tree(), 5, NodePlace::Up).unwrap();
        assert_eq!(tree_order(&moved), [(5, 0), (1, 0), (2, 1), (3, 1), (4, 2)]);
    }

    #[test]
    fn an_item_goes_beside_another_and_takes_its_folder() {
        let moved = move_node(&tree(), 5, NodePlace::Before(4)).unwrap();
        assert_eq!(tree_order(&moved), [(1, 0), (2, 1), (3, 1), (5, 2), (4, 2)]);
        let moved = move_node(&tree(), 2, NodePlace::After(5)).unwrap();
        assert_eq!(tree_order(&moved), [(1, 0), (3, 1), (4, 2), (5, 0), (2, 0)]);
        assert_eq!(move_node(&tree(), 2, NodePlace::Before(2)).unwrap(), tree());
    }

    #[test]
    fn an_item_goes_to_the_end_of_a_folder() {
        let moved = move_node(&tree(), 5, NodePlace::Into(Some(1))).unwrap();
        assert_eq!(tree_order(&moved), [(1, 0), (2, 1), (3, 1), (4, 2), (5, 1)]);
        let moved = move_node(&tree(), 4, NodePlace::Into(None)).unwrap();
        assert_eq!(shape(&moved).last(), Some(&(4, None)));
    }

    #[test]
    fn a_folder_never_goes_inside_itself() {
        assert_eq!(
            move_node(&tree(), 1, NodePlace::Into(Some(3))),
            Err(NodeMoveError::IntoItself)
        );
        assert_eq!(
            move_node(&tree(), 1, NodePlace::Into(Some(1))),
            Err(NodeMoveError::IntoItself)
        );
        assert_eq!(
            move_node(&tree(), 1, NodePlace::Before(4)),
            Err(NodeMoveError::IntoItself)
        );
        assert_eq!(
            move_node(&tree(), 5, NodePlace::Into(Some(2))),
            Err(NodeMoveError::NotAFolder)
        );
        assert_eq!(
            move_node(&tree(), 9, NodePlace::Up),
            Err(NodeMoveError::Missing)
        );
        let moved = move_node(&tree(), 3, NodePlace::Before(1)).unwrap();
        assert_eq!(tree_order(&moved), [(3, 0), (4, 1), (1, 0), (2, 1), (5, 0)]);
    }

    #[test]
    fn a_removed_folder_leaves_what_it_held_in_its_place() {
        let left = remove_folder(&tree(), 3);
        assert_eq!(
            shape(&left),
            [(1, None), (2, Some(1)), (4, Some(1)), (5, None)]
        );
        let left = remove_folder(&tree(), 1);
        assert_eq!(tree_order(&left), [(2, 0), (3, 0), (4, 1), (5, 0)]);
    }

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
