//! Search and "radio" (similar tracks) via YouTube Music's internal API.
//! No login needed for either.

use anyhow::Result;
use tokio::sync::OnceCell;
use ytmapi_rs::YtMusic;
use ytmapi_rs::auth::noauth::NoAuthToken;
use ytmapi_rs::common::{VideoID, YoutubeID};
use ytmapi_rs::parse::SearchResultSong;

use crate::app::Track;

pub struct Api {
    yt: OnceCell<YtMusic<NoAuthToken>>,
}

impl Api {
    pub fn new() -> Self {
        Self { yt: OnceCell::new() }
    }

    /// Created on first use so starting the app never waits on the network.
    async fn client(&self) -> Result<&YtMusic<NoAuthToken>> {
        self.yt
            .get_or_try_init(|| async { Ok(YtMusic::new_unauthenticated().await?) })
            .await
    }

    pub async fn search(&self, query: &str) -> Result<Vec<Track>> {
        let yt = self.client().await?;
        let songs = yt.search_songs(query).await?;
        Ok(songs.into_iter().map(track_from_search).collect())
    }

    /// Tracks YouTube Music would play next after `video_id` (the seed comes
    /// first).
    pub async fn radio(&self, video_id: &str) -> Result<Vec<Track>> {
        let yt = self.client().await?;
        let tracks = yt
            .get_watch_playlist_from_video_id(VideoID::from_raw(video_id.to_string()))
            .await?;
        Ok(tracks
            .into_iter()
            .map(|t| Track {
                id: t.video_id.get_raw().to_string(),
                title: t.title,
                artist: t.author,
                album: None,
                duration: t.duration,
                cover: best_cover(&t.thumbnails),
            })
            .collect())
    }
}

fn track_from_search(s: SearchResultSong) -> Track {
    Track {
        id: s.video_id.get_raw().to_string(),
        title: s.title,
        artist: s.artist,
        album: s.album.map(|a| a.name),
        duration: s.duration,
        cover: best_cover(&s.thumbnails),
    }
}

/// The largest thumbnail on offer.
fn best_cover(thumbs: &[ytmapi_rs::common::Thumbnail]) -> Option<String> {
    thumbs.iter().max_by_key(|t| t.width * t.height).map(|t| t.url.clone())
}
