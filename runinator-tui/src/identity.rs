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
#[path = "identity_tests.rs"]
mod tests;
