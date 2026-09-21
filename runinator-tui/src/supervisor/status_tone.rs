use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusTone {
    Good,
    Attention,
    Bad,
    Inactive,
}

impl StatusTone {
    pub(super) fn color(self) -> Color {
        match self {
            StatusTone::Good => Color::Green,
            StatusTone::Attention => Color::Yellow,
            StatusTone::Bad => Color::Red,
            StatusTone::Inactive => Color::DarkGray,
        }
    }

    pub(super) fn marker(self) -> &'static str {
        match self {
            StatusTone::Good => "●",
            StatusTone::Attention => "●",
            StatusTone::Bad => "●",
            StatusTone::Inactive => "○",
        }
    }
}
