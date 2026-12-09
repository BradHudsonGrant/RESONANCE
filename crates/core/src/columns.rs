//! Which columns the library table shows, in what order and width, whether long values wrap, and
//! how the table is sorted.
//!
//! The default table is the one a new DJ sees: artwork, title, artist, BPM, key, energy, time
//! and Ready.
//! Everything else is one step away in the column chooser and never shown until it is picked.

use std::fmt;

use crate::library::TagField;
use crate::library_mode::LibraryMode;
use crate::search::{SortDirection, TrackSortField};

/// The narrowest a column can be dragged.
pub const MIN_COLUMN_WIDTH_PX: u16 = 40;
/// The widest a column can be dragged.
pub const MAX_COLUMN_WIDTH_PX: u16 = 640;
/// A primary sort and one secondary sort. A third key changes nothing a DJ can see in a page.
pub const MAX_SORT_KEYS: usize = 2;

/// Where the chooser lists a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColumnGroup {
    Track,
    Release,
    Audio,
    File,
    Tags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LibraryColumn {
    Title,
    Artist,
    Bpm,
    Key,
    Time,
    /// The track's analysed energy, as a meter.
    Energy,
    /// How sure the analyser is of the beat grid, or that the user checked it.
    GridConfidence,
    /// What the track still needs, its one status.
    Ready,
    Composer,
    Remixer,
    Mix,
    Comment,
    Album,
    Genre,
    Label,
    CatNo,
    Year,
    Artwork,
    /// The track's waveform overview, drawn in its row.
    Waveform,
    Format,
    Bitrate,
    SampleRate,
    BitDepth,
    Channels,
    /// The most serious problem the quality check found.
    Quality,
    FileSize,
    Added,
    Modified,
    Path,
    Folder,
    /// Any tag the library reads that has no column of its own.
    Tag(TagField),
}

const FIXED: [LibraryColumn; 30] = [
    LibraryColumn::Title,
    LibraryColumn::Artist,
    LibraryColumn::Bpm,
    LibraryColumn::Key,
    LibraryColumn::Time,
    LibraryColumn::Energy,
    LibraryColumn::GridConfidence,
    LibraryColumn::Ready,
    LibraryColumn::Composer,
    LibraryColumn::Remixer,
    LibraryColumn::Mix,
    LibraryColumn::Comment,
    LibraryColumn::Album,
    LibraryColumn::Genre,
    LibraryColumn::Label,
    LibraryColumn::CatNo,
    LibraryColumn::Year,
    LibraryColumn::Artwork,
    LibraryColumn::Waveform,
    LibraryColumn::Format,
    LibraryColumn::Bitrate,
    LibraryColumn::SampleRate,
    LibraryColumn::BitDepth,
    LibraryColumn::Channels,
    LibraryColumn::Quality,
    LibraryColumn::FileSize,
    LibraryColumn::Added,
    LibraryColumn::Modified,
    LibraryColumn::Path,
    LibraryColumn::Folder,
];

/// The table a new library opens with. Energy and the grid's confidence come with Analyse mode.
pub const DEFAULT_COLUMNS: [LibraryColumn; 7] = [
    LibraryColumn::Artwork,
    LibraryColumn::Title,
    LibraryColumn::Artist,
    LibraryColumn::Bpm,
    LibraryColumn::Key,
    LibraryColumn::Time,
    LibraryColumn::Ready,
];

const TAG_PREFIX: &str = "tag:";

impl LibraryColumn {
    /// Every column with a place of its own, in chooser order.
    pub fn fixed() -> &'static [Self] {
        &FIXED
    }

    /// The column a tag shows in: its own if it has one, else a generic tag column.
    pub fn for_tag(field: TagField) -> Self {
        match field {
            TagField::Title => Self::Title,
            TagField::Artist => Self::Artist,
            TagField::Bpm => Self::Bpm,
            TagField::Key => Self::Key,
            TagField::Composer => Self::Composer,
            TagField::Remixer => Self::Remixer,
            TagField::Mix => Self::Mix,
            TagField::Comment => Self::Comment,
            TagField::Album => Self::Album,
            TagField::Genre => Self::Genre,
            TagField::Label => Self::Label,
            TagField::CatNo => Self::CatNo,
            TagField::Year => Self::Year,
            TagField::AlbumArtist | TagField::TrackNumber | TagField::Subgenre => Self::Tag(field),
        }
    }

    /// The stable name stored in the database and sent to the UI.
    pub fn id(self) -> String {
        match self {
            Self::Tag(field) => format!("{TAG_PREFIX}{}", field.name()),
            fixed => fixed.fixed_id().to_owned(),
        }
    }

    fn fixed_id(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Bpm => "bpm",
            Self::Key => "key",
            Self::Time => "time",
            Self::Energy => "energy",
            Self::GridConfidence => "grid_confidence",
            Self::Ready => "ready",
            Self::Composer => "composer",
            Self::Remixer => "remixer",
            Self::Mix => "mix",
            Self::Comment => "comment",
            Self::Album => "album",
            Self::Genre => "genre",
            Self::Label => "label",
            Self::CatNo => "catno",
            Self::Year => "year",
            Self::Artwork => "artwork",
            Self::Waveform => "waveform",
            Self::Format => "format",
            Self::Bitrate => "bitrate",
            Self::SampleRate => "sample_rate",
            Self::BitDepth => "bit_depth",
            Self::Channels => "channels",
            Self::Quality => "quality",
            Self::FileSize => "file_size",
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Path => "path",
            Self::Folder => "folder",
            Self::Tag(_) => TAG_PREFIX,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if let Some(name) = id.strip_prefix(TAG_PREFIX) {
            let field = TagField::from_name(name)?;
            return match Self::for_tag(field) {
                Self::Tag(field) => Some(Self::Tag(field)),
                _ => None,
            };
        }
        FIXED.into_iter().find(|column| column.fixed_id() == id)
    }

    pub fn label(self) -> String {
        match self {
            Self::Tag(field) => format!("Tag: {}", tag_label(field)),
            fixed => fixed.fixed_label().to_owned(),
        }
    }

    fn fixed_label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Bpm => "BPM",
            Self::Key => "Key",
            Self::Time => "Time",
            Self::Energy => "Energy",
            Self::GridConfidence => "Grid confidence",
            Self::Ready => "Ready",
            Self::Composer => "Composer",
            Self::Remixer => "Remixer",
            Self::Mix => "Mix",
            Self::Comment => "Comment",
            Self::Album => "Album",
            Self::Genre => "Genre",
            Self::Label => "Label",
            Self::CatNo => "Catalogue number",
            Self::Year => "Year",
            Self::Artwork => "Artwork",
            Self::Waveform => "Waveform",
            Self::Format => "Format",
            Self::Bitrate => "Bitrate",
            Self::SampleRate => "Sample rate",
            Self::BitDepth => "Bit depth",
            Self::Channels => "Channels",
            Self::Quality => "Quality",
            Self::FileSize => "File size",
            Self::Added => "Date added",
            Self::Modified => "Date modified",
            Self::Path => "Path",
            Self::Folder => "Folder",
            Self::Tag(_) => "Tag",
        }
    }

    pub fn group(self) -> ColumnGroup {
        match self {
            Self::Title
            | Self::Artist
            | Self::Bpm
            | Self::Key
            | Self::Time
            | Self::Energy
            | Self::GridConfidence
            | Self::Ready
            | Self::Composer
            | Self::Remixer
            | Self::Mix
            | Self::Comment => ColumnGroup::Track,
            Self::Album | Self::Genre | Self::Label | Self::CatNo | Self::Year | Self::Artwork => {
                ColumnGroup::Release
            }
            Self::Waveform
            | Self::Format
            | Self::Bitrate
            | Self::SampleRate
            | Self::BitDepth
            | Self::Channels
            | Self::Quality => ColumnGroup::Audio,
            Self::FileSize | Self::Added | Self::Modified | Self::Path | Self::Folder => {
                ColumnGroup::File
            }
            Self::Tag(_) => ColumnGroup::Tags,
        }
    }

    /// Title and artist share the room the other columns leave until the user drags them.
    pub fn default_width(self) -> Option<u16> {
        match self {
            Self::Title | Self::Artist => None,
            Self::Bpm => Some(58),
            Self::Key => Some(52),
            Self::Time => Some(56),
            Self::Energy => Some(54),
            Self::Artwork => Some(44),
            Self::Waveform => Some(140),
            Self::Channels | Self::BitDepth => Some(64),
            Self::Format | Self::Year => Some(64),
            Self::Bitrate | Self::SampleRate | Self::FileSize => Some(84),
            Self::Added | Self::Modified => Some(96),
            Self::CatNo | Self::Quality | Self::Ready | Self::GridConfidence => Some(112),
            Self::Path => Some(280),
            Self::Comment | Self::Folder => Some(180),
            Self::Composer
            | Self::Remixer
            | Self::Mix
            | Self::Album
            | Self::Genre
            | Self::Label
            | Self::Tag(_) => Some(140),
        }
    }

    fn fits_its_values(self) -> bool {
        !matches!(
            self,
            Self::Title | Self::Artist | Self::Artwork | Self::Waveform
        )
    }

    /// The width a flexible column never drops below, and the room a fixed one needs.
    pub fn floor_width(self) -> u16 {
        match self {
            Self::Title => 150,
            Self::Artist => 120,
            other => other.default_width().unwrap_or(MIN_COLUMN_WIDTH_PX),
        }
    }

    pub fn is_numeric(self) -> bool {
        matches!(
            self,
            Self::Bpm
                | Self::Time
                | Self::Year
                | Self::Bitrate
                | Self::SampleRate
                | Self::BitDepth
                | Self::Channels
                | Self::FileSize
                | Self::Added
                | Self::Modified
                | Self::GridConfidence
        )
    }

    /// How a click on the column's header sorts. Artwork, the waveform, quality and energy have no
    /// order.
    pub fn sort_field(self) -> Option<TrackSortField> {
        Some(match self {
            Self::Title => TrackSortField::Title,
            Self::Artist => TrackSortField::Artist,
            Self::Bpm => TrackSortField::Bpm,
            Self::Key => TrackSortField::Key,
            Self::Time => TrackSortField::Duration,
            Self::Ready => TrackSortField::Ready,
            Self::GridConfidence => TrackSortField::GridConfidence,
            Self::Composer => TrackSortField::Composer,
            Self::Remixer => TrackSortField::Remixer,
            Self::Mix => TrackSortField::Mix,
            Self::Comment => TrackSortField::Comment,
            Self::Album => TrackSortField::Album,
            Self::Genre => TrackSortField::Genre,
            Self::Label => TrackSortField::Label,
            Self::CatNo => TrackSortField::CatNo,
            Self::Year => TrackSortField::Year,
            Self::Artwork | Self::Waveform | Self::Quality | Self::Energy => return None,
            Self::Format => TrackSortField::Format,
            Self::Bitrate => TrackSortField::Bitrate,
            Self::SampleRate => TrackSortField::SampleRate,
            Self::BitDepth => TrackSortField::BitDepth,
            Self::Channels => TrackSortField::Channels,
            Self::FileSize => TrackSortField::FileSize,
            Self::Added => TrackSortField::Added,
            Self::Modified => TrackSortField::Modified,
            // A file's folder is the start of its path, so both put a folder's files together.
            Self::Path | Self::Folder => TrackSortField::Path,
            Self::Tag(field) => TrackSortField::Tag(field),
        })
    }
}

impl fmt::Display for LibraryColumn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id())
    }
}

pub(crate) fn tag_label(field: TagField) -> &'static str {
    match field {
        TagField::Title => "Title",
        TagField::Artist => "Artist",
        TagField::Album => "Album",
        TagField::AlbumArtist => "Album artist",
        TagField::Genre => "Genre",
        TagField::Year => "Year",
        TagField::TrackNumber => "Track number",
        TagField::Bpm => "BPM",
        TagField::Key => "Key",
        TagField::Label => "Label",
        TagField::Comment => "Comment",
        TagField::Mix => "Mix",
        TagField::Subgenre => "Subgenre",
        TagField::CatNo => "Catalogue number",
        TagField::Composer => "Composer",
        TagField::Remixer => "Remixer",
    }
}

/// The tags that have no column of their own, so show as generic tag columns.
pub fn generic_tag_fields() -> impl Iterator<Item = TagField> {
    TagField::ALL
        .into_iter()
        .filter(|field| matches!(LibraryColumn::for_tag(*field), LibraryColumn::Tag(_)))
}

/// A generic tag's value as it sorts: a leading number is padded so "9" comes before "10".
pub fn tag_sort_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 12 {
        return Some(trimmed.to_owned());
    }
    let (number, rest) = trimmed.split_at(digits);
    let number = number.trim_start_matches('0');
    Some(format!("{number:0>12}{rest}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownColumn {
    pub column: LibraryColumn,
    /// The width the user dragged it to. `None` keeps the column's default.
    pub width_px: Option<u16>,
    /// When the user picked it: 0 for a default column, then 1, 2, 3 in the order picked.
    pub chosen: u32,
}

/// What a sort key orders by: the library's own order, or a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    /// The open playlist's own order, under the # header, else by folder and file.
    Index,
    Column(LibraryColumn),
}

impl SortColumn {
    pub fn id(self) -> String {
        match self {
            Self::Index => "index".to_owned(),
            Self::Column(column) => column.id(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        if id == "index" {
            return Some(Self::Index);
        }
        LibraryColumn::from_id(id).map(Self::Column)
    }

    pub fn sort_field(self) -> Option<TrackSortField> {
        match self {
            Self::Index => Some(TrackSortField::Index),
            Self::Column(column) => column.sort_field(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortKey {
    pub column: SortColumn,
    pub direction: SortDirection,
}

/// The library table's columns, wrap setting and sort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableLayout {
    pub columns: Vec<ShownColumn>,
    pub wrap: bool,
    /// Whether the table fits its columns again when its width or its columns change.
    pub keep_fitted: bool,
    /// Empty means library order.
    pub sort: Vec<SortKey>,
    /// The sort playlists open with. Empty means each playlist's own order.
    pub playlist_sort: Vec<SortKey>,
    pub mode: LibraryMode,
}

impl Default for TableLayout {
    fn default() -> Self {
        Self {
            columns: DEFAULT_COLUMNS
                .into_iter()
                .map(|column| ShownColumn {
                    column,
                    width_px: None,
                    chosen: 0,
                })
                .collect(),
            wrap: false,
            keep_fitted: false,
            sort: Vec::new(),
            playlist_sort: Vec::new(),
            mode: LibraryMode::Library,
        }
    }
}

/// Which of the two kept sorts a change is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortedList {
    Library,
    Playlist,
}

/// One change the user makes to the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutChange {
    /// Show a hidden column at the end, or hide a shown one.
    Toggle(LibraryColumn),
    /// Put a shown column at a place among the shown columns.
    Move {
        column: LibraryColumn,
        to: usize,
    },
    /// Set a column's width, or put back its default with `None`. The width is the user's own, so
    /// the table stops fitting itself.
    Resize {
        column: LibraryColumn,
        width_px: Option<u16>,
    },
    /// Size the columns to their widest values in view, as measured on screen.
    Fit(Vec<(LibraryColumn, u16)>),
    SetKeepFitted(bool),
    SetWrap(bool),
    /// Switch the library into a mode, or back to the plain library. The mode's columns come and
    /// go with it, and a sort on one of them goes when it does.
    SetMode(LibraryMode),
    /// A header click. `add` is a Shift click, which adds or changes the secondary sort.
    Sort {
        list: SortedList,
        column: SortColumn,
        add: bool,
    },
    Reset,
}

impl TableLayout {
    /// Builds a layout from stored parts, dropping anything this build does not know and
    /// putting back the title if it is missing.
    pub fn from_stored(
        columns: Vec<ShownColumn>,
        wrap: bool,
        keep_fitted: bool,
        sort: Vec<SortKey>,
        playlist_sort: Vec<SortKey>,
        mode: LibraryMode,
    ) -> Self {
        let mut layout = Self {
            columns: Vec::new(),
            wrap,
            keep_fitted,
            sort: Vec::new(),
            playlist_sort: Vec::new(),
            mode,
        };
        for shown in columns {
            if layout.position(shown.column).is_none() {
                layout.columns.push(ShownColumn {
                    width_px: shown.width_px.map(clamp_width),
                    ..shown
                });
            }
        }
        if layout.columns.is_empty() {
            layout.columns = Self::default().columns;
        }
        if layout.position(LibraryColumn::Title).is_none() {
            layout.columns.insert(
                0,
                ShownColumn {
                    column: LibraryColumn::Title,
                    width_px: None,
                    chosen: 0,
                },
            );
        }
        layout.sort = layout.usable_sort(sort);
        layout.playlist_sort = layout.usable_sort(playlist_sort);
        layout
    }

    fn usable_sort(&self, keys: Vec<SortKey>) -> Vec<SortKey> {
        let mut sort: Vec<SortKey> = Vec::new();
        for key in keys {
            let sortable = key.column.sort_field().is_some();
            let shown = match key.column {
                SortColumn::Index => sort.is_empty(),
                SortColumn::Column(column) => self.shows(column),
            };
            let repeated = sort.iter().any(|existing| existing.column == key.column);
            let after_index = sort
                .first()
                .is_some_and(|first| first.column == SortColumn::Index);
            if sortable && shown && !repeated && !after_index && sort.len() < MAX_SORT_KEYS {
                sort.push(key);
            }
        }
        sort
    }

    pub fn position(&self, column: LibraryColumn) -> Option<usize> {
        self.columns.iter().position(|shown| shown.column == column)
    }

    /// The columns the mode adds after the user's own: those the user doesn't show already.
    pub fn mode_columns(&self) -> Vec<LibraryColumn> {
        self.mode
            .columns()
            .iter()
            .copied()
            .filter(|column| self.position(*column).is_none())
            .collect()
    }

    /// Whether the table draws the column, as the user's own or the mode's.
    pub fn shows(&self, column: LibraryColumn) -> bool {
        self.position(column).is_some() || self.mode.columns().contains(&column)
    }

    /// Applies a change and reports whether anything changed.
    pub fn apply(&mut self, change: LayoutChange) -> bool {
        let before = self.clone();
        match change {
            LayoutChange::Toggle(column) => self.toggle(column),
            LayoutChange::Move { column, to } => {
                if let Some(from) = self.position(column) {
                    let shown = self.columns.remove(from);
                    let to = to.min(self.columns.len());
                    self.columns.insert(to, shown);
                }
            }
            LayoutChange::Resize { column, width_px } => {
                if let Some(at) = self.position(column) {
                    self.columns[at].width_px = width_px.map(clamp_width);
                    self.keep_fitted = false;
                }
            }
            LayoutChange::Fit(widest) => self.fit(&widest),
            LayoutChange::SetKeepFitted(keep) => self.keep_fitted = keep,
            LayoutChange::SetWrap(wrap) => self.wrap = wrap,
            LayoutChange::SetMode(mode) => {
                self.mode = mode;
                let sort = std::mem::take(&mut self.sort);
                self.sort = self.usable_sort(sort);
                let playlist_sort = std::mem::take(&mut self.playlist_sort);
                self.playlist_sort = self.usable_sort(playlist_sort);
            }
            LayoutChange::Sort { list, column, add } => self.sort_by(list, column, add),
            // Reset puts back the user's columns and sort. The mode is where the user is, not a
            // part of the table's look.
            LayoutChange::Reset => {
                *self = Self {
                    mode: self.mode,
                    ..Self::default()
                }
            }
        }
        *self != before
    }

    /// Title and artist go back to sharing what the others leave, and a picture takes its default
    /// width. A column the table is too narrow to show was not measured and keeps its width, so it
    /// cannot come and go as the table fits itself.
    fn fit(&mut self, widest: &[(LibraryColumn, u16)]) {
        for shown in &mut self.columns {
            if !shown.column.fits_its_values() {
                shown.width_px = None;
            } else if let Some((_, width)) =
                widest.iter().find(|(column, _)| *column == shown.column)
            {
                shown.width_px = Some(clamp_width(*width));
            }
        }
    }

    /// The title stays: a table that cannot name its tracks is no use.
    fn toggle(&mut self, column: LibraryColumn) {
        if let Some(at) = self.position(column) {
            if column != LibraryColumn::Title {
                self.columns.remove(at);
                for sort in [&mut self.sort, &mut self.playlist_sort] {
                    sort.retain(|key| key.column != SortColumn::Column(column));
                }
            }
            return;
        }
        let chosen = if DEFAULT_COLUMNS.contains(&column) {
            0
        } else {
            self.columns
                .iter()
                .map(|shown| shown.chosen)
                .max()
                .unwrap_or(0)
                + 1
        };
        self.columns.push(ShownColumn {
            column,
            width_px: None,
            chosen,
        });
    }

    /// A click sorts by the column, then reverses it, then goes back to the list's own order. A
    /// Shift click does the same for the secondary sort and leaves the primary alone.
    fn sort_by(&mut self, list: SortedList, column: SortColumn, add: bool) {
        if column.sort_field().is_none() {
            return;
        }
        if let SortColumn::Column(shown) = column
            && !self.shows(shown)
        {
            return;
        }
        let sort = match list {
            SortedList::Library => &mut self.sort,
            SortedList::Playlist => &mut self.playlist_sort,
        };
        // The list's own order is the default, so `#` reverses it from there and anything else goes
        // back to it.
        if column == SortColumn::Index {
            *sort = if sort.is_empty() {
                vec![SortKey {
                    column,
                    direction: SortDirection::Desc,
                }]
            } else {
                Vec::new()
            };
            return;
        }
        let primary_is_index = sort
            .first()
            .is_some_and(|key| key.column == SortColumn::Index);
        if primary_is_index {
            sort.clear();
        }
        let slot = sort.iter().position(|key| key.column == column);
        if !add || sort.is_empty() || slot == Some(0) {
            match slot {
                Some(0) if sort[0].direction == SortDirection::Asc => {
                    sort[0].direction = SortDirection::Desc;
                }
                Some(0) => {
                    sort.remove(0);
                    if !add {
                        sort.clear();
                    }
                }
                _ => {
                    *sort = vec![SortKey {
                        column,
                        direction: SortDirection::Asc,
                    }];
                }
            }
            return;
        }
        match slot {
            Some(at) if sort[at].direction == SortDirection::Asc => {
                sort[at].direction = SortDirection::Desc;
            }
            Some(at) => {
                sort.remove(at);
            }
            None => {
                sort.truncate(MAX_SORT_KEYS - 1);
                sort.push(SortKey {
                    column,
                    direction: SortDirection::Asc,
                });
            }
        }
    }

    /// The order chosen columns give way when the table is too narrow for them all: the last
    /// picked goes first. Default columns never drop.
    pub fn drop_order(&self) -> Vec<LibraryColumn> {
        let mut chosen: Vec<&ShownColumn> = self
            .columns
            .iter()
            .filter(|shown| !DEFAULT_COLUMNS.contains(&shown.column))
            .collect();
        chosen.sort_by_key(|shown| std::cmp::Reverse(shown.chosen));
        chosen.into_iter().map(|shown| shown.column).collect()
    }

    /// The sort the track query runs: primary, then secondary.
    pub fn query_sort(&self) -> Vec<(TrackSortField, SortDirection)> {
        self.sort
            .iter()
            .filter_map(|key| key.column.sort_field().map(|field| (field, key.direction)))
            .collect()
    }
}

fn clamp_width(width: u16) -> u16 {
    width.clamp(MIN_COLUMN_WIDTH_PX, MAX_COLUMN_WIDTH_PX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(layout: &TableLayout) -> Vec<String> {
        layout
            .columns
            .iter()
            .map(|shown| shown.column.id())
            .collect()
    }

    fn sort(layout: &TableLayout) -> Vec<(String, SortDirection)> {
        layout
            .sort
            .iter()
            .map(|key| (key.column.id(), key.direction))
            .collect()
    }

    #[test]
    fn a_new_table_shows_the_default_columns_in_library_order() {
        let layout = TableLayout::default();
        assert_eq!(
            ids(&layout),
            [
                "artwork", "title", "artist", "bpm", "key", "energy", "time", "ready"
            ]
        );
        assert!(!layout.wrap);
        assert!(layout.query_sort().is_empty());
    }

    #[test]
    fn every_column_id_reads_back_as_the_same_column() {
        for column in LibraryColumn::fixed()
            .iter()
            .copied()
            .chain(generic_tag_fields().map(LibraryColumn::Tag))
        {
            assert_eq!(LibraryColumn::from_id(&column.id()), Some(column));
        }
        assert_eq!(LibraryColumn::from_id("tag:genre"), None);
        assert_eq!(LibraryColumn::from_id("tag:nonsense"), None);
        assert_eq!(LibraryColumn::from_id("tension"), None);
    }

    #[test]
    fn generic_tag_columns_are_the_tags_without_a_column() {
        let generic: Vec<TagField> = generic_tag_fields().collect();
        assert_eq!(
            generic,
            [
                TagField::AlbumArtist,
                TagField::TrackNumber,
                TagField::Subgenre
            ]
        );
        assert_eq!(
            LibraryColumn::Tag(TagField::AlbumArtist).label(),
            "Tag: Album artist"
        );
        assert_eq!(
            LibraryColumn::Tag(TagField::Subgenre).group(),
            ColumnGroup::Tags
        );
    }

    #[test]
    fn toggling_adds_at_the_end_and_hides_anything_but_the_title() {
        let mut layout = TableLayout::default();
        assert!(layout.apply(LayoutChange::Toggle(LibraryColumn::Genre)));
        assert!(layout.apply(LayoutChange::Toggle(LibraryColumn::Bitrate)));
        assert_eq!(
            ids(&layout),
            [
                "artwork", "title", "artist", "bpm", "key", "energy", "time", "ready", "genre",
                "bitrate"
            ]
        );
        assert_eq!(layout.columns[8].chosen, 1);
        assert_eq!(layout.columns[9].chosen, 2);

        assert!(layout.apply(LayoutChange::Toggle(LibraryColumn::Artist)));
        assert!(!layout.apply(LayoutChange::Toggle(LibraryColumn::Title)));
        assert_eq!(
            ids(&layout),
            [
                "artwork", "title", "bpm", "key", "energy", "time", "ready", "genre", "bitrate"
            ]
        );
    }

    #[test]
    fn hiding_a_sorted_column_drops_its_sort() {
        let mut layout = TableLayout::default();
        layout.apply(LayoutChange::Toggle(LibraryColumn::Genre));
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Column(LibraryColumn::Genre),
            add: false,
        });
        layout.apply(LayoutChange::Toggle(LibraryColumn::Genre));
        assert!(layout.sort.is_empty());
    }

    #[test]
    fn moving_and_resizing_keep_widths_inside_their_bounds() {
        let mut layout = TableLayout::default();
        assert!(layout.apply(LayoutChange::Move {
            column: LibraryColumn::Time,
            to: 0,
        }));
        assert_eq!(
            ids(&layout),
            [
                "time", "artwork", "title", "artist", "bpm", "key", "energy", "ready"
            ]
        );
        layout.apply(LayoutChange::Move {
            column: LibraryColumn::Time,
            to: 99,
        });
        assert_eq!(
            ids(&layout),
            [
                "artwork", "title", "artist", "bpm", "key", "energy", "ready", "time"
            ]
        );

        layout.apply(LayoutChange::Resize {
            column: LibraryColumn::Bpm,
            width_px: Some(4),
        });
        assert_eq!(layout.columns[3].width_px, Some(MIN_COLUMN_WIDTH_PX));
        layout.apply(LayoutChange::Resize {
            column: LibraryColumn::Bpm,
            width_px: Some(5000),
        });
        assert_eq!(layout.columns[3].width_px, Some(MAX_COLUMN_WIDTH_PX));
        layout.apply(LayoutChange::Resize {
            column: LibraryColumn::Bpm,
            width_px: None,
        });
        assert_eq!(layout.columns[3].width_px, None);
    }

    #[test]
    fn fitting_sizes_the_text_columns_and_leaves_title_and_artist_to_share() {
        let mut layout = TableLayout::default();
        layout.apply(LayoutChange::Toggle(LibraryColumn::Genre));
        layout.apply(LayoutChange::Toggle(LibraryColumn::Comment));
        layout.apply(LayoutChange::Resize {
            column: LibraryColumn::Title,
            width_px: Some(500),
        });
        layout.apply(LayoutChange::Resize {
            column: LibraryColumn::Comment,
            width_px: Some(300),
        });
        layout.apply(LayoutChange::Fit(vec![
            (LibraryColumn::Artwork, 90),
            (LibraryColumn::Title, 220),
            (LibraryColumn::Bpm, 12),
            (LibraryColumn::Genre, 96),
            (LibraryColumn::Album, 100),
        ]));

        let width = |column| layout.columns[layout.position(column).unwrap()].width_px;
        assert_eq!(width(LibraryColumn::Artwork), None);
        assert_eq!(width(LibraryColumn::Title), None);
        assert_eq!(width(LibraryColumn::Bpm), Some(MIN_COLUMN_WIDTH_PX));
        assert_eq!(width(LibraryColumn::Genre), Some(96));
        assert_eq!(width(LibraryColumn::Comment), Some(300));
        assert_eq!(layout.position(LibraryColumn::Album), None);
    }

    #[test]
    fn a_width_set_by_hand_stops_the_table_fitting_itself() {
        let mut layout = TableLayout::default();
        assert!(!layout.keep_fitted);
        layout.apply(LayoutChange::SetKeepFitted(true));
        layout.apply(LayoutChange::Fit(vec![(LibraryColumn::Bpm, 60)]));
        layout.apply(LayoutChange::Toggle(LibraryColumn::Genre));
        assert!(layout.keep_fitted);
        layout.apply(LayoutChange::Resize {
            column: LibraryColumn::Bpm,
            width_px: Some(80),
        });
        assert!(!layout.keep_fitted);
    }

    #[test]
    fn a_click_sorts_up_then_down_then_back_to_library_order() {
        let mut layout = TableLayout::default();
        let bpm = SortColumn::Column(LibraryColumn::Bpm);
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: bpm,
            add: false,
        });
        assert_eq!(sort(&layout), [("bpm".to_owned(), SortDirection::Asc)]);
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: bpm,
            add: false,
        });
        assert_eq!(sort(&layout), [("bpm".to_owned(), SortDirection::Desc)]);
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: bpm,
            add: false,
        });
        assert!(layout.sort.is_empty());
    }

    #[test]
    fn shift_adds_a_secondary_sort_and_cycles_it_on_its_own() {
        let mut layout = TableLayout::default();
        let key = SortColumn::Column(LibraryColumn::Key);
        let bpm = SortColumn::Column(LibraryColumn::Bpm);
        let time = SortColumn::Column(LibraryColumn::Time);
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: key,
            add: true,
        });
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: bpm,
            add: true,
        });
        assert_eq!(
            sort(&layout),
            [
                ("key".to_owned(), SortDirection::Asc),
                ("bpm".to_owned(), SortDirection::Asc)
            ]
        );
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: bpm,
            add: true,
        });
        assert_eq!(layout.sort[1].direction, SortDirection::Desc);
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: time,
            add: true,
        });
        assert_eq!(
            sort(&layout),
            [
                ("key".to_owned(), SortDirection::Asc),
                ("time".to_owned(), SortDirection::Asc)
            ]
        );
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: time,
            add: true,
        });
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: time,
            add: true,
        });
        assert_eq!(sort(&layout), [("key".to_owned(), SortDirection::Asc)]);

        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: bpm,
            add: true,
        });
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: time,
            add: false,
        });
        assert_eq!(sort(&layout), [("time".to_owned(), SortDirection::Asc)]);
    }

    #[test]
    fn the_index_header_reverses_library_order_and_takes_no_secondary() {
        let mut layout = TableLayout::default();
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Index,
            add: true,
        });
        assert_eq!(sort(&layout), [("index".to_owned(), SortDirection::Desc)]);
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Index,
            add: false,
        });
        assert!(layout.sort.is_empty());
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Index,
            add: false,
        });
        layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Column(LibraryColumn::Bpm),
            add: true,
        });
        assert_eq!(sort(&layout), [("bpm".to_owned(), SortDirection::Asc)]);
    }

    #[test]
    fn library_and_playlists_keep_a_sort_each() {
        let mut layout = TableLayout::default();
        let bpm = SortColumn::Column(LibraryColumn::Bpm);
        let click = |list, column| LayoutChange::Sort {
            list,
            column,
            add: false,
        };
        layout.apply(click(SortedList::Library, bpm));
        assert!(layout.playlist_sort.is_empty());
        layout.apply(click(SortedList::Playlist, bpm));
        layout.apply(click(SortedList::Playlist, SortColumn::Index));
        assert!(layout.playlist_sort.is_empty());
        assert_eq!(sort(&layout), [("bpm".to_owned(), SortDirection::Asc)]);

        layout.apply(click(SortedList::Playlist, bpm));
        layout.apply(LayoutChange::Toggle(LibraryColumn::Bpm));
        assert!(layout.sort.is_empty() && layout.playlist_sort.is_empty());
    }

    #[test]
    fn artwork_and_hidden_columns_do_not_sort() {
        let mut layout = TableLayout::default();
        assert!(!layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Column(LibraryColumn::Artwork),
            add: false,
        }));
        assert!(!layout.apply(LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Column(LibraryColumn::Genre),
            add: false,
        }));
    }

    #[test]
    fn the_last_picked_column_drops_first_and_defaults_never_drop() {
        let mut layout = TableLayout::default();
        layout.apply(LayoutChange::Toggle(LibraryColumn::Genre));
        layout.apply(LayoutChange::Toggle(LibraryColumn::Label));
        layout.apply(LayoutChange::Move {
            column: LibraryColumn::Label,
            to: 1,
        });
        layout.apply(LayoutChange::Toggle(LibraryColumn::Artist));
        layout.apply(LayoutChange::Toggle(LibraryColumn::Artist));
        assert_eq!(
            layout.drop_order(),
            [LibraryColumn::Label, LibraryColumn::Genre]
        );
    }

    #[test]
    fn a_stored_layout_drops_repeats_and_keeps_the_title() {
        let shown = |column, chosen| ShownColumn {
            column,
            width_px: Some(9999),
            chosen,
        };
        let layout = TableLayout::from_stored(
            vec![
                shown(LibraryColumn::Genre, 1),
                shown(LibraryColumn::Genre, 2),
            ],
            true,
            false,
            vec![
                SortKey {
                    column: SortColumn::Column(LibraryColumn::Genre),
                    direction: SortDirection::Desc,
                },
                SortKey {
                    column: SortColumn::Column(LibraryColumn::Genre),
                    direction: SortDirection::Asc,
                },
                SortKey {
                    column: SortColumn::Column(LibraryColumn::Album),
                    direction: SortDirection::Asc,
                },
            ],
            Vec::new(),
            LibraryMode::Library,
        );
        assert_eq!(ids(&layout), ["title", "genre"]);
        assert_eq!(layout.columns[1].width_px, Some(MAX_COLUMN_WIDTH_PX));
        assert!(layout.wrap);
        assert_eq!(
            layout.query_sort(),
            [(TrackSortField::Genre, SortDirection::Desc)]
        );
    }

    #[test]
    fn tag_sort_values_put_numbers_in_number_order() {
        assert!(tag_sort_value("9").unwrap() < tag_sort_value("10").unwrap());
        assert!(tag_sort_value("2/12").unwrap() < tag_sort_value("11/12").unwrap());
        assert_eq!(tag_sort_value("  "), None);
        assert_eq!(tag_sort_value(" Deep "), Some("Deep".to_owned()));
    }

    #[test]
    fn a_mode_adds_its_columns_after_the_users_without_changing_them() {
        let mut layout = TableLayout::default();
        layout.apply(LayoutChange::Toggle(LibraryColumn::Genre));
        let users = layout.columns.clone();
        assert!(layout.apply(LayoutChange::SetMode(LibraryMode::Tag)));
        assert_eq!(layout.columns, users);
        assert_eq!(
            layout.mode_columns(),
            [LibraryColumn::Label, LibraryColumn::Year]
        );
        layout.apply(LayoutChange::SetMode(LibraryMode::Analyse));
        assert_eq!(layout.mode_columns(), [LibraryColumn::GridConfidence]);
        layout.apply(LayoutChange::SetMode(LibraryMode::Library));
        assert!(layout.mode_columns().is_empty());
        assert_eq!(layout.columns, users);
    }

    #[test]
    fn a_sort_on_a_mode_column_goes_with_the_mode() {
        let mut layout = TableLayout::default();
        let sort_by = |column| LayoutChange::Sort {
            list: SortedList::Library,
            column: SortColumn::Column(column),
            add: false,
        };
        assert!(!layout.apply(sort_by(LibraryColumn::GridConfidence)));
        layout.apply(LayoutChange::SetMode(LibraryMode::Analyse));
        layout.apply(sort_by(LibraryColumn::GridConfidence));
        assert_eq!(
            layout.query_sort(),
            [(TrackSortField::GridConfidence, SortDirection::Asc)]
        );
        layout.apply(LayoutChange::SetMode(LibraryMode::Library));
        assert!(layout.query_sort().is_empty());
    }

    #[test]
    fn reset_keeps_the_mode() {
        let mut layout = TableLayout::default();
        layout.apply(LayoutChange::SetMode(LibraryMode::Tag));
        layout.apply(LayoutChange::SetWrap(true));
        layout.apply(LayoutChange::Reset);
        assert_eq!(layout.mode, LibraryMode::Tag);
        assert!(!layout.wrap);
    }
}
