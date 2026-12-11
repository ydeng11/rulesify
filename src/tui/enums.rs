#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Recommended,
    StarsDesc,
    StarsAsc,
    NameAsc,
    NameDesc,
}

impl SortMode {
    pub fn cycle(self) -> Self {
        match self {
            SortMode::Recommended => SortMode::StarsDesc,
            SortMode::StarsDesc => SortMode::StarsAsc,
            SortMode::StarsAsc => SortMode::NameAsc,
            SortMode::NameAsc => SortMode::NameDesc,
            SortMode::NameDesc => SortMode::Recommended,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SortMode::Recommended => "Recommended",
            SortMode::StarsDesc => "Stars ↓",
            SortMode::StarsAsc => "Stars ↑",
            SortMode::NameAsc => "Name A-Z",
            SortMode::NameDesc => "Name Z-A",
        }
    }
}
