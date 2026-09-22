use runinator_models::operating_profile::OperatingProfile;

pub fn title(profile: Option<OperatingProfile>, product: &str) -> String {
    let edition = match profile {
        Some(OperatingProfile::Personal) => "Personal",
        Some(OperatingProfile::Team) => "Team",
        Some(OperatingProfile::Distributed) => "Distributed",
        None => "Unknown",
    };
    format!("Runinator ({edition}) - {product}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_name_the_actual_edition_or_unknown() {
        assert_eq!(
            title(Some(OperatingProfile::Personal), "Standalone"),
            "Runinator (Personal) - Standalone"
        );
        assert_eq!(
            title(Some(OperatingProfile::Team), "Desktop Agent"),
            "Runinator (Team) - Desktop Agent"
        );
        assert_eq!(
            title(Some(OperatingProfile::Distributed), "Web Service"),
            "Runinator (Distributed) - Web Service"
        );
        assert_eq!(title(None, "Waker"), "Runinator (Unknown) - Waker");
    }
}
