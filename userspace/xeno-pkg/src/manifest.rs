use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageFormat {
    Xpkg,
    Deb,
    Flatpak,
    AppImage,
}

impl PackageFormat {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "xpkg" => Some(Self::Xpkg),
            "deb" => Some(Self::Deb),
            "flatpak" => Some(Self::Flatpak),
            "appimage" => Some(Self::AppImage),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Xpkg => "xpkg",
            Self::Deb => "deb",
            Self::Flatpak => "flatpak",
            Self::AppImage => "appimage",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub description: String,
    pub publisher: String,
    pub source: String,
    pub format: PackageFormat,
    pub payload: String,
    pub sha256: String,
    pub size_kb: u64,
    pub deps: Vec<String>,
    pub permissions: Vec<String>,
    pub exec: String,
    pub autostart: bool,
    pub has_install_script: bool,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    InvalidField(String),
    UnsafePath(String),
    MissingField(&'static str),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidField(s) => write!(f, "invalid manifest field: {s}"),
            Self::UnsafePath(s) => write!(f, "unsafe path rejected: {s}"),
            Self::MissingField(s) => write!(f, "missing required field: {s}"),
        }
    }
}

pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !id.starts_with('-')
}

pub fn is_safe_rel_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains("..")
        && !p.contains('\\')
        && !p.chars().any(|c| matches!(c, '\0' | '\n' | '\r' | ';' | '&' | '|' | '$'))
}

pub fn is_safe_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 24
        && v.chars().all(|c| c.is_ascii_digit() || c == '.')
        && v.split('.').all(|part| !part.is_empty())
}

/// Compare two dotted numeric versions (`a > b` => `Greater`).
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<u64> = a.split('.').filter_map(|s| s.parse().ok()).collect();
    let pb: Vec<u64> = b.split('.').filter_map(|s| s.parse().ok()).collect();
    let max_len = pa.len().max(pb.len());
    for i in 0..max_len {
        let va = *pa.get(i).unwrap_or(&0);
        let vb = *pb.get(i).unwrap_or(&0);
        match va.cmp(&vb) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

impl PackageManifest {
    pub fn parse(raw: &str) -> Result<Self, ManifestError> {
        let mut id = None;
        let mut name = None;
        let mut version = None;
        let mut category = String::from("Utilities");
        let mut description = String::new();
        let mut publisher = String::from("Xeno OS Team");
        let mut source = String::from("repo.xeno-os.local");
        let mut format = PackageFormat::Xpkg;
        let mut payload = String::new();
        let mut sha256 = String::new();
        let mut size_kb = 0u64;
        let mut deps = Vec::new();
        let mut permissions = Vec::new();
        let mut exec = String::new();
        let mut autostart = false;
        let mut has_install_script = false;
        let mut preview = String::new();

        for line in raw.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                return Err(ManifestError::InvalidField(line.to_string()));
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "id" => id = Some(v.to_string()),
                "name" => name = Some(v.to_string()),
                "version" => version = Some(v.to_string()),
                "category" => category = v.to_string(),
                "description" => description = v.to_string(),
                "publisher" => publisher = v.to_string(),
                "source" => source = v.to_string(),
                "format" => {
                    format = PackageFormat::parse(v)
                        .ok_or_else(|| ManifestError::InvalidField(format!("format={v}")))?;
                }
                "payload" => payload = v.to_string(),
                "sha256" => sha256 = v.to_ascii_lowercase(),
                "size_kb" => {
                    size_kb = v
                        .parse()
                        .map_err(|_| ManifestError::InvalidField(format!("size_kb={v}")))?;
                }
                "deps" => {
                    deps = v
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect();
                }
                "permissions" => {
                    permissions = v
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect();
                }
                "exec" => exec = v.to_string(),
                "autostart" => autostart = v == "true",
                "install_script" => has_install_script = !v.is_empty() && v != "none" && v != "false",
                "preview" => preview = v.to_string(),
                _ => {}
            }
        }

        let id = id.ok_or(ManifestError::MissingField("id"))?;
        let name = name.ok_or(ManifestError::MissingField("name"))?;
        let version = version.ok_or(ManifestError::MissingField("version"))?;
        if !is_safe_id(&id) {
            return Err(ManifestError::InvalidField(format!("id={id}")));
        }
        if !is_safe_version(&version) {
            return Err(ManifestError::InvalidField(format!("version={version}")));
        }
        if !payload.is_empty() && !is_safe_rel_path(&payload) {
            return Err(ManifestError::UnsafePath(payload));
        }
        for d in &deps {
            if !is_safe_id(d) {
                return Err(ManifestError::InvalidField(format!("dep={d}")));
            }
        }
        if !sha256.is_empty()
            && (sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return Err(ManifestError::InvalidField("sha256 must be 64 hex chars".into()));
        }
        if exec.chars().any(|c| matches!(c, '\n' | '\r' | '\0' | ';' | '&' | '|' | '$')) {
            return Err(ManifestError::InvalidField(format!("unsafe exec={exec}")));
        }

        Ok(Self {
            id,
            name,
            version,
            category,
            description,
            publisher,
            source,
            format,
            payload,
            sha256,
            size_kb,
            deps,
            permissions,
            exec,
            autostart,
            has_install_script,
            preview,
        })
    }

    pub fn to_desktop_entry(&self) -> String {
        let exec_val = if self.exec.is_empty() {
            format!("/usr/local/share/xeno-apps/{}/app.txt", self.id)
        } else {
            self.exec.clone()
        };
        format!(
            "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={}\nCategories={};\nX-Xeno-Id={}\nX-Xeno-Version={}\nX-Xeno-Publisher={}\nX-Xeno-Source=xeno-pkg\n",
            self.name, self.description, exec_val, self.category, self.id, self.version, self.publisher
        )
    }

    pub fn to_manifest_text(&self) -> String {
        format!(
            "id={}\nname={}\nversion={}\ncategory={}\ndescription={}\npublisher={}\nsource={}\nformat={}\npayload={}\nsha256={}\nsize_kb={}\ndeps={}\npermissions={}\nexec={}\nautostart={}\npreview={}\n",
            self.id,
            self.name,
            self.version,
            self.category,
            self.description,
            self.publisher,
            self.source,
            self.format.as_str(),
            self.payload,
            self.sha256,
            self.size_kb,
            self.deps.join(","),
            self.permissions.join(","),
            self.exec,
            self.autostart,
            self.preview
        )
    }
}
