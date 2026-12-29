// Source: core/src/mindustry/ui/FileChooser.java
use super::Bundle;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct FileChooserParams {
    pub open: bool,
    pub allow_multiple: bool,
    pub title: Option<String>,
    pub file_name: Option<String>,
    pub extensions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct FileChooserRequest {
    pub open: bool,
    pub allow_multiple: bool,
    pub title: String,
    pub file_name: String,
    pub extensions: Vec<String>,
    /// FileChooser.export defers the writer through UI.loadAnd. On iOS it
    /// uses the original name rather than the sanitized save-dialog name.
    pub export_name: Option<String>,
}

pub struct FileChooser;
impl FileChooser {
    pub fn open(extensions: impl IntoIterator<Item = impl Into<String>>) -> FileChooserParams {
        FileChooserParams {
            open: true,
            allow_multiple: false,
            title: None,
            file_name: None,
            extensions: extensions.into_iter().map(Into::into).collect(),
        }
    }
    pub fn save(extensions: impl IntoIterator<Item = impl Into<String>>) -> FileChooserParams {
        FileChooserParams {
            open: false,
            allow_multiple: false,
            title: None,
            file_name: None,
            extensions: extensions.into_iter().map(Into::into).collect(),
        }
    }
    pub fn export_request(
        name: &str,
        extension: &str,
        bundle: &Bundle,
    ) -> Result<FileChooserRequest, String> {
        let file_name = if name.ends_with(&format!(".{extension}")) {
            name.to_owned()
        } else {
            format!("{name}.{extension}")
        };
        let mut request = Self::save([extension]).name(file_name).submit(bundle)?;
        request.export_name = Some(name.to_owned());
        Ok(request)
    }
    /// iOS writes to this real local path before Platform.shareFile; it does not open a save chooser.
    pub fn ios_export_path(
        local_directory: &std::path::Path,
        name: &str,
        extension: &str,
    ) -> PathBuf {
        local_directory.join(format!("{name}.{extension}"))
    }
}
impl FileChooserParams {
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
    pub fn extensions(mut self, extensions: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.extensions = extensions.into_iter().map(Into::into).collect();
        self
    }
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
    fn checked(self, bundle: &Bundle) -> Result<FileChooserRequest, String> {
        if self.extensions.is_empty() {
            return Err("Extension types must be defined.".into());
        }
        let title = match self.title {
            None => bundle
                .get(if self.open { "open" } else { "save" })
                .expect("FileChooser localized title exists")
                .to_owned(),
            Some(title) => bundle.resolve(&title).to_owned(),
        };
        let file_name = self
            .file_name
            .unwrap_or_else(|| format!("file.{}", self.extensions[0]));
        Ok(FileChooserRequest {
            open: self.open,
            allow_multiple: self.allow_multiple,
            title,
            file_name: sanitize_filename(&file_name),
            extensions: self.extensions,
            export_name: None,
        })
    }
    pub fn submit(self, bundle: &Bundle) -> Result<FileChooserRequest, String> {
        self.checked(bundle)
    }
    pub fn submit_multi(mut self, bundle: &Bundle) -> Result<FileChooserRequest, String> {
        self.allow_multiple = true;
        let request = self.checked(bundle)?;
        if !request.open {
            return Err(
                "Saving in a file chooser with multiple choices does not make sense.".into(),
            );
        }
        Ok(request)
    }
}
impl FileChooserRequest {
    pub fn handle_choose_result(&self, files: Vec<PathBuf>) -> Vec<PathBuf> {
        if self.allow_multiple {
            files
        } else {
            files.into_iter().take(1).collect()
        }
    }
    /// Native DesktopLauncher fixes a selected save extension after selection.
    pub fn native_result(&self, mut files: Vec<PathBuf>) -> Vec<PathBuf> {
        if !self.open {
            if let Some(file) = files.first_mut() {
                let matches =
                    file.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|extension| {
                            self.extensions
                                .iter()
                                .any(|allowed| allowed.eq_ignore_ascii_case(extension))
                        });
                if !matches {
                    replace_extension(file, &self.extensions[0]);
                }
            }
        }
        self.handle_choose_result(files)
    }
}

/// Fi.nameWithoutExtension removes the final dot even for names such as `.save`.
pub(super) fn replace_extension(path: &mut PathBuf, extension: &str) {
    let name = path.file_name().unwrap().to_string_lossy();
    let stem = match name.rfind('.') {
        Some(index) => &name[..index],
        None => &name,
    };
    let replacement = format!("{stem}.{extension}");
    path.set_file_name(replacement);
}

/// Arc Strings.sanitizeFilename: Windows reserved basenames plus the exact forbidden character set.
pub fn sanitize_filename(name: &str) -> String {
    if name == "." {
        return "_".into();
    }
    if name == ".." {
        return "__".into();
    }
    let base = name.split('.').next().unwrap().to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "AUX" | "PRN" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    let mut output = String::new();
    if reserved {
        output.push('_');
    }
    output.extend(name.chars().map(|character| {
        if matches!(
            character,
            '\0' | '/' | '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\'
        ) {
            '_'
        } else {
            character
        }
    }));
    output
}
