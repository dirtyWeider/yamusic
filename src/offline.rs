//! Local library for this OS user. Publish audio and metadata together.
use crate::http::ApiService;
use color_eyre::eyre::{Result, ensure, eyre};
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use yandex_music::model::track::Track;

#[derive(Deserialize)]
pub struct Saved {
    pub track: Track,
    pub codec: String,
    pub bitrate: u32,
    bytes: u64,
}

fn root() -> Result<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", env!("CARGO_PKG_NAME"))
        .ok_or_else(|| eyre!("No data directory"))?;
    Ok(dirs.data_local_dir().join("saved"))
}

fn folder(base: &Path, id: &str) -> Result<PathBuf> {
    ensure!(
        !id.is_empty()
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
        "Invalid track ID"
    );
    Ok(base.join(id))
}

fn read(dir: &Path) -> Result<Saved> {
    let item: Saved = serde_json::from_slice(&fs::read(dir.join("track.json"))?)?;
    ensure!(
        dir.file_name() == Some(item.track.id.as_ref())
            && item.bytes > 0
            && fs::metadata(dir.join("audio"))?.len() == item.bytes,
        "Incomplete saved track"
    );
    Ok(item)
}

pub fn lookup(id: &str) -> Option<(Saved, PathBuf)> {
    let dir = folder(&root().ok()?, id).ok()?;
    Some((read(&dir).ok()?, dir.join("audio")))
}

pub fn tracks() -> Result<Vec<Track>> {
    let base = root()?;
    if !base.try_exists()? {
        return Ok(vec![]);
    }
    let mut tracks: Vec<_> = fs::read_dir(base)?
        .flatten()
        .filter_map(|e| read(&e.path()).ok().map(|s| s.track))
        .collect();
    tracks.sort_by(|a, b| a.title.cmp(&b.title).then(a.id.cmp(&b.id)));
    Ok(tracks)
}

pub fn remove(id: &str) -> Result<()> {
    let dir = folder(&root()?, id)?;
    for name in ["track.json", "audio"] {
        match fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    fs::remove_dir(dir)?;
    Ok(())
}

// The API's Track implements Deserialize only. Keep the fields used for local playback.
fn metadata(track: &Track, codec: &str, bitrate: u32, bytes: u64) -> serde_json::Value {
    let artists: Vec<_> = track
        .artists
        .iter()
        .map(|a| json!({"id":a.id,"name":a.name}))
        .collect();
    json!({"codec":codec,"bitrate":bitrate,"bytes":bytes,"track":{
        "id":track.id,"realId":track.real_id,"title":track.title,"artists":artists,
        "durationMs":track.duration.map(|d|d.as_millis() as u64),"available":true,
        "version":track.version,"explicit":track.explicit
    }})
}

pub async fn save(api: &ApiService, track: Track) -> Result<()> {
    let base = root()?;
    let dir = folder(&base, &track.id)?;
    ensure!(!dir.try_exists()?, "Track already saved");
    let (url, codec, bitrate) = api.fetch_track_url(track.id.clone()).await?;
    tokio::task::spawn_blocking(move || -> Result<()> {
        fs::create_dir_all(&base)?;
        let tmp = tempfile::tempdir_in(&base)?;
        let path = tmp.path().join("audio");
        let mut response = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(180))
            .build()?
            .get(url)
            .send()?
            .error_for_status()?;
        ensure!(
            response.status() == reqwest::StatusCode::OK,
            "Incomplete response"
        );
        let expected = response.content_length();
        let mut file = fs::File::create(&path)?;
        let bytes = io::copy(&mut response, &mut file)?;
        file.flush()?;
        drop(file);
        ensure!(
            bytes > 0 && expected.is_none_or(|n| n == bytes),
            "Incomplete download"
        );
        rodio::Decoder::try_from(fs::File::open(&path)?)?;
        let info = serde_json::to_vec(&metadata(&track, &codec, bitrate, bytes))?;
        let _: Saved = serde_json::from_slice(&info)?;
        fs::write(tmp.path().join("track.json"), info)?;
        fs::rename(tmp.path(), dir)?;
        Ok(())
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_paths_outside_library() {
        for id in ["", "..", "../42", "/tmp", r"..\42"] {
            assert!(folder(Path::new("saved"), id).is_err());
        }
    }

    #[test]
    fn restores_metadata_and_rejects_truncated_audio() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let track: Track = serde_json::from_value(
            json!({"id":"42","realId":"42","title":"Тест","artists":[{"id":"7","name":"Artist"}],"durationMs":12345}),
        )?;
        let dir = folder(temp.path(), &track.id)?;
        fs::create_dir(&dir)?;
        fs::write(
            dir.join("track.json"),
            serde_json::to_vec(&metadata(&track, "mp3", 192, 5))?,
        )?;
        fs::write(dir.join("audio"), b"12345")?;
        let saved = read(&dir)?;
        assert_eq!(saved.track.title, track.title);
        assert_eq!(saved.track.artists, track.artists);
        assert_eq!(saved.track.duration, track.duration);
        fs::write(dir.join("audio"), b"12")?;
        assert!(read(&dir).is_err());
        Ok(())
    }

    #[test]
    fn plays_local_mp3_without_a_network_or_sound_device() -> Result<()> {
        use crate::audio::progress::TrackProgress;
        use std::sync::Arc;
        // MPEG-1 Layer III, 128 kbps, 44.1 kHz, silent stereo frames.
        let mut frame = vec![0; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0]);
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("audio");
        fs::write(&path, frame.repeat(16))?;
        let progress = Arc::new(TrackProgress::new());
        let session = crate::stream::create_local_session(path, "mp3".into(), progress.clone())?;
        assert_eq!(progress.get_buffered_ratio(), 1.0);
        assert_eq!(session.source.take(4096).count(), 4096);
        Ok(())
    }
}
