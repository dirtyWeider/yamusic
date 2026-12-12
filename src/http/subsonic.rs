//! Subsonic 1.16.1 library and original-format streaming (Navidrome).
use color_eyre::eyre::{Result, ensure, eyre};
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;
use std::{collections::HashMap, env, time::Duration};
use yandex_music::model::track::Track;

pub struct Server {
    base: Url,
    user: String,
    password: String,
    pub tracks: Vec<Track>,
    songs: HashMap<String, Song>,
}

#[derive(Deserialize)]
struct Song {
    id: String,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    duration: Option<f64>,
    suffix: Option<String>,
    #[serde(rename = "bitRate")]
    bitrate: Option<u32>,
}

impl Server {
    pub fn from_env() -> Result<Self> {
        let var = |name: &str| {
            env::var(name)
                .ok()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| eyre!("Set {name} for --server"))
        };
        Self::new(
            &var("YAMUSIC_SERVER_URL")?,
            var("YAMUSIC_SERVER_USER")?,
            var("YAMUSIC_SERVER_PASSWORD")?,
        )
    }

    fn new(base: &str, user: String, password: String) -> Result<Self> {
        let base = Url::parse(base)?;
        ensure!(
            matches!(base.scheme(), "http" | "https")
                && base.host().is_some()
                && base.username().is_empty()
                && base.password().is_none()
                && base.query().is_none()
                && base.fragment().is_none(),
            "Expected an HTTP(S) server URL without credentials, query or fragment"
        );
        Ok(Self {
            base,
            user,
            password,
            tracks: vec![],
            songs: HashMap::new(),
        })
    }

    fn request(&self, method: &str) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .unwrap()
            .pop_if_empty()
            .push("rest")
            .push(method);
        let salt = format!("{:032x}", rand::random::<u128>());
        let token = format!("{:x}", md5::compute(format!("{}{salt}", self.password)));
        url.query_pairs_mut().extend_pairs([
            ("u", self.user.as_str()),
            ("t", &token),
            ("s", &salt),
            ("v", "1.16.1"),
            ("c", "yamusic"),
            ("f", "json"),
        ]);
        url
    }

    fn track(&self, song: &Song) -> Result<Track> {
        let id = format!(
            "sub-{:x}",
            md5::compute(serde_json::to_vec(&(
                &self.base.as_str(),
                &self.user,
                &song.id
            ))?)
        );
        let artists: Vec<_> = song
            .artist
            .iter()
            .map(|name| json!({"name":name}))
            .collect();
        let albums: Vec<_> = song
            .album
            .iter()
            .map(|title| json!({"title":title}))
            .collect();
        let track: Track = serde_json::from_value(json!({
            "id":id,"realId":song.id,"title":song.title,"artists":artists,
            "durationMs":song.duration.map(|d|(d*1000.) as u64),"available":true,
            "trackSource":"subsonic","albums":albums
        }))?;
        Ok(track)
    }

    pub async fn load(mut self) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;

        let mut offset = 0;
        loop {
            let mut url = self.request("search3.view");
            url.query_pairs_mut().extend_pairs([
                ("query", ""),
                ("artistCount", "0"),
                ("albumCount", "0"),
                ("songCount", "500"),
                ("songOffset", &offset.to_string()),
            ]);
            let response = client
                .get(url)
                .send()
                .await
                .map_err(|e| e.without_url())?
                .error_for_status()
                .map_err(|e| e.without_url())?;
            let body: serde_json::Value = response.json().await.map_err(|e| e.without_url())?;
            let result = &body["subsonic-response"];
            ensure!(
                result["status"] == "ok",
                "Server rejected library request (code {}). Check credentials and Subsonic support.",
                result["error"]["code"]
            );
            let songs = &result["searchResult3"]["song"];
            if songs.is_null() {
                break;
            }
            let songs: Vec<Song> = serde_json::from_value(songs.clone())?;
            if songs.is_empty() {
                break;
            }
            offset += songs.len();
            let before = self.tracks.len();
            for song in songs {
                let track = self.track(&song)?;
                if self.songs.insert(track.id.clone(), song).is_none() {
                    self.tracks.push(track);
                }
            }
            ensure!(self.tracks.len() > before, "Server ignored songOffset");
        }
        Ok(self)
    }

    pub fn stream(&self, id: &str) -> Result<(String, String, u32)> {
        let song = self
            .songs
            .get(id)
            .ok_or_else(|| eyre!("Unknown server track"))?;
        let mut url = self.request("stream.view");
        url.query_pairs_mut()
            .append_pair("id", &song.id)
            .append_pair("format", "raw");
        Ok((
            url.into(),
            song.suffix.clone().unwrap_or_default(),
            song.bitrate.unwrap_or_default(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signs_stream_and_keeps_server_ids_separate() -> Result<()> {
        let mut server = Server::new(
            "https://example.org/music/",
            "user".into(),
            "demo-password".into(),
        )?;
        let song: Song = serde_json::from_value(
            json!({"id":"a&b","title":"Demo","artist":"Artist","album":"Album","duration":12.5,"suffix":"mp3","bitRate":128}),
        )?;
        let track = server.track(&song)?;
        assert_eq!(track.duration, Some(Duration::from_millis(12500)));
        assert_eq!(track.albums[0].title.as_deref(), Some("Album"));
        let other = Server::new(
            "https://example.net/",
            "user".into(),
            "demo-password".into(),
        )?;
        assert_ne!(other.track(&song)?.id, track.id);
        server.songs.insert(track.id.clone(), song);
        let (url, codec, rate) = server.stream(&track.id)?;
        assert_eq!((codec.as_str(), rate), ("mp3", 128));
        assert!(!url.contains("demo-password"));
        let url = Url::parse(&url)?;
        assert_eq!(url.path(), "/music/rest/stream.view");
        let params: HashMap<_, _> = url.query_pairs().collect();
        assert_eq!(params["id"], "a&b");
        assert_eq!(
            params["t"],
            format!(
                "{:x}",
                md5::compute(format!("demo-password{}", params["s"]))
            )
        );
        Ok(())
    }
}
