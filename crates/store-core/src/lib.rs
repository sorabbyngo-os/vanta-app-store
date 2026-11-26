use serde::{Deserialize, Serialize};

/// Stable application identity, normally an AppStream component ID.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ApplicationId(pub String);

/// Stable software category identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CategoryId(pub String);

/// Native RPM package identity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PackageId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publisher {
    pub name: String,
    /// Verification of the publisher's identity by Sorabbyngo.
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screenshot {
    pub url: String,
    pub caption: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageReference {
    pub id: PackageId,
    pub available_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Application {
    pub id: ApplicationId,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub publisher: Publisher,
    pub categories: Vec<CategoryId>,
    pub icon: Option<String>,
    pub screenshots: Vec<Screenshot>,
    pub license: Option<String>,
    pub project_url: Option<String>,
    pub package: PackageReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallationState {
    NotInstalled,
    Installed,
    UpdateAvailable,
    Installing,
    Removing,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageOrigin {
    SorabbyngoOfficial,
    SorabbyngoCommunity,
    ThirdParty,
    LocalPackage,
    Unknown,
}

/// Trust in the package artifact and its signing key, not publisher identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageTrust {
    Verified,
    Unverified,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledApplication {
    pub application_id: ApplicationId,
    pub package_id: PackageId,
    pub installed_version: String,
    pub state: InstallationState,
    pub origin: PackageOrigin,
    pub trust: PackageTrust,
    /// Whether this package is part of a protected OS installation profile.
    pub protected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_metadata_can_be_serialized() {
        let application = Application {
            id: ApplicationId("org.sorabbyngo.Example".into()),
            name: "Example".into(),
            summary: "An example application".into(),
            description: "Application metadata model test".into(),
            publisher: Publisher {
                name: "Sorabbyngo OS".into(),
                verified: true,
            },
            categories: vec![CategoryId("Utility".into())],
            icon: Some("org.sorabbyngo.Example".into()),
            screenshots: vec![],
            license: Some("GPL-3.0-or-later".into()),
            project_url: None,
            package: PackageReference {
                id: PackageId("sorabbyngo-example".into()),
                available_version: Some("1.0.0".into()),
            },
        };

        let encoded = serde_json::to_string(&application).unwrap();
        let decoded: Application = serde_json::from_str(&encoded).unwrap();

        assert_eq!(decoded, application);
    }

    #[test]
    fn package_trust_is_independent_of_publisher_verification() {
        let publisher = Publisher {
            name: "Example Publisher".into(),
            verified: true,
        };

        let installed = InstalledApplication {
            application_id: ApplicationId("org.example.App".into()),
            package_id: PackageId("example-app".into()),
            installed_version: "1.0.0".into(),
            state: InstallationState::Installed,
            origin: PackageOrigin::ThirdParty,
            trust: PackageTrust::Unverified,
            protected: false,
        };

        assert!(publisher.verified);
        assert_eq!(installed.trust, PackageTrust::Unverified);
    }
}
