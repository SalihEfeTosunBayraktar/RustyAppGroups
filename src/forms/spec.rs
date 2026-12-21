//! Declarative content of a form window: screens rebuild these nodes every frame.

/// Screen-local control id; only the screen knows its meaning.
pub type Id = u32;

/// An icon image: an item path plus an optional custom icon file (as `PathData.icon`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImageKey {
    pub path: String,
    pub custom: Option<String>,
}

impl ImageKey {
    pub fn new(path: &str, custom: Option<&str>) -> Self {
        Self { path: path.to_string(), custom: custom.filter(|c| !c.is_empty()).map(str::to_string) }
    }
}

/// Vector glyphs (`[forms.glyphs]` names).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Search,
    Refresh,
    Add,
    More,
    Edit,
    Close,
    Grip,
    Check,
    Back,
    Apps,
}

impl Glyph {
    pub fn key(self) -> &'static str {
        match self {
            Self::Search => "search",
            Self::Refresh => "refresh",
            Self::Add => "add",
            Self::More => "more",
            Self::Edit => "edit",
            Self::Close => "close",
            Self::Grip => "grip",
            Self::Check => "check",
            Self::Back => "back",
            Self::Apps => "apps",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Leading {
    Image(ImageKey),
    Glyph(Glyph),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    Toggle { id: Id, on: bool, enabled: bool },
    Segmented { id: Id, labels: Vec<String>, selected: Option<usize>, enabled: bool },
    /// Single-line text box; `wide` takes the remaining row width.
    Text { id: Id, text: String, placeholder: String, wide: bool },
    Button { id: Id, label: String, primary: bool, enabled: bool },
    IconButton { id: Id, glyph: Glyph },
    Check { id: Id, on: bool },
    /// Small item icons with an optional trailing "+N".
    Images { keys: Vec<ImageKey>, more: Option<String> },
    Label(String),
}

impl Control {
    pub fn id(&self) -> Option<Id> {
        match self {
            Self::Toggle { id, .. } | Self::Segmented { id, .. } | Self::Text { id, .. } => Some(*id),
            Self::Button { id, .. } | Self::IconButton { id, .. } | Self::Check { id, .. } => Some(*id),
            Self::Images { .. } | Self::Label(_) => None,
        }
    }

    pub fn enabled(&self) -> bool {
        match self {
            Self::Toggle { enabled, .. } | Self::Segmented { enabled, .. } | Self::Button { enabled, .. } => *enabled,
            Self::Images { .. } | Self::Label(_) => false,
            _ => true,
        }
    }
}

/// A rounded settings card: leading icon, title, description, controls on the right.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Card {
    /// Id reported when the card body itself is clicked.
    pub id: Option<Id>,
    pub leading: Option<Leading>,
    pub title: String,
    pub desc: String,
    pub controls: Vec<Control>,
    /// `(list, index)`: the card can be dragged to reorder within `list`.
    pub reorder: Option<(Id, usize)>,
    /// The leading image can be dragged out of the window.
    pub drag_out: bool,
    pub dim: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Title(String),
    Section(String),
    Card(Card),
    /// A full-width row of controls without a card.
    Toolbar(Vec<Control>),
    Note { text: String, error: bool },
    Empty { title: String, hint: String },
    Link { id: Id, text: String },
}
