use std::collections::HashMap;
use std::sync::Arc;

use clap::Parser;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use zbus::export::ordered_stream::OrderedStreamExt;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};
use zbus::{fdo, interface, Connection, Proxy};

const MPRIS_BUS_NAME: &str = "org.mpris.MediaPlayer2._404Connect";
const MPRIS_OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
const CONNECT_OBJECT_PATH: &str = "/org/404OS/Connect";
const CONNECT_INTERFACE: &str = "org._404OS.Connect.Manager";

#[derive(Debug, Parser)]
#[command(name = "404-connect-mpris", version, about = "MPRIS2 D-Bus adapter for 404 Connect")]
struct Cli {
    #[arg(long, default_value = "org._404OS.Connect")]
    dbus_name: String,

    #[arg(long, default_value = MPRIS_BUS_NAME)]
    mpris_name: String,
}

#[derive(Debug, Clone, Default)]
struct MediaState {
    device_id: String,
    supported: bool,
    player_name: String,
    title: String,
    artist: String,
    album: String,
    playback_state: String,
    position_ms: u64,
    duration_ms: u64,
    can_play: bool,
    can_pause: bool,
    can_next: bool,
    can_previous: bool,
}

struct MprisRoot {
    state: Arc<RwLock<MediaState>>,
}

#[interface(name = "org.mpris.MediaPlayer2")]
impl MprisRoot {
    #[zbus(property)]
    async fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    async fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    async fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    async fn identity(&self) -> String {
        let st = self.state.read().await;
        if st.player_name.is_empty() {
            "404 Connect Media".to_owned()
        } else {
            format!("404 Connect ({})", st.player_name)
        }
    }

    #[zbus(property)]
    async fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    async fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }

    async fn raise(&self) -> fdo::Result<()> {
        Ok(())
    }

    async fn quit(&self) -> fdo::Result<()> {
        Ok(())
    }
}

struct MprisPlayer {
    conn: Connection,
    connect_service: String,
    state: Arc<RwLock<MediaState>>,
}

impl MprisPlayer {
    async fn send_action(&self, action: &str) -> fdo::Result<()> {
        let (dev_id, supported) = {
            let st = self.state.read().await;
            let ok = st.supported
                && match action {
                    "play" => st.can_play,
                    "pause" => st.can_pause,
                    "play_pause" => st.can_play || st.can_pause,
                    "next" => st.can_next,
                    "previous" => st.can_previous,
                    "stop" => st.can_play || st.can_pause,
                    _ => false,
                };
            (st.device_id.clone(), ok)
        };
        if !supported || dev_id.is_empty() {
            return Err(fdo::Error::NotSupported(format!(
                "media action '{action}' is not supported by remote device"
            )));
        }

        let proxy = Proxy::new(
            &self.conn,
            self.connect_service.as_str(),
            CONNECT_OBJECT_PATH,
            CONNECT_INTERFACE,
        )
        .await
        .map_err(|e| fdo::Error::Failed(e.to_string()))?;
        proxy
            .call::<_, _, ()>("SendMediaControl", &(dev_id, action))
            .await
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayer {
    async fn next(&self) -> fdo::Result<()> {
        self.send_action("next").await
    }

    async fn previous(&self) -> fdo::Result<()> {
        self.send_action("previous").await
    }

    async fn pause(&self) -> fdo::Result<()> {
        self.send_action("pause").await
    }

    async fn play_pause(&self) -> fdo::Result<()> {
        self.send_action("play_pause").await
    }

    async fn stop(&self) -> fdo::Result<()> {
        self.send_action("stop").await
    }

    async fn play(&self) -> fdo::Result<()> {
        self.send_action("play").await
    }

    #[zbus(property)]
    async fn playback_status(&self) -> String {
        let st = self.state.read().await;
        match st.playback_state.as_str() {
            "playing" => "Playing".to_owned(),
            "paused" => "Paused".to_owned(),
            _ => "Stopped".to_owned(),
        }
    }

    #[zbus(property)]
    async fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    async fn metadata(&self) -> HashMap<String, OwnedValue> {
        let st = self.state.read().await;
        let mut map = HashMap::new();
        if let Ok(path) = ObjectPath::try_from("/org/404OS/Connect/Track/Current") {
            if let Ok(val) = OwnedValue::try_from(Value::from(path)) {
                map.insert("mpris:trackid".to_owned(), val);
            }
        }
        if !st.title.is_empty() {
            if let Ok(v) = OwnedValue::try_from(Value::from(st.title.as_str())) {
                map.insert("xesam:title".to_owned(), v);
            }
        }
        if !st.artist.is_empty() {
            let artists = vec![st.artist.as_str()];
            if let Ok(v) = OwnedValue::try_from(Value::from(artists)) {
                map.insert("xesam:artist".to_owned(), v);
            }
        }
        if !st.album.is_empty() {
            if let Ok(v) = OwnedValue::try_from(Value::from(st.album.as_str())) {
                map.insert("xesam:album".to_owned(), v);
            }
        }
        if st.duration_ms > 0 {
            let us = (st.duration_ms as i64).saturating_mul(1000);
            if let Ok(v) = OwnedValue::try_from(Value::from(us)) {
                map.insert("mpris:length".to_owned(), v);
            }
        }
        map
    }

    #[zbus(property)]
    async fn position(&self) -> i64 {
        (self.state.read().await.position_ms as i64).saturating_mul(1000)
    }

    #[zbus(property)]
    async fn can_go_next(&self) -> bool {
        let st = self.state.read().await;
        st.supported && st.can_next
    }

    #[zbus(property)]
    async fn can_go_previous(&self) -> bool {
        let st = self.state.read().await;
        st.supported && st.can_previous
    }

    #[zbus(property)]
    async fn can_play(&self) -> bool {
        let st = self.state.read().await;
        st.supported && st.can_play
    }

    #[zbus(property)]
    async fn can_pause(&self) -> bool {
        let st = self.state.read().await;
        st.supported && st.can_pause
    }

    #[zbus(property)]
    async fn can_seek(&self) -> bool {
        false
    }

    #[zbus(property)]
    async fn can_control(&self) -> bool {
        let st = self.state.read().await;
        st.supported && (st.can_play || st.can_pause || st.can_next || st.can_previous)
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cli = Cli::parse();
    let client_conn = Connection::session().await?;
    let state = Arc::new(RwLock::new(MediaState::default()));

    let connect_proxy = Proxy::new(
        &client_conn,
        cli.dbus_name.as_str(),
        CONNECT_OBJECT_PATH,
        CONNECT_INTERFACE,
    )
    .await?;

    let mut media_stream = connect_proxy.receive_signal("MediaStateUpdated").await?;
    let dbus_proxy = fdo::DBusProxy::new(&client_conn).await?;
    let mut name_changes = dbus_proxy.receive_name_owner_changed().await?;

    let mut mpris_conn: Option<Connection> = None;

    info!(
        connect_service = %cli.dbus_name,
        mpris_name = %cli.mpris_name,
        "404-connect-mpris adapter ready"
    );

    if let Err(e) = sync_from_daemon(&connect_proxy, &cli, &client_conn, &state, &mut mpris_conn).await {
        debug!("initial sync from {} skipped: {e}", cli.dbus_name);
    }

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                info!("shutting down 404-connect-mpris");
                break;
            }
            maybe_sig = media_stream.next() => {
                let Some(msg) = maybe_sig else { break };
                if let Ok((
                    device_id, supported, player_name, title, artist, album,
                    playback_state, position_ms, duration_ms, can_play, can_pause, can_next, can_previous
                )) = msg.body().deserialize::<(String, bool, String, String, String, String, String, u64, u64, bool, bool, bool, bool)>() {
                    let any_ctrl = supported && (can_play || can_pause || can_next || can_previous);
                    *state.write().await = MediaState {
                        device_id,
                        supported: any_ctrl,
                        player_name,
                        title,
                        artist,
                        album,
                        playback_state,
                        position_ms,
                        duration_ms,
                        can_play,
                        can_pause,
                        can_next,
                        can_previous,
                    };
                    reconcile_mpris_conn(&cli, &client_conn, &state, &mut mpris_conn).await;
                }
            }
            maybe_owner = name_changes.next() => {
                if let Some(sig) = maybe_owner {
                    if let Ok(args) = sig.args() {
                        if args.name == cli.dbus_name.as_str() {
                            if args.new_owner.is_none() {
                                *state.write().await = MediaState::default();
                                if let Some(c) = mpris_conn.take() {
                                    drop(c);
                                    debug!("released MPRIS2 bus name after 404-connectd stopped");
                                }
                            } else {
                                if let Ok(s) = connect_proxy.receive_signal("MediaStateUpdated").await {
                                    media_stream = s;
                                }
                                let _ = sync_from_daemon(&connect_proxy, &cli, &client_conn, &state, &mut mpris_conn).await;
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

async fn sync_from_daemon(
    connect_proxy: &Proxy<'_>,
    cli: &Cli,
    client_conn: &Connection,
    state: &Arc<RwLock<MediaState>>,
    mpris_conn: &mut Option<Connection>,
) -> zbus::Result<()> {
    let devices: Vec<(String, String, String, String, i64, bool, bool, Vec<String>, String, Vec<String>)> =
        connect_proxy.call("GetDevices", &()).await?;
    let mut chosen = MediaState::default();
    for dev in devices {
        if !dev.3.eq_ignore_ascii_case("connected") {
            continue;
        }
        let m: (String, bool, String, String, String, String, String, u64, u64, bool, bool, bool, bool) =
            connect_proxy.call("GetMediaState", &(dev.0.as_str(),)).await?;
        let any_ctrl = m.1 && (m.9 || m.10 || m.11 || m.12);
        if any_ctrl {
            chosen = MediaState {
                device_id: m.0,
                supported: true,
                player_name: m.2,
                title: m.3,
                artist: m.4,
                album: m.5,
                playback_state: m.6,
                position_ms: m.7,
                duration_ms: m.8,
                can_play: m.9,
                can_pause: m.10,
                can_next: m.11,
                can_previous: m.12,
            };
            break;
        }
    }
    *state.write().await = chosen;
    reconcile_mpris_conn(cli, client_conn, state, mpris_conn).await;
    Ok(())
}

async fn reconcile_mpris_conn(
    cli: &Cli,
    client_conn: &Connection,
    state: &Arc<RwLock<MediaState>>,
    mpris_conn: &mut Option<Connection>,
) {
    let any_ctrl = {
        let s = state.read().await;
        s.supported && (s.can_play || s.can_pause || s.can_next || s.can_previous)
    };
    if any_ctrl {
        if mpris_conn.is_none() {
            match register_mpris(&cli.mpris_name, &cli.dbus_name, client_conn, state).await {
                Ok(c) => {
                    info!(mpris_name = %cli.mpris_name, "published MPRIS2 player for active Android session");
                    *mpris_conn = Some(c);
                }
                Err(e) => warn!("failed to register MPRIS2 bus name: {e}"),
            }
        } else if let Some(c) = mpris_conn.as_ref() {
            if let Ok(iface) = c.object_server().interface::<_, MprisPlayer>(MPRIS_OBJECT_PATH).await {
                let emitter = iface.signal_emitter();
                let player = iface.get().await;
                let _ = player.playback_status_changed(emitter).await;
                let _ = player.metadata_changed(emitter).await;
                let _ = player.can_play_changed(emitter).await;
                let _ = player.can_pause_changed(emitter).await;
                let _ = player.can_go_next_changed(emitter).await;
                let _ = player.can_go_previous_changed(emitter).await;
            }
        }
    } else if let Some(c) = mpris_conn.take() {
        drop(c);
        debug!("released MPRIS2 bus name (no active supported Android media session)");
    }
}

async fn register_mpris(
    mpris_name: &str,
    connect_service: &str,
    client_conn: &Connection,
    state: &Arc<RwLock<MediaState>>,
) -> zbus::Result<Connection> {
    let root = MprisRoot {
        state: Arc::clone(state),
    };
    let player = MprisPlayer {
        conn: client_conn.clone(),
        connect_service: connect_service.to_owned(),
        state: Arc::clone(state),
    };
    zbus::connection::Builder::session()?
        .name(mpris_name)?
        .serve_at(MPRIS_OBJECT_PATH, root)?
        .serve_at(MPRIS_OBJECT_PATH, player)?
        .build()
        .await
}
