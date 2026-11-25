//
// Copyright 2026 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

use std::{fmt::Debug, time::Duration};

use anyhow::Result;

use crate::{
    common::{CallConfig, DeviceId},
    core::{
        call::Call,
        connection::{Connection, ConnectionType},
        platform::Platform,
    },
    webrtc::{
        media::{AudioTrack, VideoSink, VideoTrack},
        peer_connection_factory::{IceServers, PeerConnectionFactory, RffiPeerConnectionKind},
        peer_connection_observer::PeerConnectionObserver,
    },
};

/// The local outgoing media tracks for a 1:1 call.
#[derive(Clone)]
pub struct LocalMedia {
    pub outgoing_audio_track: AudioTrack,
    pub outgoing_video_track: Option<VideoTrack>,
}

impl Debug for LocalMedia {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalMedia")
            .field("has_video", &self.outgoing_video_track.is_some())
            .finish()
    }
}

/// ICE and transport configuration for a 1:1 call.
#[derive(Clone, Debug)]
pub struct IceConfig {
    /// When set, all traffic is forced through a relay so the local IP is never
    /// revealed to the remote peer.
    pub hide_ip: bool,
    pub ice_servers: IceServers,
}

impl IceConfig {
    /// The kind of `PeerConnection` this configuration calls for.
    fn peer_connection_kind(&self) -> RffiPeerConnectionKind {
        if self.hide_ip {
            RffiPeerConnectionKind::Relayed
        } else {
            RffiPeerConnectionKind::Direct
        }
    }
}

/// An instance of [`Endpoint`] contains [`CallManager`]-wide resources. It outlives every
/// [`Connection`] and every group call [`Client`] created from it. It is designed to live
/// in [`crate::core::call_manager::CallManager`].
#[derive(Debug, Clone)]
pub struct Endpoint {
    direct_peer_connection_factory: PeerConnectionFactory,
    group_peer_connection_factory: Option<PeerConnectionFactory>,
}

/// Parameters that get passed to [`Endpoint::create_connection`].
pub struct CreateDirectConnectionParams<'a, T: Platform> {
    pub call: &'a Call<T>,
    pub remote_device_id: DeviceId,
    pub connection_type: ConnectionType,
    pub call_config: CallConfig,
    pub audio_levels_interval: Option<Duration>,
    pub video_sink: Option<Box<dyn VideoSink>>,
    pub local_media: LocalMedia,
    pub ice_config: IceConfig,
}

impl Endpoint {
    pub fn new(
        direct_peer_connection_factory: PeerConnectionFactory,
        group_peer_connection_factory: Option<PeerConnectionFactory>,
    ) -> Self {
        Self {
            direct_peer_connection_factory,
            group_peer_connection_factory,
        }
    }

    /// This method returns whatever [`Endpoint::direct_call_peer_connection_factory`] returns.
    pub fn peer_connection_factory(&mut self) -> &mut PeerConnectionFactory {
        self.direct_call_peer_connection_factory()
    }

    /// Return the peer connection factory used in direct call contexts.
    pub fn direct_call_peer_connection_factory(&mut self) -> &mut PeerConnectionFactory {
        &mut self.direct_peer_connection_factory
    }

    /// Return the peer connection factory used in group call contexts. If no group call factory
    /// was provided at this [`Endpoint`]'s construction time, the direct call peer connection
    /// factory is returned.
    pub fn group_call_peer_connection_factory(&mut self) -> &mut PeerConnectionFactory {
        self.group_peer_connection_factory
            .as_mut()
            .unwrap_or(&mut self.direct_peer_connection_factory)
    }

    /// Create the `Connection` and its `PeerConnection`.
    /// Note: shared by every platform
    pub fn create_connection<T: Platform>(
        &self,
        params: CreateDirectConnectionParams<T>,
    ) -> Result<Connection<T>> {
        let CreateDirectConnectionParams {
            call,
            remote_device_id,
            connection_type,
            call_config,
            audio_levels_interval,
            video_sink,
            local_media,
            ice_config,
        } = params;

        let connection = Connection::new(
            call.clone(),
            remote_device_id,
            connection_type,
            call_config,
            audio_levels_interval,
            local_media.clone(),
            ice_config.clone(),
            video_sink.clone(),
        )?;

        let want_frames = video_sink.is_some();
        let pc_observer = PeerConnectionObserver::new(
            connection.get_connection_ptr()?,
            false,
            want_frames,
            want_frames,
        )?;

        let call_config = connection.call_config();

        let pc = self.direct_peer_connection_factory.create_peer_connection(
            pc_observer,
            ice_config.peer_connection_kind(),
            &call_config.audio_jitter_buffer_config,
            call_config.audio_rtcp_report_interval_ms,
            &ice_config.ice_servers,
            local_media.outgoing_audio_track,
            local_media.outgoing_video_track,
        )?;

        pc.set_audio_playout_enabled(false);
        pc.set_audio_recording_enabled(false);

        connection.set_peer_connection(pc)?;

        Ok(connection)
    }
}
