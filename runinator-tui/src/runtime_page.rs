#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RuntimePage {
    Overview,
    Components,
    Resources,
    Logs,
    Profiles,
}

impl RuntimePage {
    pub(super) const COMMON: [Self; 4] = [
        Self::Overview,
        Self::Components,
        Self::Resources,
        Self::Logs,
    ];

    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Components => "Components",
            Self::Resources => "Resources",
            Self::Logs => "Logs",
            Self::Profiles => "Profiles",
        }
    }

    pub(super) fn next(self, has_profiles: bool) -> Self {
        let pages = if has_profiles { 5 } else { 4 };
        let next = (self as usize + 1) % pages;
        if next == 4 {
            Self::Profiles
        } else {
            Self::COMMON[next]
        }
    }

    pub(super) fn previous(self, has_profiles: bool) -> Self {
        let pages = if has_profiles { 5 } else { 4 };
        let previous = (self as usize + pages - 1) % pages;
        if previous == 4 {
            Self::Profiles
        } else {
            Self::COMMON[previous]
        }
    }
}

#[cfg(test)]
#[path = "runtime_page_tests.rs"]
mod tests;
