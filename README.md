# YaMusic

A terminal-based client for Yandex Music (unofficial). Not affiliated with Yandex in any way. Feature-complete for day to day use, but still a WIP.

<table>
<td><p align="center">My Wave</p><img src="https://github.com/user-attachments/assets/9f2c9541-8cbd-4e38-a003-3ba9d0d9391f" width="600"/></td>
<td><p align="center">Lyrics</p><img src="https://github.com/user-attachments/assets/0665f5b2-fabf-4d03-9d34-54073bfbfec5" width="600"/></td>
<td><p align="center">Equalizer</p><img src="https://github.com/user-attachments/assets/f7d8a64a-0e18-49d8-8c9c-8fa539485a3f" width="600"/></td>

</tr>
</table>

<div align="center">
  <div><a href="https://discord.gg/hjQddDzeVb"><img src="https://discord.com/api/guilds/1481504972464979992/widget.png?style=banner2" alt="yamusic"/></a></div>
</div>

## Disclaimer

**yamusic** is an open-source project created for educational purposes. It makes use of unofficial and undocumented APIs that are not meant for public use. Use at your own risk.

## Personal server (Navidrome)

Run Navidrome on the machine with your music. The example mounts the music folder read-only and stores the index and users in a Docker volume.

```bash
MUSIC_DIR=/srv/music docker compose -f deploy/compose.yaml up -d
```

The example binds to loopback. From another computer, keep an SSH tunnel open with `ssh -N -L 4533:127.0.0.1:4533 user@your-server`. Open http://127.0.0.1:4533, create the initial administrator, then create a regular listener account and let the library scan finish. For direct remote access use an HTTPS reverse proxy.

On the playback computer, run the following in Bash with this build of yamusic. Enter the listener password when prompted.

```bash
export YAMUSIC_SERVER_URL=http://127.0.0.1:4533
export YAMUSIC_SERVER_USER=listener
read -rsp 'Navidrome password: ' YAMUSIC_SERVER_PASSWORD
echo
YAMUSIC_SERVER_PASSWORD="$YAMUSIC_SERVER_PASSWORD" yamusic --server
unset YAMUSIC_SERVER_PASSWORD
```

**Server** loads track metadata in pages at startup using Subsonic `search3` with an empty query. Restart to pick up library changes. Press **/** to filter, **Enter** to accept the selection and **Enter** again to play. **Ctrl+B** returns to Server. **Ctrl+S** saves a local copy. No Yandex login is required.

The server must support salted token authentication and raw streams with byte ranges. Use compatible audio files such as MP3 or FLAC. The first version provides a track list with artist and album names. Server playlists, artwork and favorites are not synced.

## Offline playback

While online, press **Ctrl+S** on a track in Search, Favorites, a playlist, an album, an artist page or the queue. On My Wave or Settings this saves the playing track. Wait for the confirmation before quitting.

Press **6** to open **Saved**, then **Enter** to play. **Ctrl+R** removes the selected local copy, leaving Favorites unchanged. Saved tracks take priority over streaming. Run `yamusic --offline` to open Saved without signing in. The local library belongs to the OS user and is shared across their Yandex accounts. On Linux it lives under `$XDG_DATA_HOME/yamusic/saved` (normally `~/.local/share/yamusic/saved`). Covers and lyrics are not downloaded.

## Visualization

Press **5** and select **Visualizer** with the arrow keys. Use **←/→** to switch between **Classic** (default) and **Audio Reactive**, then press **2** to view the cloud. Settings are saved automatically.

Audio Reactive uses a 2048-point FFT. Bass expands the cloud, midrange changes its shape, treble brightens the edges and sudden increases in energy trigger a short pulse. **Sensitivity** ranges from 0 to 100% in 5% steps. At 0% the cloud keeps moving without reacting to audio. Start at 50%.

### Background rendering

Open **Settings** with **5**. When the terminal loses focus, **Always active** uses the selected background FPS, **Power saving** keeps My Wave animated at up to 10 FPS, and **Focused only** suspends drawing until focus returns.

## Installation

```bash
cargo install yamusic
```

## Features

- **Cross-platform**
- **Fast & Lightweight** (≈0.2–0.5% CPU on a Pentium)
- **GPU-Accelerated, Reactive Audio Visualizations**
- **Buffered Streaming Playback**
- **Efficient Track Preloading**
- **Modal Keymaps**
- **Synced Lyrics**
- **My Wave Stations**
- **Fuzzy Search**
- **Toast Notifications**

## Keymaps

yamusic uses a modal approach to keyboard shortcuts.

### UI Navigation
- `1` - Go to Search
- `2` - Go to Home
- `3` - Go to Liked Tracks
- `4` - Go to Playlists
- `Tab` / `Shift+Tab` - Cycle between UI tabs
- `Esc` - Go back / Dismiss overlay

## View Navigation
- `j` / `k` - Move down / up
- `gg` / `G` - Go to top / bottom
- `/` - Search within current view
- `Enter` - Play selected track or open selected item

### Playback Controls
- `Space` - Toggle Play/Pause
- `.` / `,` - Next / Previous track
- `+` / `-` - Volume Up / Down
- `m` - Toggle Mute
- `s` - Toggle Shuffle
- `r` - Cycle Repeat modes
- `>` / `<` - Seek Forward / Backward (10s)

### Action Prefixes
Some actions require a sequence of keys:

#### `v` (View/Library Actions)
- `v` + `f` - Like the entire current view (playlist, artist, album, etc.)
- `v` + `d` - Dislike the entire current view
- `v` + `q` - Queue all tracks in view
- `v` + `n` - Play all tracks in view next
- `v` + `w` - Start a Wave based on this view

#### `q` (Queue Management)
- `q` + `a` - Add selected to queue
- `q` + `n` - Play selected next
- `q` + `d` - Remove selected from queue
- `q` + `c` - Clear the queue

#### `c` (Context Actions)
- `c` + `f` - Like the currently playing track
- `c` + `d` - Dislike the currently playing track
- `c` + `w` - Start a Wave from the current track

#### `g` (Go/Jump)
- `g` + `q` - Open Queue
- `g` + `y` - Open Lyrics
- `g` + `e` - Open Effects
- `g` + `t` - Open Theme Picker

### Selection Actions
- `f` - Like selected track
- `d` - Dislike selected track
- `w` - Start "My Wave" from selected track
- `Ctrl+c` - Quit

### My Wave View
- `w` - Customize and start a "My Wave" station

## Acknowledgements

- [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/)
- [Dattorro Effect Design](https://ccrma.stanford.edu/~dattorro/EffectDesignPart1.pdf)
