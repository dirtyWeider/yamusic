use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundRendering {
    #[default]
    AlwaysActive,
    PowerSaving,
    FocusedOnly,
}

impl BackgroundRendering {
    pub const OPTIONS: [Self; 3] = [Self::AlwaysActive, Self::PowerSaving, Self::FocusedOnly];

    pub fn label(self) -> &'static str {
        match self {
            Self::AlwaysActive => "Always active",
            Self::PowerSaving => "Power saving",
            Self::FocusedOnly => "Focused only",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundFps {
    Fps15,
    #[default]
    Fps30,
    Fps60,
}

impl BackgroundFps {
    pub const OPTIONS: [Self; 3] = [Self::Fps15, Self::Fps30, Self::Fps60];

    pub fn value(self) -> u32 {
        match self {
            Self::Fps15 => 15,
            Self::Fps30 => 30,
            Self::Fps60 => 60,
        }
    }

    fn period(self) -> Duration {
        Duration::from_nanos(1_000_000_000_u64.div_ceil(u64::from(self.value())))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizerMode {
    #[default]
    Classic,
    AudioReactive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerformanceSettings {
    pub background_rendering: BackgroundRendering,
    pub background_fps: BackgroundFps,
    pub visualizer: VisualizerMode,
    pub sensitivity: u8,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            background_rendering: Default::default(),
            background_fps: Default::default(),
            visualizer: Default::default(),
            sensitivity: 50,
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SettingsFile {
    background_rendering: BackgroundRendering,
    background_fps: u32,
    visualizer: VisualizerMode,
    sensitivity: Option<u8>,
}

impl PerformanceSettings {
    pub fn config_path() -> Option<PathBuf> {
        ProjectDirs::from("", "", env!("CARGO_PKG_NAME"))
            .map(|dirs| dirs.config_dir().join("settings.json"))
    }

    pub fn load(path: &Path) -> Self {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Self::default(),
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "Could not read settings");
                return Self::default();
            }
        };

        match serde_json::from_reader::<_, SettingsFile>(io::BufReader::new(file)) {
            Ok(settings) => Self {
                visualizer: settings.visualizer,
                sensitivity: settings
                    .sensitivity
                    .unwrap_or(Self::default().sensitivity)
                    .min(100),
                background_rendering: settings.background_rendering,
                background_fps: BackgroundFps::OPTIONS
                    .into_iter()
                    .find(|fps| fps.value() == settings.background_fps)
                    .unwrap_or_default(),
            },
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "Could not parse settings");
                Self::default()
            }
        }
    }

    pub fn save(self, path: &Path) -> io::Result<()> {
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(
            file.as_file_mut(),
            &SettingsFile {
                visualizer: self.visualizer,
                sensitivity: Some(self.sensitivity),
                background_rendering: self.background_rendering,
                background_fps: self.background_fps.value(),
            },
        )?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }

    pub fn visualizer_enabled(self, focused: bool) -> bool {
        focused || self.background_rendering != BackgroundRendering::FocusedOnly
    }

    pub fn background_frame_due(self, elapsed: Duration) -> bool {
        self.background_period()
            .is_some_and(|period| elapsed >= period)
    }

    pub fn background_period(self) -> Option<Duration> {
        match self.background_rendering {
            BackgroundRendering::AlwaysActive => Some(self.background_fps.period()),
            BackgroundRendering::PowerSaving => Some(Duration::from_millis(100)),
            BackgroundRendering::FocusedOnly => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_modes_control_rendering_and_visualizer_independently_of_focus() {
        for (mode, period, visualizer_enabled) in [
            (
                BackgroundRendering::AlwaysActive,
                Some(BackgroundFps::Fps30.period()),
                true,
            ),
            (
                BackgroundRendering::PowerSaving,
                Some(Duration::from_millis(100)),
                true,
            ),
            (BackgroundRendering::FocusedOnly, None, false),
        ] {
            let settings = PerformanceSettings {
                background_rendering: mode,
                ..PerformanceSettings::default()
            };
            assert_eq!(settings.background_period(), period);
            assert_eq!(settings.visualizer_enabled(false), visualizer_enabled);
            assert!(settings.visualizer_enabled(true));
        }
    }

    #[test]
    fn fps_period_rounds_up_to_enforce_the_cap() {
        assert_eq!(
            BackgroundFps::Fps15.period(),
            Duration::from_nanos(66_666_667)
        );
        assert_eq!(
            BackgroundFps::Fps30.period(),
            Duration::from_nanos(33_333_334)
        );
        assert_eq!(
            BackgroundFps::Fps60.period(),
            Duration::from_nanos(16_666_667)
        );
    }

    #[test]
    fn frequent_events_cannot_exceed_the_background_frame_rate() {
        for fps in BackgroundFps::OPTIONS {
            let settings = PerformanceSettings {
                background_fps: fps,
                ..PerformanceSettings::default()
            };
            let mut last_frame = Duration::ZERO;
            let mut frames = 0;
            for event in 1..=10_000 {
                let now = Duration::from_micros(event * 100);
                if settings.background_frame_due(now - last_frame) {
                    assert!(now - last_frame >= fps.period());
                    last_frame = now;
                    frames += 1;
                }
            }
            assert_eq!(frames, fps.value() - 1);
        }
    }

    #[test]
    fn settings_round_trip_and_replace_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("yamusic").join("settings.json");
        for (background_rendering, background_fps) in BackgroundRendering::OPTIONS
            .into_iter()
            .zip(BackgroundFps::OPTIONS)
        {
            let settings = PerformanceSettings {
                background_rendering,
                background_fps,
                visualizer: VisualizerMode::AudioReactive,
                sensitivity: 85,
            };
            settings.save(&path).unwrap();
            assert_eq!(PerformanceSettings::load(&path), settings);
        }
    }

    #[test]
    fn missing_invalid_and_partial_settings_use_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        assert_eq!(
            PerformanceSettings::load(&path),
            PerformanceSettings::default()
        );

        for contents in ["{", "{}", r#"{"background_fps":42}"#] {
            fs::write(&path, contents).unwrap();
            assert_eq!(
                PerformanceSettings::load(&path),
                PerformanceSettings::default()
            );
        }

        fs::write(&path, r#"{"background_rendering":"power_saving"}"#).unwrap();
        assert_eq!(
            PerformanceSettings::load(&path),
            PerformanceSettings {
                background_rendering: BackgroundRendering::PowerSaving,
                ..PerformanceSettings::default()
            }
        );
    }
}
