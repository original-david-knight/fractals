//! PNG export path, resolution, and artifact helpers.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use directories::UserDirs;
use image::RgbaImage;
use sha2::{Digest, Sha256};
use thiserror::Error;
use time::format_description::FormatItem;
use time::macros::format_description;
use time::{OffsetDateTime, UtcOffset};

use crate::config::{ExportResolutionPolicy, PixelDimensions};
use crate::renderer::RenderError;

const TIMESTAMP_FORMAT: &[FormatItem<'_>] =
    format_description!("[year][month][day]-[hour][minute][second]-[subsecond digits:3]");

pub const DEFAULT_EXPORT_FILE_PREFIX: &str = "fractals";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportPathPolicy {
    TimestampedPictures,
    TimestampedDirectory(PathBuf),
    ExactPath(PathBuf),
}

impl ExportPathPolicy {
    pub fn timestamped_directory(directory: impl Into<PathBuf>) -> Self {
        Self::TimestampedDirectory(directory.into())
    }

    pub fn exact_path(path: impl Into<PathBuf>) -> Self {
        Self::ExactPath(path.into())
    }

    pub fn resolve_path(&self) -> Result<PathBuf, ExportError> {
        self.resolve_path_at(current_export_timestamp())
    }

    pub fn resolve_path_at(&self, timestamp: OffsetDateTime) -> Result<PathBuf, ExportError> {
        match self {
            Self::TimestampedPictures => {
                Ok(default_pictures_directory()?.join(timestamped_png_filename_at(timestamp)?))
            }
            Self::TimestampedDirectory(directory) => {
                Ok(directory.join(timestamped_png_filename_at(timestamp)?))
            }
            Self::ExactPath(path) => Ok(path.clone()),
        }
    }

    pub fn destination_directory(&self) -> Result<Option<PathBuf>, ExportError> {
        match self {
            Self::TimestampedPictures => Ok(Some(default_pictures_directory()?)),
            Self::TimestampedDirectory(directory) => Ok(Some(directory.clone())),
            Self::ExactPath(path) => Ok(path
                .parent()
                .and_then(non_empty_path)
                .map(Path::to_path_buf)),
        }
    }
}

impl Default for ExportPathPolicy {
    fn default() -> Self {
        Self::TimestampedPictures
    }
}

pub fn default_pictures_directory() -> Result<PathBuf, ExportError> {
    if let Some(user_dirs) = UserDirs::new() {
        return Ok(pictures_directory_for_home(user_dirs.home_dir()));
    }

    if let Some(home) = std::env::var_os("HOME") {
        return Ok(pictures_directory_for_home(Path::new(&home)));
    }

    Err(ExportError::PicturesDirectoryUnavailable)
}

pub fn pictures_directory_for_home(home: impl AsRef<Path>) -> PathBuf {
    home.as_ref().join("Pictures")
}

pub fn current_export_timestamp() -> OffsetDateTime {
    OffsetDateTime::now_local()
        .or_else(|_| {
            UtcOffset::current_local_offset()
                .map(|offset| OffsetDateTime::now_utc().to_offset(offset))
        })
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
}

pub fn timestamped_png_filename_at(timestamp: OffsetDateTime) -> Result<String, ExportError> {
    let timestamp = timestamp
        .format(TIMESTAMP_FORMAT)
        .map_err(ExportError::TimestampFormat)?;

    Ok(format!("{DEFAULT_EXPORT_FILE_PREFIX}-{timestamp}.png"))
}

pub fn resolve_export_dimensions(
    policy: ExportResolutionPolicy,
    active_monitor_physical_pixels: Option<PixelDimensions>,
) -> Result<PixelDimensions, ExportError> {
    match policy {
        ExportResolutionPolicy::ActiveMonitorPhysicalPixels => {
            active_monitor_physical_pixels.ok_or(ExportError::MissingActiveMonitorPhysicalPixels)
        }
        ExportResolutionPolicy::Explicit(dimensions) => Ok(dimensions),
    }
}

pub fn ensure_export_parent_directory(path: &Path) -> Result<(), ExportError> {
    let Some(parent) = path.parent().and_then(non_empty_path) else {
        return Ok(());
    };

    fs::create_dir_all(parent).map_err(|source| ExportError::CreateDirectory {
        path: parent.to_path_buf(),
        source,
    })
}

pub fn read_rgba_png(path: impl AsRef<Path>) -> Result<DecodedPng, ExportError> {
    let path = path.as_ref();
    let image = image::ImageReader::open(path)
        .map_err(|source| ExportError::ReadPng {
            path: path.to_path_buf(),
            source,
        })?
        .decode()
        .map_err(|source| ExportError::DecodePng {
            path: path.to_path_buf(),
            source,
        })?
        .to_rgba8();
    let dimensions = PixelDimensions::new(image.width(), image.height()).map_err(|_| {
        ExportError::DecodedPngDimensions {
            path: path.to_path_buf(),
            width: image.width(),
            height: image.height(),
        }
    })?;

    Ok(DecodedPng {
        dimensions,
        pixels: image.into_raw(),
    })
}

pub fn write_rgba_png(
    path: impl AsRef<Path>,
    dimensions: PixelDimensions,
    pixels: &[u8],
) -> Result<(), ExportError> {
    let path = path.as_ref();
    ensure_export_parent_directory(path)?;
    let image = RgbaImage::from_raw(dimensions.width, dimensions.height, pixels.to_vec()).ok_or(
        ExportError::ImageBufferCreation {
            dimensions,
            actual_len: pixels.len(),
        },
    )?;
    image.save(path).map_err(|source| ExportError::WriteImage {
        path: path.to_path_buf(),
        source,
    })
}

pub fn pixel_sha256(pixels: &[u8]) -> String {
    hex::encode(Sha256::digest(pixels))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPng {
    pub dimensions: PixelDimensions,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("could not resolve ~/Pictures for default PNG export")]
    PicturesDirectoryUnavailable,

    #[error("failed to format timestamped export filename: {0}")]
    TimestampFormat(#[source] time::error::Format),

    #[error("active monitor physical pixel resolution was unavailable for default PNG export")]
    MissingActiveMonitorPhysicalPixels,

    #[error("failed to create export directory {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to build export render request: {0}")]
    RenderRequest(#[source] RenderError),

    #[error("failed to render export PNG: {0}")]
    Render(#[source] RenderError),

    #[error("failed to write export PNG {path}: {source}")]
    WriteImage {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },

    #[error("failed to write export PNG {path}: {source}")]
    WriteRenderImage {
        path: PathBuf,
        #[source]
        source: RenderError,
    },

    #[error("failed to read export PNG {path}: {source}")]
    ReadPng {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to decode export PNG {path}: {source}")]
    DecodePng {
        path: PathBuf,
        #[source]
        source: image::ImageError,
    },

    #[error("decoded PNG {path} had invalid dimensions {width}x{height}")]
    DecodedPngDimensions {
        path: PathBuf,
        width: u32,
        height: u32,
    },

    #[error("RGBA buffer for {dimensions} had invalid length {actual_len}")]
    ImageBufferCreation {
        dimensions: PixelDimensions,
        actual_len: usize,
    },
}

impl ExportError {
    pub fn status_message(&self) -> String {
        self.to_string()
    }
}

fn non_empty_path(path: &Path) -> Option<&Path> {
    if path.as_os_str().is_empty() {
        None
    } else {
        Some(path)
    }
}

impl fmt::Display for ExportPathPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimestampedPictures => f.write_str("~/Pictures timestamped PNG"),
            Self::TimestampedDirectory(directory) => {
                write!(f, "{} timestamped PNG", directory.display())
            }
            Self::ExactPath(path) => write!(f, "{}", path.display()),
        }
    }
}
