use std::sync::OnceLock;

use flate2::read::GzDecoder;
use serde::Deserialize;

const BUNDLE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/third_party_licenses.json.gz"));

#[derive(Clone, Debug, Deserialize)]
pub struct LicenseBundle {
    pub packages: Vec<LicensePackage>,
    pub texts: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LicensePackage {
    pub name: String,
    pub version: String,
    pub license: String,
    pub authors: String,
    pub repository: String,
    pub is_self: bool,
    pub is_direct: bool,
    pub files: Vec<LicenseFileRef>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LicenseFileRef {
    pub file_name: String,
    pub text_index: usize,
}

pub fn license_bundle() -> &'static LicenseBundle {
    static BUNDLE: OnceLock<LicenseBundle> = OnceLock::new();
    BUNDLE.get_or_init(|| {
        let decoder = GzDecoder::new(BUNDLE_GZ);
        serde_json::from_reader(decoder).expect("failed to parse embedded license bundle")
    })
}

pub fn package_full_license_text(bundle: &LicenseBundle, pkg: &LicensePackage) -> String {
    if pkg.files.is_empty() {
        return String::new();
    }
    if pkg.files.len() == 1 {
        return bundle
            .texts
            .get(pkg.files[0].text_index)
            .cloned()
            .unwrap_or_default();
    }
    let mut parts = Vec::with_capacity(pkg.files.len());
    for file_ref in &pkg.files {
        if let Some(text) = bundle.texts.get(file_ref.text_index) {
            parts.push(format!("--- {} ---\n\n{}", file_ref.file_name, text));
        }
    }
    parts.join("\n\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundle_loads_and_contains_self_and_direct_deps() {
        let bundle = license_bundle();
        assert!(!bundle.packages.is_empty());

        let first = &bundle.packages[0];
        assert_eq!(first.name, "mist-deck");
        assert!(first.is_self);
        assert_eq!(first.license, "Apache-2.0");
        assert!(!package_full_license_text(bundle, first).is_empty());

        for dep in ["gpui", "rawler", "rusqlite"] {
            let pkg = bundle
                .packages
                .iter()
                .find(|p| p.name == dep)
                .unwrap_or_else(|| panic!("missing direct dependency {dep}"));
            assert!(pkg.is_direct, "{dep} should be marked direct");
            assert!(
                !package_full_license_text(bundle, pkg).is_empty(),
                "{dep} should have bundled license text"
            );
        }
    }

    #[test]
    fn all_file_refs_point_to_valid_texts() {
        let bundle = license_bundle();
        for pkg in &bundle.packages {
            for f in &pkg.files {
                assert!(
                    f.text_index < bundle.texts.len(),
                    "invalid text_index for {} ({})",
                    pkg.name,
                    f.file_name
                );
            }
        }
    }
}
