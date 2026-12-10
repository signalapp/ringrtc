//
// Copyright 2019-2021 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    convert::TryFrom,
    fmt::Formatter,
    sync::{
        Arc, LazyLock, Mutex, Once,
        atomic::AtomicBool,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use neon::{
    prelude::*,
    types::{JsBigInt, JsDate, buffer::TypedArray},
};
use rand::rand_core::UnwrapErr;
use strum::IntoDiscriminant;

use crate::{
    common::{CallConfig, CallId, CallMediaType, DataMode, DeviceId, Result},
    core::{
        assets::AssetHandle,
        call_manager::{CallManager, CreateCallLinkCallParams, CreateGroupCallParams, SvcConfig},
        call_summary::{CallSummary, MediaQualityStats, QualityStats},
        endpoint::{IceConfig, LocalMedia},
        group_call::{self, GroupId, SignalingMessageUrgency},
        signaling,
        util::minmax,
    },
    lite::{
        call_links::{
            self, CallLinkDeleteRequest, CallLinkRestrictions, CallLinkRootKey, CallLinkState,
            CallLinkUpdateRequest, Empty,
        },
        http,
        sfu::{self, DemuxId, GroupMember, PeekArgs, PeekInfo, UserId},
    },
    native::{
        CallState, CallStateHandler, GroupUpdate, GroupUpdateHandler, NativeCallContext,
        NativePlatform, PeerId, RejectReason, SignalingSender,
    },
    webrtc::{
        media::{AudioTrack, VideoFrame, VideoPixelFormat, VideoSink, VideoSource, VideoTrack},
        peer_connection::AudioLevel,
        peer_connection_factory::{
            self as pcf, AudioDevice, AudioDeviceList, AudioDeviceObserver, DefaultAudioDevice,
            IceServer, IceServers, PeerConnectionFactory, SetAudioWarmup,
        },
        peer_connection_observer::NetworkRoute,
    },
};

const ENABLE_LOGGING: bool = true;

// Limits on (non-screenshare) video that gets sent. If the captured video exceeds these limits, it
// will be adapted to fit within the limits.
const MAX_VIDEO_WIDTH: u16 = 960;
const MAX_VIDEO_HEIGHT: u16 = 720;
const MAX_VIDEO_FPS: u8 = 30;

const GROUP_CALL_MAX_VIDEO_WIDTH: u16 = 640;
const GROUP_CALL_MAX_VIDEO_HEIGHT: u16 = 480;

/// A structure for packing the contents of log messages.
pub struct LogMessage {
    level: i8,
    file: String,
    line: u32,
    message: String,
}

// We store the log messages in a queue to be given to JavaScript when it processes events so
// it can show the messages in the console.
// We could report these as Events, but then logging during event processing would cause
// the event handler to be rescheduled over and over.
static LOG: Log = Log;
static LOG_MESSAGES: LazyLock<Mutex<Vec<LogMessage>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static CURRENT_EVENT_REPORTER: LazyLock<Mutex<Option<EventReporter>>> =
    LazyLock::new(|| Mutex::new(None));

struct Log;

impl log::Log for Log {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Debug
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            let message = LogMessage {
                level: record.level() as i8,
                file: record.file().unwrap().to_string(),
                line: record.line().unwrap(),
                message: record.args().to_string(),
            };

            match CURRENT_EVENT_REPORTER.lock() {
                Ok(reporter) => {
                    if let Some(ref reporter) = *reporter {
                        {
                            let mut messages = LOG_MESSAGES.lock().expect("lock log messages");
                            messages.push(message);
                        }
                        reporter.report()
                    }
                }
                Err(e) => {
                    // The reporter panicked previously. At this point it might not be safe to log.
                    eprintln!("error: could not log to JavaScript: {}", e);
                    eprintln!(
                        "note: message contents: {}:{}: {}",
                        message.file, message.line, message.message
                    );
                }
            }
        }
    }

    fn flush(&self) {}
}

#[derive(Debug, Clone)]
pub struct AudioCallbackSettle {
    success: bool,
    audio_device: Option<AudioDevice>,
}

// When JavaScript processes events, we want everything to go through a common queue that
// combines all the things we want to "push" to it.
// (Well, everything except log messages.  See above as to why).
pub enum Event {
    // The JavaScript should send the following signaling message to the given
    // PeerId in context of the given CallId.  If the DeviceId is None, then
    // broadcast to all devices of that PeerId.
    SendSignaling(PeerId, Option<DeviceId>, CallId, signaling::Message),
    // The JavaScript should send the following opaque call message to the
    // given recipient UUID.
    SendCallMessage {
        recipient_id: UserId,
        message: Vec<u8>,
        urgency: group_call::SignalingMessageUrgency,
    },
    // The JavaScript should send the following opaque call message to all
    // other members of the given group or a subset of members specified
    // by recipients, if not empty, using multi-recipient sealed sender.
    SendCallMessageToGroup {
        group_id: GroupId,
        message: Vec<u8>,
        urgency: group_call::SignalingMessageUrgency,
        recipients_override: Vec<UserId>,
    },
    // The JavaScript should send the following opaque call message to all
    // specified recipients, if not empty, using multi-recipient sealed sender
    // and the provided endorsements
    SendCallMessageToAdhocGroup {
        message: Vec<u8>,
        urgency: group_call::SignalingMessageUrgency,
        expiration: u64,
        recipients_to_endorsements: HashMap<UserId, Vec<u8>>,
    },
    // The call with the given remote PeerId has changed state.
    // We assume only one call per remote PeerId at a time.
    CallState(PeerId, CallId, CallState),
    // The state of the remote audio (whether enabled or not) changed.
    // Like call state, we ID the call by PeerId and assume there is only one.
    RemoteAudioStateChange(PeerId, bool),
    // The state of the remote video (whether enabled or not) changed.
    // Like call state, we ID the call by PeerId and assume there is only one.
    RemoteVideoStateChange(PeerId, bool),
    // Whether the remote is sharing its screen or not changed.
    // Like call state, we ID the call by PeerId and assume there is only one.
    RemoteSharingScreenChange(PeerId, bool),
    // The group call has an update.
    GroupUpdate(GroupUpdate),
    // A call link request has completed.
    CallLinkResponse {
        request_id: u32,
        result: std::result::Result<CallLinkState, http::ResponseStatus>,
    },
    // An empty response has completed.
    EmptyResponse {
        request_id: u32,
        result: std::result::Result<Empty, http::ResponseStatus>,
    },
    // JavaScript should initiate an HTTP request.
    SendHttpRequest {
        request_id: u32,
        request: http::Request,
    },
    // The network route changed for a 1:1 call
    NetworkRouteChange(PeerId, NetworkRoute),
    AudioLevels {
        peer_id: PeerId,
        captured_level: AudioLevel,
        received_level: AudioLevel,
    },
    LowBandwidthForVideo {
        peer_id: PeerId,
        recovered: bool,
    },
    OutputDeviceChanged(AudioDeviceList),
    InputDeviceChanged(AudioDeviceList),
    SettlePlaybackStart(AudioCallbackSettle),
    SettleAudioPromise {
        success: bool,
        audio_device: Option<AudioDevice>,
        request_id: u32,
    },
    SettleRecordingStart(AudioCallbackSettle),
}

/// Wraps a [`std::sync::mpsc::Sender`] with a callback to report new events.
#[derive(Clone)]
struct EventReporter {
    sender: Sender<Event>,
    report: Arc<dyn Fn() + Send + Sync>,
}

impl EventReporter {
    fn new(sender: Sender<Event>, report: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            sender,
            report: Arc::new(report),
        }
    }

    fn send(&self, event: Event) -> Result<()> {
        self.sender.send(event)?;
        self.report();
        Ok(())
    }

    fn report(&self) {
        (self.report)();
    }
}

impl SignalingSender for EventReporter {
    fn send_signaling(
        &self,
        recipient_id: &str,
        call_id: CallId,
        receiver_device_id: Option<DeviceId>,
        msg: signaling::Message,
    ) -> Result<()> {
        self.send(Event::SendSignaling(
            recipient_id.to_string(),
            receiver_device_id,
            call_id,
            msg,
        ))
    }

    fn send_call_message(
        &self,
        recipient_id: UserId,
        message: Vec<u8>,
        urgency: SignalingMessageUrgency,
    ) -> Result<()> {
        self.send(Event::SendCallMessage {
            recipient_id,
            message,
            urgency,
        })
    }

    fn send_call_message_to_group(
        &self,
        group_id: GroupId,
        message: Vec<u8>,
        urgency: group_call::SignalingMessageUrgency,
        recipients_override: HashSet<UserId>,
    ) -> Result<()> {
        self.send(Event::SendCallMessageToGroup {
            group_id,
            message,
            urgency,
            recipients_override: recipients_override.into_iter().collect::<Vec<_>>(),
        })
    }

    fn send_call_message_to_adhoc_group(
        &self,
        message: Vec<u8>,
        urgency: group_call::SignalingMessageUrgency,
        expiration: u64,
        recipients_to_endorsements: HashMap<UserId, Vec<u8>>,
    ) -> Result<()> {
        self.send(Event::SendCallMessageToAdhocGroup {
            message,
            urgency,
            expiration,
            recipients_to_endorsements,
        })
    }
}

impl CallStateHandler for EventReporter {
    fn handle_call_state(
        &self,
        remote_peer_id: &str,
        call_id: CallId,
        call_state: CallState,
    ) -> Result<()> {
        self.send(Event::CallState(
            remote_peer_id.to_string(),
            call_id,
            call_state,
        ))
    }

    fn handle_network_route(
        &self,
        remote_peer_id: &str,
        network_route: NetworkRoute,
    ) -> Result<()> {
        self.send(Event::NetworkRouteChange(
            remote_peer_id.to_string(),
            network_route,
        ))
    }

    fn handle_remote_audio_state(&self, remote_peer_id: &str, enabled: bool) -> Result<()> {
        self.send(Event::RemoteAudioStateChange(
            remote_peer_id.to_string(),
            enabled,
        ))
    }

    fn handle_remote_video_state(&self, remote_peer_id: &str, enabled: bool) -> Result<()> {
        self.send(Event::RemoteVideoStateChange(
            remote_peer_id.to_string(),
            enabled,
        ))
    }

    fn handle_remote_sharing_screen(&self, remote_peer_id: &str, enabled: bool) -> Result<()> {
        self.send(Event::RemoteSharingScreenChange(
            remote_peer_id.to_string(),
            enabled,
        ))
    }

    fn handle_audio_levels(
        &self,
        remote_peer_id: &str,
        captured_level: AudioLevel,
        received_level: AudioLevel,
    ) -> Result<()> {
        self.send(Event::AudioLevels {
            peer_id: remote_peer_id.to_string(),
            captured_level,
            received_level,
        })
    }

    fn handle_low_bandwidth_for_video(&self, remote_peer_id: &str, recovered: bool) -> Result<()> {
        self.send(Event::LowBandwidthForVideo {
            peer_id: remote_peer_id.to_string(),
            recovered,
        })
    }
}

impl http::Delegate for EventReporter {
    fn send_request(&self, request_id: u32, request: http::Request) {
        let _ = self.send(Event::SendHttpRequest {
            request_id,
            request,
        });
    }
}

impl GroupUpdateHandler for EventReporter {
    fn handle_group_update(&self, update: GroupUpdate) -> Result<()> {
        self.send(Event::GroupUpdate(update))?;
        Ok(())
    }
}

pub struct ElectronAudioDeviceObserver {
    event_reporter: EventReporter,
}
impl AudioDeviceObserver for ElectronAudioDeviceObserver {
    fn output_changed(&self, devices: AudioDeviceList) {
        if let Err(e) = self
            .event_reporter
            .send(Event::OutputDeviceChanged(devices))
        {
            error!("Failed to report output device change! {}", e);
        }
    }

    fn input_changed(&self, devices: AudioDeviceList) {
        if let Err(e) = self.event_reporter.send(Event::InputDeviceChanged(devices)) {
            error!("Failed to report input device change! {}", e);
        }
    }

    fn settle_start_playback_via_callback(&self, success: bool, audio_device: Option<AudioDevice>) {
        if let Err(e) = self
            .event_reporter
            .send(Event::SettlePlaybackStart(AudioCallbackSettle {
                success,
                audio_device,
            }))
        {
            error!("Failed to report start playback result: {e}");
        }
    }

    fn settle_promise(&self, success: bool, audio_device: Option<AudioDevice>, request_id: u32) {
        if let Err(e) = self.event_reporter.send(Event::SettleAudioPromise {
            success,
            audio_device,
            request_id,
        }) {
            error!("Failed to report audio promise result: {e}");
        }
    }

    fn settle_start_recording_via_callback(
        &self,
        success: bool,
        audio_device: Option<AudioDevice>,
    ) {
        if let Err(e) = self
            .event_reporter
            .send(Event::SettleRecordingStart(AudioCallbackSettle {
                success,
                audio_device,
            }))
        {
            error!("Failed to report start recording result: {e}");
        }
    }
}

impl std::fmt::Debug for ElectronAudioDeviceObserver {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("ElectronAudioDeviceObserver")
    }
}

pub struct CallEndpoint {
    call_manager: CallManager<NativePlatform>,
    events_receiver: Receiver<Event>,
    event_reporter: EventReporter,
    incoming_video_sink: Box<LastFramesVideoSink>,
    outgoing_video_source: VideoSource,
    outgoing_audio_track: AudioTrack,
    outgoing_video_track: VideoTrack,
    // NOTE: This creates a reference cycle, since the JS-side NativeCallManager has a reference
    // to the CallEndpoint box. Since we use the NativeCallManager as a singleton, though, this
    // isn't a problem in practice (except maybe for tests).
    // If Neon ever adds a Weak type, we should use that instead.
    // See https://github.com/neon-bindings/neon/issues/674.
    js_object: Arc<Root<JsObject>>,

    most_recent_overlarge_frame_dimensions: (u32, u32),
}

impl CallEndpoint {
    fn new<'a>(
        cx: &mut impl Context<'a>,
        js_object: Handle<'a, JsObject>,
        field_trial_string: &str,
    ) -> Result<Self> {
        // Set up a channel for events and logs.
        let (events_sender, events_receiver) = channel::<Event>();
        let event_reported = Arc::new(AtomicBool::new(false));
        let js_object = Arc::new(Root::new(cx, &*js_object));
        let js_object_weak = Arc::downgrade(&js_object);
        let mut js_channel = cx.channel();
        js_channel.unref(cx); // Don't keep Node alive just for this channel.
        let event_reporter = EventReporter::new(events_sender, move || {
            // First check to see if an event has been reported recently.
            // We aren't using this for synchronizing any other memory state,
            // so Relaxed is good enough.
            if event_reported.swap(true, std::sync::atomic::Ordering::Relaxed) {
                return;
            }

            // Then signal the event through the JavaScript channel.
            // Ignore any failures; maybe we're resetting the CallEndpoint,
            // or in the process of quitting the app.
            if let Some(js_object) = js_object_weak.upgrade() {
                let event_reported_for_callback = event_reported.clone();
                let _ = js_channel.try_send(move |mut cx| {
                    // We aren't using this for synchronizing any other memory state,
                    // so Relaxed is good enough.
                    // But we have to do it before the items are actually processed,
                    // because otherwise a new event could come in *during* the processing.
                    event_reported_for_callback.store(false, std::sync::atomic::Ordering::Relaxed);

                    let result = cx.try_catch(|cx| {
                        let observer = js_object.as_ref().to_inner(cx);
                        let method_name = "processEvents";
                        let method = observer.get::<JsFunction, _, _>(cx, method_name)?;
                        method.call(cx, observer, [])?;
                        Ok(())
                    });
                    match result {
                        Ok(_) => {}
                        Err(e) => {
                            error!(
                                "{}",
                                e.to_string(&mut cx)
                                    .map(|s| s.value(&mut cx))
                                    .unwrap_or_else(|_| "[failed to stringify]".to_string())
                            );
                        }
                    }
                    Ok(())
                });
            }
        });

        {
            let event_reporter_for_logging = &mut *CURRENT_EVENT_REPORTER
                .lock()
                .expect("lock event reporter for logging");
            *event_reporter_for_logging = Some(event_reporter.clone());
        }

        // Relevant for both group calls and 1:1 calls
        let peer_connection_factory = PeerConnectionFactory::new(
            &pcf::AudioConfig::default(),
            false,
            field_trial_string,
            Some(Box::new(ElectronAudioDeviceObserver {
                event_reporter: event_reporter.clone(),
            })),
        )?;

        let outgoing_audio_track = peer_connection_factory.create_outgoing_audio_track()?;
        outgoing_audio_track.set_enabled(false);
        let outgoing_video_source = peer_connection_factory.create_outgoing_video_source()?;
        let outgoing_video_track =
            peer_connection_factory.create_outgoing_video_track(&outgoing_video_source)?;
        outgoing_video_track.set_enabled(false);
        let incoming_video_sink = Box::<LastFramesVideoSink>::default();

        // After initializing logs, log the backend in use.
        let backend = peer_connection_factory.audio_backend();
        info!("audio_device_module using cubeb backend {:?}", backend);

        // Only relevant for 1:1 calls
        let signaling_sender = Box::new(event_reporter.clone());
        let should_assume_messages_sent = false; // Use async notification from app to send next message.
        let state_handler = Box::new(event_reporter.clone());

        // Only relevant for group calls
        let http_client = http::DelegatingClient::new(event_reporter.clone());
        let group_handler = Box::new(event_reporter.clone());

        let platform = NativePlatform::new(
            signaling_sender,
            should_assume_messages_sent,
            state_handler,
            group_handler,
        );

        let call_manager = CallManager::new(platform, http_client, peer_connection_factory, None)?;

        Ok(Self {
            call_manager,
            events_receiver,
            event_reporter,
            incoming_video_sink,
            outgoing_video_source,
            outgoing_audio_track,
            outgoing_video_track,
            js_object,
            most_recent_overlarge_frame_dimensions: (0, 0),
        })
    }
}

#[derive(Clone, Default)]
struct LastFramesVideoSink {
    last_frame_by_demux_id: Arc<Mutex<HashMap<u32, VideoFrame>>>,
}

impl VideoSink for LastFramesVideoSink {
    fn on_video_frame(&self, demux_id: DemuxId, frame: VideoFrame) {
        self.last_frame_by_demux_id
            .lock()
            .unwrap()
            .insert(demux_id, frame);
    }

    fn box_clone(&self) -> Box<dyn VideoSink> {
        Box::new(self.clone())
    }
}

impl LastFramesVideoSink {
    fn pop(&self, demux_id: u32) -> Option<VideoFrame> {
        self.last_frame_by_demux_id
            .lock()
            .unwrap()
            .remove(&demux_id)
    }

    fn clear(&self) {
        self.last_frame_by_demux_id.lock().unwrap().clear();
    }
}

fn get_id_arg(cx: &mut FunctionContext, i: usize) -> u64 {
    let obj = cx.argument::<JsBigInt>(i).expect("Get id argument");
    obj.to_u64(cx).expect("bigint")
}

fn create_id_arg<'a>(cx: &mut FunctionContext<'a>, id: u64) -> Handle<'a, JsValue> {
    JsBigInt::from_u64(cx, id).as_value(cx)
}

fn to_js_peek_info<'a>(
    cx: &mut FunctionContext<'a>,
    peek_info: PeekInfo,
) -> JsResult<'a, JsObject> {
    let PeekInfo {
        devices,
        pending_devices: _pending_devices,
        creator,
        era_id,
        max_devices,
        call_link_state: _call_link_state,
        ..
    } = &peek_info;

    let js_devices = JsArray::new(cx, devices.len());
    for (i, device) in devices.iter().enumerate() {
        let js_device = cx.empty_object();
        let js_demux_id = cx.number(device.demux_id);
        js_device.set(cx, "demuxId", js_demux_id)?;
        if let Some(user_id) = &device.user_id {
            let js_user_id = JsUint8Array::from_slice(cx, user_id.as_slice())?;
            js_device.set(cx, "userId", js_user_id)?;
        }
        js_devices.set(cx, i as u32, js_device)?;
    }

    let js_creator: Handle<JsValue> = match creator {
        Some(creator) => JsUint8Array::from_slice(cx, creator.as_slice())?.upcast(),
        None => cx.undefined().upcast(),
    };
    let era_id: Handle<JsValue> = match era_id {
        None => cx.undefined().upcast(),
        Some(id) => cx.string(id).upcast(),
    };
    let max_devices: Handle<JsValue> = match max_devices {
        None => cx.undefined().upcast(),
        Some(max_devices) => cx.number(*max_devices).upcast(),
    };
    let device_count_including_pending_devices: Handle<JsValue> = cx
        .number(peek_info.device_count_including_pending_devices() as u32)
        .upcast();
    let device_count_excluding_pending_devices: Handle<JsValue> =
        cx.number(peek_info.devices.len() as u32).upcast();

    let pending_users = peek_info.unique_pending_users();
    let js_pending_users = JsArray::new(cx, pending_users.len());
    for (i, user_id) in pending_users.iter().enumerate() {
        let js_user_id = JsUint8Array::from_slice(cx, user_id.as_slice())?;
        js_pending_users.set(cx, i as u32, js_user_id)?;
    }
    let js_call_link_state = to_js_call_link_state(cx, peek_info.call_link_state.as_ref())?;

    let js_info = cx.empty_object();
    js_info.set(cx, "devices", js_devices)?;
    js_info.set(cx, "creator", js_creator)?;
    js_info.set(cx, "eraId", era_id)?;
    js_info.set(cx, "maxDevices", max_devices)?;
    js_info.set(
        cx,
        "deviceCountIncludingPendingDevices",
        device_count_including_pending_devices,
    )?;
    js_info.set(
        cx,
        "deviceCountExcludingPendingDevices",
        device_count_excluding_pending_devices,
    )?;
    // For backwards compatibility.
    js_info.set(cx, "deviceCount", device_count_including_pending_devices)?;
    js_info.set(cx, "pendingUsers", js_pending_users)?;
    js_info.set(cx, "callLinkState", js_call_link_state)?;
    Ok(js_info)
}

fn to_js_call_link_state<'a>(
    cx: &mut FunctionContext<'a>,
    state: Option<&CallLinkState>,
) -> JsResult<'a, JsValue> {
    match state {
        Some(state) => {
            let state_object = cx.empty_object();
            let js_name = cx.string(&state.name);
            state_object.set(cx, "name", js_name)?;
            let js_revoked = cx.boolean(state.revoked);
            state_object.set(cx, "revoked", js_revoked)?;
            let js_restrictions = cx.number(match state.restrictions {
                CallLinkRestrictions::None => 0,
                CallLinkRestrictions::AdminApproval => 1,
                CallLinkRestrictions::Unknown => -1,
            });
            state_object.set(cx, "rawRestrictions", js_restrictions)?;
            let js_expiration = cx
                .date(
                    state
                        .expiration
                        .duration_since(std::time::SystemTime::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as f64,
                )
                .or_else(|e| cx.throw_range_error(e.to_string()))?;
            state_object.set(cx, "expiration", js_expiration)?;
            let root_key = JsUint8Array::from_slice(cx, state.root_key.as_slice())?;
            state_object.set(cx, "rootKey", root_key)?;
            Ok(state_object.upcast())
        }
        None => Ok(cx.undefined().upcast()),
    }
}

fn to_js_media_quality_stats<'a>(
    cx: &mut FunctionContext<'a>,
    media_quality_stats: &MediaQualityStats,
) -> JsResult<'a, JsObject> {
    let media_quality_stats_object = cx.empty_object();

    if let Some(rtt_median) = media_quality_stats.rtt_median {
        let rtt_median = cx.number(rtt_median);
        media_quality_stats_object.set(cx, "rttMedianMillis", rtt_median)?;
    }
    if let Some(jitter_median_send) = media_quality_stats.jitter_median_send {
        let jitter_median_send = cx.number(jitter_median_send);
        media_quality_stats_object.set(cx, "jitterMedianSendMillis", jitter_median_send)?;
    }
    if let Some(jitter_median_recv) = media_quality_stats.jitter_median_recv {
        let jitter_median_recv = cx.number(jitter_median_recv);
        media_quality_stats_object.set(cx, "jitterMedianRecvMillis", jitter_median_recv)?;
    }
    if let Some(packet_loss_fraction_send) = media_quality_stats.packet_loss_fraction_send {
        let packet_loss_fraction_send = cx.number(packet_loss_fraction_send);
        media_quality_stats_object.set(cx, "packetLossFractionSend", packet_loss_fraction_send)?;
    }
    if let Some(packet_loss_fraction_recv) = media_quality_stats.packet_loss_fraction_recv {
        let packet_loss_fraction_recv = cx.number(packet_loss_fraction_recv);
        media_quality_stats_object.set(cx, "packetLossFractionRecv", packet_loss_fraction_recv)?;
    }

    Ok(media_quality_stats_object)
}

fn to_js_quality_stats<'a>(
    cx: &mut FunctionContext<'a>,
    quality_stats: &QualityStats,
) -> JsResult<'a, JsObject> {
    let quality_stats_object = cx.empty_object();

    if let Some(rtt_median_connection) = quality_stats.rtt_median_connection {
        let rtt_median_connection = cx.number(rtt_median_connection);
        quality_stats_object.set(cx, "rttMedianConnectionMillis", rtt_median_connection)?;
    }
    let audio_stats = to_js_media_quality_stats(cx, &quality_stats.audio_stats)?;
    quality_stats_object.set(cx, "audioStats", audio_stats)?;
    let video_stats = to_js_media_quality_stats(cx, &quality_stats.video_stats)?;
    quality_stats_object.set(cx, "videoStats", video_stats)?;

    Ok(quality_stats_object)
}

fn to_js_call_summary<'a>(
    cx: &mut FunctionContext<'a>,
    summary: CallSummary,
) -> JsResult<'a, JsObject> {
    let summary_object = cx.empty_object();

    if let Some(call_id_hash) = summary.call_id_hash.as_ref() {
        let call_id_hash = JsUint8Array::from_slice(cx, call_id_hash)?;
        summary_object.set(cx, "callIdHash", call_id_hash)?;
    }
    let start_time = cx.number(summary.start_time);
    summary_object.set(cx, "startTime", start_time)?;
    let end_time = cx.number(summary.end_time);
    summary_object.set(cx, "endTime", end_time)?;
    let quality_stats_object = to_js_quality_stats(cx, &summary.quality_stats)?;
    summary_object.set(cx, "qualityStats", quality_stats_object)?;
    if let Some(raw_stats) = summary.raw_stats.as_ref() {
        let raw_stats = JsUint8Array::from_slice(cx, raw_stats)?;
        summary_object.set(cx, "rawStats", raw_stats)?;
    }
    if let Some(raw_stats_text) = summary.raw_stats_text.as_ref() {
        let raw_stats_text = cx.string(raw_stats_text);
        summary_object.set(cx, "rawStatsText", raw_stats_text)?;
    }
    let call_end_reason_text = cx.string(&summary.call_end_reason_text);
    summary_object.set(cx, "callEndReasonText", call_end_reason_text)?;
    let is_survey_candidate = cx.boolean(summary.is_survey_candidate);
    summary_object.set(cx, "isSurveyCandidate", is_survey_candidate)?;

    Ok(summary_object)
}

static CALL_ENDPOINT_PROPERTY_KEY: &str = "__call_endpoint_addr";

fn with_call_endpoint<T>(cx: &mut FunctionContext, body: impl FnOnce(&mut CallEndpoint) -> T) -> T {
    let endpoint = cx
        .this::<JsObject>()
        .expect("this is an object")
        .get::<JsBox<RefCell<CallEndpoint>>, _, _>(cx, CALL_ENDPOINT_PROPERTY_KEY)
        .expect("has endpoint");
    let mut endpoint = endpoint.borrow_mut();
    body(&mut endpoint)
}

impl Finalize for CallEndpoint {
    fn finalize<'a, C: Context<'a>>(self, cx: &mut C) {
        self.js_object.finalize(cx)
    }
}

#[allow(non_snake_case)]
fn createCallEndpoint(mut cx: FunctionContext) -> JsResult<JsValue> {
    let js_call_manager = cx.argument::<JsObject>(0)?;
    let field_trial_string = cx.argument::<JsString>(1)?.value(&mut cx);

    if ENABLE_LOGGING {
        let is_first_time_initializing_logger = log::set_logger(&LOG).is_ok();
        if is_first_time_initializing_logger {
            #[cfg(debug_assertions)]
            log::set_max_level(log::LevelFilter::Debug);

            #[cfg(not(debug_assertions))]
            log::set_max_level(log::LevelFilter::Info);

            // Show WebRTC logs via application Logger while debugging.
            #[cfg(debug_assertions)]
            crate::webrtc::logging::set_logger(log::LevelFilter::Debug);

            #[cfg(not(debug_assertions))]
            crate::webrtc::logging::set_logger(log::LevelFilter::Warn);
        }
    }

    debug!("JsCallManager()");

    let endpoint = CallEndpoint::new(&mut cx, js_call_manager, &field_trial_string)
        .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.boxed(RefCell::new(endpoint)).upcast())
}

#[allow(non_snake_case)]
fn setSelfUuid(mut cx: FunctionContext) -> JsResult<JsValue> {
    debug!("JsCallManager.setSelfUuid()");

    let uuid = cx.argument::<JsUint8Array>(0)?.as_slice(&cx).to_vec();

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.set_self_uuid(uuid)?;
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn addAsset(mut cx: FunctionContext) -> JsResult<JsValue> {
    debug!("JsCallManager.addAsset()");

    let asset_group = cx.argument::<JsString>(0)?.value(&mut cx);
    let file_path = cx
        .argument_opt(1)
        .and_then(|v| v.downcast::<JsString, _>(&mut cx).ok())
        .map(|s| s.value(&mut cx));
    let content = cx
        .argument_opt(2)
        .and_then(|v| v.downcast::<JsUint8Array, _>(&mut cx).ok())
        .map(|buf| buf.as_slice(&cx).to_vec());

    let handle = match (file_path, content) {
        (_, Some(bytes)) => AssetHandle::Content(bytes),
        (Some(path), _) => AssetHandle::FilePath(path),
        _ => return cx.throw_error("addAsset requires either a filePath or content"),
    };

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.add_asset(&asset_group, handle)
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn createOutgoingCall(mut cx: FunctionContext) -> JsResult<JsValue> {
    let peer_id = cx.argument::<JsString>(0)?.value(&mut cx) as PeerId;
    let video_enabled = cx.argument::<JsBoolean>(1)?.value(&mut cx);
    let local_device_id = cx.argument::<JsNumber>(2)?.value(&mut cx) as DeviceId;

    let media_type = if video_enabled {
        CallMediaType::Video
    } else {
        CallMediaType::Audio
    };

    debug!(
        "JsCallManager.call({}, {}, {})",
        peer_id, media_type, local_device_id
    );

    let call_id = CallId::random();
    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .create_outgoing_call(peer_id, call_id, media_type, local_device_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(create_id_arg(&mut cx, call_id.as_u64()))
}

#[allow(non_snake_case)]
fn cancelGroupRing(mut cx: FunctionContext) -> JsResult<JsValue> {
    debug!("JsCallManager.cancelGroupRing()");

    let group_id = cx.argument::<JsUint8Array>(0)?.as_slice(&cx).to_vec();
    let ring_id = cx
        .argument::<JsString>(1)?
        .value(&mut cx)
        .parse::<i64>()
        .or_else(|_| cx.throw_error("invalid serial number"))?;
    let reason_or_null = cx.argument::<JsValue>(2)?;
    let reason = match reason_or_null.downcast::<JsNull, _>(&mut cx) {
        Ok(_) => None,
        Err(_) => {
            // By checking 'null' first, we get an error message that mentions 'number'.
            let reason = reason_or_null
                .downcast_or_throw::<JsNumber, _>(&mut cx)?
                .value(&mut cx);
            Some(
                group_call::RingCancelReason::try_from(reason as i32)
                    .or_else(|err| cx.throw_error(err.to_string()))?,
            )
        }
    };

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .cancel_group_ring(group_id, ring_id.into(), reason)?;
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn proceed(mut cx: FunctionContext) -> JsResult<JsValue> {
    let call_id = CallId::new(get_id_arg(&mut cx, 0));
    let js_ice_servers = cx.argument::<JsArray>(1)?;
    let hide_ip = cx.argument::<JsBoolean>(2)?.value(&mut cx);
    let js_call_config = cx.argument::<JsObject>(3)?;
    let audio_levels_interval_millis = cx.argument::<JsNumber>(4)?.value(&mut cx) as u64;

    let data_mode = js_call_config
        .get::<JsNumber, _, _>(&mut cx, "dataMode")?
        .value(&mut cx) as i32;
    let dred_duration = js_call_config
        .get::<JsNumber, _, _>(&mut cx, "dredDuration")?
        .value(&mut cx) as u8;
    let enable_vp9_encode = js_call_config
        .get::<JsBoolean, _, _>(&mut cx, "enableVp9Encode")?
        .value(&mut cx);
    let enable_vp9_decode = js_call_config
        .get::<JsBoolean, _, _>(&mut cx, "enableVp9Decode")?
        .value(&mut cx);
    let stats_interval_secs = js_call_config
        .get_opt::<JsNumber, _, _>(&mut cx, "statsIntervalSecs")?
        .map(|n| n.value(&mut cx) as u16);

    info!("proceed(): callId: {}, hideIp: {}", call_id, hide_ip);
    let mut ice_servers = Vec::new();
    for i in 0..js_ice_servers.len(&mut cx) {
        let obj = js_ice_servers.get::<JsObject, _, _>(&mut cx, i)?;
        let username = obj
            .get_opt::<JsString, _, _>(&mut cx, "username")?
            .map_or("".to_string(), |handle| handle.value(&mut cx));
        let password: String = obj
            .get_opt::<JsString, _, _>(&mut cx, "password")?
            .map_or("".to_string(), |handle| handle.value(&mut cx));
        let hostname = obj
            .get_opt::<JsString, _, _>(&mut cx, "hostname")?
            .map_or("".to_string(), |handle| handle.value(&mut cx));
        let js_ice_server_urls = obj
            .get_opt::<JsArray, _, _>(&mut cx, "urls")?
            .expect("ice urls");

        let mut ice_server_urls = Vec::with_capacity(js_ice_server_urls.len(&mut cx) as usize);
        for i in 0..js_ice_server_urls.len(&mut cx) {
            let url: String = js_ice_server_urls
                .get::<JsString, _, _>(&mut cx, i)?
                .value(&mut cx);
            info!("  server: {}", url);
            ice_server_urls.push(url);
        }

        let ice_server = IceServer::new(username, password, hostname, ice_server_urls);
        ice_servers.push(ice_server);
    }

    let audio_levels_interval = if audio_levels_interval_millis == 0 {
        None
    } else {
        Some(Duration::from_millis(audio_levels_interval_millis))
    };

    with_call_endpoint(&mut cx, |endpoint| {
        let app_call_context = NativeCallContext;
        let local_media = LocalMedia {
            outgoing_audio_track: endpoint.outgoing_audio_track.clone(),
            outgoing_video_track: Some(endpoint.outgoing_video_track.clone()),
        };
        let ice_config = IceConfig {
            hide_ip,
            ice_servers: IceServers::new(ice_servers),
        };
        endpoint.outgoing_video_track.set_content_hint(false);
        // This should be cleared at with "call concluded", but just in case
        // we'll clear here as well.
        endpoint.incoming_video_sink.clear();
        endpoint.outgoing_video_source.adapt_output_format(
            MAX_VIDEO_WIDTH,
            MAX_VIDEO_HEIGHT,
            MAX_VIDEO_FPS,
        );
        let mut call_config = CallConfig::default()
            .with_data_mode(DataMode::from_i32(data_mode))
            .with_dred_duration(dred_duration)
            .with_enable_vp9_encode(enable_vp9_encode)
            .with_enable_vp9_decode(enable_vp9_decode);
        if let Some(secs) = stats_interval_secs {
            call_config = call_config.with_stats_interval_secs(secs);
        }
        endpoint.call_manager.proceed(
            call_id,
            app_call_context,
            call_config,
            audio_levels_interval,
            local_media,
            ice_config,
            Some(endpoint.incoming_video_sink.clone()),
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn accept(mut cx: FunctionContext) -> JsResult<JsValue> {
    let call_id = CallId::new(get_id_arg(&mut cx, 0));
    debug!("JsCallManager.accept({})", call_id);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.accept_call(call_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn ignore(mut cx: FunctionContext) -> JsResult<JsValue> {
    let call_id = CallId::new(get_id_arg(&mut cx, 0));
    debug!("JsCallManager.ignore({})", call_id);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.drop_call(call_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn hangup(mut cx: FunctionContext) -> JsResult<JsValue> {
    debug!("JsCallManager.hangup()");

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.hangup();
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn signalingMessageSent(mut cx: FunctionContext) -> JsResult<JsValue> {
    let call_id = CallId::new(get_id_arg(&mut cx, 0));
    debug!("JsCallManager.signalingMessageSent({})", call_id);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.message_sent(call_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn signalingMessageSendFailed(mut cx: FunctionContext) -> JsResult<JsValue> {
    let call_id = CallId::new(get_id_arg(&mut cx, 0));
    debug!("JsCallManager.signalingMessageSendFailed({})", call_id);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.message_send_failure(call_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn updateDataMode(mut cx: FunctionContext) -> JsResult<JsValue> {
    debug!("JsCallManager.updateDataMode()");
    let data_mode = cx.argument::<JsNumber>(0)?.value(&mut cx) as i32;

    with_call_endpoint(&mut cx, |endpoint| {
        if let Ok(active_connection) = endpoint.call_manager.active_connection() {
            active_connection.update_data_mode(DataMode::from_i32(data_mode))?;
        }
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedOffer(mut cx: FunctionContext) -> JsResult<JsValue> {
    let peer_id = cx.argument::<JsString>(0)?.value(&mut cx) as PeerId;
    let sender_device_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DeviceId;
    let receiver_device_id = cx.argument::<JsNumber>(2)?.value(&mut cx) as DeviceId;
    let age_sec = cx.argument::<JsNumber>(3)?.value(&mut cx) as u64;
    let call_id = CallId::new(get_id_arg(&mut cx, 4));
    let offer_type = cx.argument::<JsNumber>(5)?.value(&mut cx) as i32;
    let opaque = cx.argument::<JsUint8Array>(6)?.as_slice(&cx).to_vec();
    let sender_identity_key = cx.argument::<JsUint8Array>(7)?.as_slice(&cx).to_vec();
    let receiver_identity_key = cx.argument::<JsUint8Array>(8)?.as_slice(&cx).to_vec();

    let call_media_type = match offer_type {
        1 => CallMediaType::Video,
        _ => CallMediaType::Audio, // TODO: Do something better.  Default matches are evil.
    };

    with_call_endpoint(&mut cx, |endpoint| {
        let offer = signaling::Offer::new(call_media_type, opaque)?;

        endpoint.call_manager.received_offer(
            peer_id,
            call_id,
            signaling::ReceivedOffer {
                offer,
                age: Duration::from_secs(age_sec),
                sender_device_id,
                receiver_device_id,
                sender_identity_key,
                receiver_identity_key,
            },
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedAnswer(mut cx: FunctionContext) -> JsResult<JsValue> {
    let peer_id = cx.argument::<JsString>(0)?.value(&mut cx) as PeerId;
    let sender_device_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DeviceId;
    let call_id = CallId::new(get_id_arg(&mut cx, 2));
    let opaque = cx.argument::<JsUint8Array>(3)?.as_slice(&cx).to_vec();
    let sender_identity_key = cx.argument::<JsUint8Array>(4)?.as_slice(&cx).to_vec();
    let receiver_identity_key = cx.argument::<JsUint8Array>(5)?.as_slice(&cx).to_vec();

    with_call_endpoint(&mut cx, |endpoint| {
        let answer = signaling::Answer::new(opaque)?;
        endpoint.call_manager.received_answer(
            peer_id,
            call_id,
            signaling::ReceivedAnswer {
                answer,
                sender_device_id,
                sender_identity_key,
                receiver_identity_key,
            },
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedIceCandidates(mut cx: FunctionContext) -> JsResult<JsValue> {
    let peer_id = cx.argument::<JsString>(0)?.value(&mut cx) as PeerId;
    let sender_device_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DeviceId;
    let call_id = CallId::new(get_id_arg(&mut cx, 2));
    let js_candidates = cx.argument::<JsArray>(3)?;

    let mut candidates = Vec::with_capacity(js_candidates.len(&mut cx) as usize);
    for i in 0..js_candidates.len(&mut cx) {
        let opaque = js_candidates
            .get::<JsUint8Array, _, _>(&mut cx, i)?
            .as_slice(&cx)
            .to_vec();
        candidates.push(signaling::IceCandidate::new(opaque));
    }
    debug!(
        "JsCallManager.receivedIceCandidates({}, {}, {}, {})",
        peer_id,
        sender_device_id,
        call_id,
        candidates.len()
    );

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.received_ice(
            peer_id,
            call_id,
            signaling::ReceivedIce {
                ice: signaling::Ice { candidates },
                sender_device_id,
            },
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedHangup(mut cx: FunctionContext) -> JsResult<JsValue> {
    let peer_id = cx.argument::<JsString>(0)?.value(&mut cx) as PeerId;
    let sender_device_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DeviceId;
    let call_id = CallId::new(get_id_arg(&mut cx, 2));
    let hangup_type = cx.argument::<JsNumber>(3)?.value(&mut cx) as i32;
    let hangup_device_id = cx.argument::<JsValue>(4)?.as_value(&mut cx);

    // TODO: Do something better when we don't know the hangup type
    let hangup_type =
        signaling::HangupType::from_i32(hangup_type).unwrap_or(signaling::HangupType::Normal);
    let hangup_device_id = if hangup_device_id.is_a::<JsNull, _>(&mut cx) {
        // This is kind of ugly, but the Android and iOS apps do the same
        // and so from_type_and_device_id assumes it.
        // See signaling.rs for more details.
        0
    } else {
        hangup_device_id
            .downcast::<JsNumber, _>(&mut cx)
            .unwrap()
            .value(&mut cx) as DeviceId
    };
    debug!(
        "JsCallManager.receivedHangup({}, {}, {}, {:?}, {:?})",
        peer_id, sender_device_id, call_id, hangup_type, hangup_device_id
    );

    with_call_endpoint(&mut cx, |endpoint| {
        let hangup = signaling::Hangup::from_type_and_device_id(hangup_type, hangup_device_id);

        endpoint.call_manager.received_hangup(
            peer_id,
            call_id,
            signaling::ReceivedHangup {
                hangup,
                sender_device_id,
            },
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedBusy(mut cx: FunctionContext) -> JsResult<JsValue> {
    let peer_id = cx.argument::<JsString>(0)?.value(&mut cx) as PeerId;
    let sender_device_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DeviceId;
    let call_id = CallId::new(get_id_arg(&mut cx, 2));
    debug!(
        "JsCallManager.receivedBusy({}, {}, {})",
        peer_id, sender_device_id, call_id
    );

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.received_busy(
            peer_id,
            call_id,
            signaling::ReceivedBusy { sender_device_id },
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedCallMessage(mut cx: FunctionContext) -> JsResult<JsValue> {
    let remote_user_id = cx.argument::<JsUint8Array>(0)?.as_slice(&cx).to_vec();
    let remote_device_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DeviceId;
    let local_device_id = cx.argument::<JsNumber>(2)?.value(&mut cx) as DeviceId;
    let data = cx.argument::<JsUint8Array>(3)?.as_slice(&cx).to_vec();
    let message_age_sec = cx.argument::<JsNumber>(4)?.value(&mut cx) as u64;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.received_call_message(
            remote_user_id,
            remote_device_id,
            local_device_id,
            data,
            Duration::from_secs(message_age_sec),
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn receivedHttpResponse(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let status_code = cx.argument::<JsNumber>(1)?.value(&mut cx) as u16;
    let body = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();
    let response = http::Response {
        status: status_code.into(),
        body,
    };

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .received_http_response(request_id, Some(response));
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn httpRequestFailed(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let debug_info = match cx.argument::<JsString>(1) {
        Ok(s) => s.value(&mut cx),
        Err(_) => "<no debug info>".to_string(),
    };
    error!("HTTP request {} failed: {}", request_id, debug_info);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .received_http_response(request_id, None);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

// It would be nice to have a promise / request_id here, but that would raise
// questions about when to settle it.
//
// In cases where we're not in a call we could settle right away, but in cases
// where we already are in a call a change won't necessarily result in an ADM
// call (for example, disabling audio transmission is handled at the WebRTC layer,
// but we keep the microphone stream open).
//
// Instead, we will have a separate error callback that may fire shortly after a
// call to this method **if** WebRTC does issue an ADM call.
#[allow(non_snake_case)]
fn setOutgoingAudioEnabled(mut cx: FunctionContext) -> JsResult<JsValue> {
    let enabled = cx.argument::<JsBoolean>(0)?.value(&mut cx);
    info!("setOutgoingAudioEnabled({})", enabled);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_audio_track.set_enabled(enabled);
        // The client may call this before the call has connected.
        if let Ok(mut active_connection) = endpoint.call_manager.active_connection() {
            active_connection.update_sender_status(signaling::SenderStatus {
                audio_enabled: Some(enabled),
                ..Default::default()
            })?;
        }
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setMicrophoneWarmupEnabled(mut cx: FunctionContext) -> JsResult<JsValue> {
    let enabled = cx.argument::<JsBoolean>(0)?.value(&mut cx);
    let request_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as u32;
    info!("setMicrophoneWarmupEnabled({enabled}, {request_id})");

    let param = if enabled {
        SetAudioWarmup::Enable(request_id)
    } else {
        SetAudioWarmup::Disable
    };

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .endpoint()
            .peer_connection_factory()
            .set_audio_warmup(param)
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setOutgoingVideoEnabled(mut cx: FunctionContext) -> JsResult<JsValue> {
    let enabled = cx.argument::<JsBoolean>(0)?.value(&mut cx);
    info!("setOutgoingVideoEnabled({})", enabled);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_video_track.set_enabled(enabled);
        if let Ok(mut active_connection) = endpoint.call_manager.active_connection() {
            active_connection.update_sender_status(signaling::SenderStatus {
                video_enabled: Some(enabled),
                ..Default::default()
            })?;
        }
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setOutgoingVideoIsScreenShare(mut cx: FunctionContext) -> JsResult<JsValue> {
    let is_screenshare = cx.argument::<JsBoolean>(0)?.value(&mut cx);
    info!("setOutgoingVideoIsScreenShare({})", is_screenshare);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .outgoing_video_track
            .set_content_hint(is_screenshare);

        let (width, height, fps) = if is_screenshare {
            // Remove limit
            (0, 0, 0)
        } else {
            (MAX_VIDEO_WIDTH, MAX_VIDEO_HEIGHT, MAX_VIDEO_FPS)
        };

        endpoint
            .outgoing_video_source
            .adapt_output_format(width, height, fps);

        if let Ok(mut active_connection) = endpoint.call_manager.active_connection() {
            active_connection.send_is_screenshare_update(is_screenshare)?;
        }
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn sendVideoFrame(mut cx: FunctionContext) -> JsResult<JsValue> {
    let width = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let height = cx.argument::<JsNumber>(1)?.value(&mut cx) as u32;
    let pixel_format = cx.argument::<JsNumber>(2)?.value(&mut cx) as i32;
    let buffer = cx.argument::<JsUint8Array>(3)?;

    let pixel_format = VideoPixelFormat::from_i32(pixel_format);
    if pixel_format.is_none() {
        return cx.throw_error("Invalid pixel format");
    }
    let pixel_format = pixel_format.unwrap();

    let frame = VideoFrame::copy_from_slice(width, height, pixel_format, buffer.as_slice(&cx));
    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_video_source.push_frame(frame);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

fn receive_video_frame<'a>(
    cx: &mut FunctionContext<'a>,
    mut rgba_buffer: Handle<JsUint8Array>,
    demux_id: DemuxId,
    max_width: u32,
    max_height: u32,
) -> JsResult<'a, JsValue> {
    let frame = with_call_endpoint(cx, |endpoint| {
        if let Some(frame) = endpoint.incoming_video_sink.pop(demux_id) {
            // For max dimensions of e.g. 1920x1080, also allow 1080x1920,
            // in case someone has HD portrait video.
            let (frame_short, frame_long) = minmax(frame.width(), frame.height());
            let (max_short, max_long) = minmax(max_width, max_height);
            if frame_short <= max_short && frame_long <= max_long {
                return Some(frame);
            }
            if endpoint.most_recent_overlarge_frame_dimensions != (frame_short, frame_long) {
                warn!(
                    "dropping overlarge frames {}x{} ({}); this is likely a problem on the send side",
                    frame.width(),
                    frame.height(),
                    demux_id,
                );
                endpoint.most_recent_overlarge_frame_dimensions = (frame_short, frame_long);
            }
        }
        None
    });

    if let Some(frame) = frame {
        let frame = frame.apply_rotation();
        if !frame.to_rgba(rgba_buffer.as_mut_slice(cx)) {
            static TO_RGBA_FAILED_ONCE: Once = Once::new();
            TO_RGBA_FAILED_ONCE.call_once(|| {
                error!("receive_video_frame(): to_rgba failed, frame is likely not i420");
            });
            return Ok(cx.undefined().upcast());
        }
        let js_width = cx.number(frame.width());
        let js_height = cx.number(frame.height());
        let result = JsArray::new(cx, 2);
        result.set(cx, 0, js_width)?;
        result.set(cx, 1, js_height)?;
        Ok(result.upcast())
    } else {
        Ok(cx.undefined().upcast())
    }
}

#[allow(non_snake_case)]
fn receiveVideoFrame(mut cx: FunctionContext) -> JsResult<JsValue> {
    let rgba_buffer = cx.argument::<JsUint8Array>(0)?;
    let max_width = cx.argument::<JsNumber>(1)?.value(&mut cx) as u32; // saturating cast
    let max_height = cx.argument::<JsNumber>(2)?.value(&mut cx) as u32; // saturating cast
    receive_video_frame(&mut cx, rgba_buffer, 0, max_width, max_height)
}

// Group Calls

#[allow(non_snake_case)]
fn receiveGroupCallVideoFrame(mut cx: FunctionContext) -> JsResult<JsValue> {
    let _client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let remote_demux_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;
    let rgba_buffer = cx.argument::<JsUint8Array>(2)?;
    let max_width = cx.argument::<JsNumber>(3)?.value(&mut cx) as u32; // saturating cast
    let max_height = cx.argument::<JsNumber>(4)?.value(&mut cx) as u32; // saturating cast
    receive_video_frame(&mut cx, rgba_buffer, remote_demux_id, max_width, max_height)
}

fn jsvalue_to_svc_config(
    raw_svc_config: Handle<'_, JsValue>,
    cx: &mut FunctionContext,
) -> std::result::Result<Option<SvcConfig>, neon::result::Throw> {
    if raw_svc_config.is_a::<JsUndefined, _>(cx) || raw_svc_config.is_a::<JsNull, _>(cx) {
        Ok(None)
    } else {
        let raw_svc_config = raw_svc_config.downcast_or_throw::<JsObject, _>(cx)?;
        let mode = raw_svc_config.get::<JsString, _, _>(cx, "mode")?.value(cx);
        let mode_for_screenshare = raw_svc_config
            .get::<JsString, _, _>(cx, "modeForScreenshare")?
            .value(cx);
        let max_bitrate_bps = raw_svc_config.get::<JsValue, _, _>(cx, "maxBitrateBps")?;
        let max_bitrate_bps = if max_bitrate_bps.is_a::<JsUndefined, _>(cx) {
            None
        } else {
            Some(
                max_bitrate_bps
                    .downcast_or_throw::<JsNumber, _>(cx)?
                    .value(cx) as i32,
            )
        };
        Ok(Some(SvcConfig {
            mode,
            mode_for_screenshare,
            max_bitrate_bps,
        }))
    }
}

#[allow(non_snake_case)]
fn createGroupCallClient(mut cx: FunctionContext) -> JsResult<JsValue> {
    let group_id = cx.argument::<JsUint8Array>(0)?.as_slice(&cx).to_vec();
    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);
    let hkdf_extra_info = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();
    let audio_levels_interval_millis = cx.argument::<JsNumber>(3)?.value(&mut cx) as u64;
    let dred_duration = cx.argument::<JsNumber>(4)?.value(&mut cx) as u8;

    let mut client_id = group_call::INVALID_CLIENT_ID;

    let audio_levels_interval = if audio_levels_interval_millis == 0 {
        None
    } else {
        Some(Duration::from_millis(audio_levels_interval_millis))
    };

    let svc_config = jsvalue_to_svc_config(cx.argument::<JsValue>(5)?, &mut cx)?;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_video_source.adapt_output_format(
            GROUP_CALL_MAX_VIDEO_WIDTH,
            GROUP_CALL_MAX_VIDEO_HEIGHT,
            MAX_VIDEO_FPS,
        );
        let incoming_video_sink = endpoint.incoming_video_sink.clone();
        let result = endpoint
            .call_manager
            .create_group_call_client(CreateGroupCallParams {
                group_id,
                sfu_url,
                hkdf_extra_info,
                audio_levels_interval,
                dred_duration,
                svc_config,
                outgoing_audio_track: endpoint.outgoing_audio_track.clone(),
                outgoing_video_track: endpoint.outgoing_video_track.clone(),
                incoming_video_sink: Some(incoming_video_sink),
            });
        if let Ok(v) = result {
            client_id = v;
        }

        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.number(client_id).upcast())
}

#[allow(non_snake_case)]
fn createCallLinkCallClient(mut cx: FunctionContext) -> JsResult<JsValue> {
    let sfu_url = cx.argument::<JsString>(0)?.value(&mut cx);
    let endorsement_public_key = cx.argument::<JsUint8Array>(1)?.as_slice(&cx).to_vec();

    let auth_presentation = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();

    let root_key_bytes = cx.argument::<JsUint8Array>(3)?;
    let root_key = CallLinkRootKey::try_from(root_key_bytes.as_slice(&cx))
        .or_else(|e| cx.throw_type_error(e.to_string()))?;

    let admin_passkey = cx.argument::<JsValue>(4)?;
    let admin_passkey = if admin_passkey.is_a::<JsUndefined, _>(&mut cx) {
        None
    } else {
        let admin_passkey = admin_passkey.downcast_or_throw::<JsUint8Array, _>(&mut cx)?;
        Some(admin_passkey.as_slice(&cx).to_vec())
    };

    let hkdf_extra_info = cx.argument::<JsUint8Array>(5)?.as_slice(&cx).to_vec();

    let audio_levels_interval_millis = cx.argument::<JsNumber>(6)?.value(&mut cx) as u64;
    let dred_duration = cx.argument::<JsNumber>(7)?.value(&mut cx) as u8;
    let audio_levels_interval = if audio_levels_interval_millis == 0 {
        None
    } else {
        Some(Duration::from_millis(audio_levels_interval_millis))
    };

    let svc_config = jsvalue_to_svc_config(cx.argument::<JsValue>(8)?, &mut cx)?;

    let mut client_id = group_call::INVALID_CLIENT_ID;

    with_call_endpoint(&mut cx, |endpoint| {
        let incoming_video_sink = endpoint.incoming_video_sink.clone();
        let result = endpoint
            .call_manager
            .create_call_link_call_client(CreateCallLinkCallParams {
                sfu_url,
                endorsement_public_key: &endorsement_public_key,
                auth_presentation: &auth_presentation,
                root_key,
                admin_passkey,
                hkdf_extra_info,
                audio_levels_interval,
                dred_duration,
                svc_config,
                outgoing_audio_track: endpoint.outgoing_audio_track.clone(),
                outgoing_video_track: endpoint.outgoing_video_track.clone(),
                incoming_video_sink: Some(incoming_video_sink),
            });
        if let Ok(v) = result {
            client_id = v;
        }

        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.number(client_id).upcast())
}

#[allow(non_snake_case)]
fn deleteGroupCallClient(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.delete_group_call_client(client_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn connect(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.connect(client_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn join(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_video_track.set_content_hint(false);
        endpoint.call_manager.join(client_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn leave(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;

    with_call_endpoint(&mut cx, |endpoint| {
        // When leaving, make sure outgoing media is stopped as soon as possible.
        endpoint.outgoing_audio_track.set_enabled(false);
        endpoint.outgoing_video_track.set_enabled(false);
        endpoint.outgoing_video_track.set_content_hint(false);
        endpoint.call_manager.leave(client_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn disconnect(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;

    with_call_endpoint(&mut cx, |endpoint| {
        // When disconnecting, make sure outgoing media is stopped as soon as possible.
        endpoint.outgoing_audio_track.set_enabled(false);
        endpoint.outgoing_video_track.set_enabled(false);
        endpoint.outgoing_video_track.set_content_hint(false);
        endpoint.call_manager.disconnect(client_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setOutgoingAudioMuted(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let muted = cx.argument::<JsBoolean>(1)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_audio_track.set_enabled(!muted);
        endpoint
            .call_manager
            .set_outgoing_audio_muted(client_id, muted);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setOutgoingAudioMutedRemotely(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let mute_source = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_audio_track.set_enabled(false);
        endpoint
            .call_manager
            .set_outgoing_audio_muted_remotely(client_id, mute_source);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn sendRemoteMuteRequest(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let mute_target = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .send_remote_mute_request(client_id, mute_target);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setIncomingAudioMuted(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let demux_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;
    let muted = cx.argument::<JsBoolean>(2)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .set_incoming_audio_muted(client_id, demux_id, muted);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setIncomingAudioVolume(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let demux_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;
    let volume = cx.argument::<JsNumber>(2)?.value(&mut cx) as f32;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .set_incoming_audio_volume(client_id, demux_id, volume);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setOutgoingVideoMuted(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let muted = cx.argument::<JsBoolean>(1)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.outgoing_video_track.set_enabled(!muted);
        endpoint
            .call_manager
            .set_outgoing_video_muted(client_id, muted);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setPresenting(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let presenting = cx.argument::<JsBoolean>(1)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.set_presenting(client_id, presenting);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setOutgoingGroupCallVideoIsScreenShare(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let is_screenshare = cx.argument::<JsBoolean>(1)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .reconfigure_video_encoder_for_screenshare(
                client_id,
                endpoint.outgoing_video_track.clone(),
                is_screenshare,
            );

        let (width, height, fps) = if is_screenshare {
            // Remove limit
            (0, 0, 0)
        } else {
            (
                GROUP_CALL_MAX_VIDEO_WIDTH,
                GROUP_CALL_MAX_VIDEO_HEIGHT,
                MAX_VIDEO_FPS,
            )
        };

        endpoint
            .outgoing_video_source
            .adapt_output_format(width, height, fps);

        endpoint
            .call_manager
            .set_sharing_screen(client_id, is_screenshare);

        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn groupRing(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let recipient_or_undef = cx.argument::<JsValue>(1)?;
    let recipient = match recipient_or_undef.downcast::<JsUndefined, _>(&mut cx) {
        Ok(_) => None,
        Err(_) => {
            // By checking 'undefined' first, we get an error message that mentions JsUint8Array.
            Some(
                recipient_or_undef
                    .downcast_or_throw::<JsUint8Array, _>(&mut cx)?
                    .as_slice(&cx)
                    .to_vec(),
            )
        }
    };

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.group_ring(client_id, recipient);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn groupReact(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let reaction = cx.argument::<JsString>(1)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.react(client_id, reaction);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn groupRaiseHand(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let raise = cx.argument::<JsBoolean>(1)?.value(&mut cx);

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.raise_hand(client_id, raise);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn resendMediaKeys(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.resend_media_keys(client_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setDataMode(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let data_mode = cx.argument::<JsNumber>(1)?.value(&mut cx) as i32;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .set_data_mode(client_id, DataMode::from_i32(data_mode));
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn requestVideo(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let js_resolutions = cx.argument::<JsArray>(1)?;
    let active_speaker_height = cx.argument::<JsNumber>(2)?.value(&mut cx) as u16;

    let mut resolutions = Vec::with_capacity(js_resolutions.len(&mut cx) as usize);
    for i in 0..js_resolutions.len(&mut cx) {
        let js_resolution = js_resolutions.get::<JsObject, _, _>(&mut cx, i)?;

        let demux_id = js_resolution
            .get_opt::<JsNumber, _, _>(&mut cx, "demuxId")?
            .map(|handle| handle.value(&mut cx) as DemuxId);
        let width = js_resolution
            .get_opt::<JsNumber, _, _>(&mut cx, "width")?
            .map(|handle| handle.value(&mut cx) as u16);
        let height = js_resolution
            .get_opt::<JsNumber, _, _>(&mut cx, "height")?
            .map(|handle| handle.value(&mut cx) as u16);
        let framerate = js_resolution
            .get_opt::<JsNumber, _, _>(&mut cx, "framerate")?
            .map(|handle| handle.value(&mut cx) as u16);

        if let (Some(demux_id), Some(width), Some(height)) = (demux_id, width, height) {
            resolutions.push(group_call::VideoRequest {
                demux_id,
                width,
                height,
                framerate,
            });
        } else {
            warn!("Skipping resolution due to invalid field");
        }
    }

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .request_video(client_id, resolutions, active_speaker_height);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn approveUser(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let other_user_id = cx.argument::<JsUint8Array>(1)?.as_slice(&cx).to_vec();

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.approve_user(client_id, other_user_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn denyUser(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let other_user_id = cx.argument::<JsUint8Array>(1)?.as_slice(&cx).to_vec();

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.deny_user(client_id, other_user_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn removeClient(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let other_demux_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .remove_client(client_id, other_demux_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn blockClient(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let other_demux_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as DemuxId;

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .block_client(client_id, other_demux_id);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setGroupMembers(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let js_members = cx.argument::<JsArray>(1)?;

    let mut members = Vec::with_capacity(js_members.len(&mut cx) as usize);
    for i in 0..js_members.len(&mut cx) {
        let js_member = js_members.get::<JsObject, _, _>(&mut cx, i)?;
        let user_id = js_member
            .get_opt::<JsUint8Array, _, _>(&mut cx, "userId")?
            .map(|handle| handle.as_slice(&cx).to_vec());
        let member_id = js_member
            .get_opt::<JsUint8Array, _, _>(&mut cx, "userIdCipherText")?
            .map(|handle| handle.as_slice(&cx).to_vec());

        match (user_id, member_id) {
            (Some(user_id), Some(member_id)) => {
                members.push(GroupMember { user_id, member_id });
            }
            _ => {
                warn!("Ignoring invalid GroupMember");
            }
        };
    }

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.set_group_members(client_id, members);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setMembershipProof(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let proof = cx.argument::<JsUint8Array>(1)?.as_slice(&cx).to_vec();

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint.call_manager.set_membership_proof(client_id, proof);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn peekGroupCall(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;

    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);

    let membership_proof = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();

    let js_members = cx.argument::<JsArray>(3)?;
    let mut members = Vec::with_capacity(js_members.len(&mut cx) as usize);
    for i in 0..js_members.len(&mut cx) {
        let js_member = js_members.get::<JsObject, _, _>(&mut cx, i)?;
        let user_id = js_member
            .get_opt::<JsUint8Array, _, _>(&mut cx, "userId")?
            .map(|handle| handle.as_slice(&cx).to_vec());

        let member_id = js_member
            .get_opt::<JsUint8Array, _, _>(&mut cx, "userIdCipherText")?
            .map(|handle| handle.as_slice(&cx).to_vec());

        match (user_id, member_id) {
            (Some(user_id), Some(member_id)) => {
                members.push(GroupMember { user_id, member_id });
            }
            _ => {
                warn!("Ignoring invalid GroupMember");
            }
        };
    }

    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .peek_group_call(request_id, sfu_url, membership_proof, members);
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn peekCallLinkCall(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;

    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);

    let auth_presentation = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();

    let root_key_bytes = cx.argument::<JsUint8Array>(3)?;
    let root_key = CallLinkRootKey::try_from(root_key_bytes.as_slice(&cx))
        .or_else(|e| cx.throw_type_error(e.to_string()))?;

    with_call_endpoint(&mut cx, |endpoint| {
        let event_reporter = endpoint.event_reporter.clone();
        sfu::peek(
            endpoint.call_manager.http_client(),
            &sfu_url,
            PeekArgs {
                room_id_header: None,
                auth_header: call_links::auth_header_from_auth_credential(&auth_presentation),
                member_resolver: Arc::new(call_links::CallLinkMemberResolver::from(&root_key)),
                call_link_root_key: Some(root_key),
            },
            Box::new(move |peek_result| {
                // Ignore errors, that can only mean we're shutting down.
                let _ = event_reporter.send(Event::GroupUpdate(GroupUpdate::PeekResult {
                    request_id,
                    peek_result,
                }));
            }),
        );
    });
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn readCallLink(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);
    let auth_presentation = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();
    let root_key_bytes = cx.argument::<JsUint8Array>(3)?;
    let root_key = CallLinkRootKey::try_from(root_key_bytes.as_slice(&cx))
        .or_else(|e| cx.throw_type_error(e.to_string()))?;

    with_call_endpoint(&mut cx, |endpoint| {
        let event_reporter = endpoint.event_reporter.clone();
        call_links::read_call_link(
            endpoint.call_manager.http_client(),
            &sfu_url,
            root_key,
            &auth_presentation,
            Box::new(move |result| {
                // Ignore errors, that can only mean we're shutting down.
                let _ = event_reporter.send(Event::CallLinkResponse { request_id, result });
            }),
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

fn jsvalue_to_restrictions(
    raw_restrictions: Handle<'_, JsValue>,
    cx: &mut FunctionContext,
) -> std::result::Result<Option<CallLinkRestrictions>, neon::result::Throw> {
    if raw_restrictions.is_a::<JsUndefined, _>(cx) {
        Ok(None)
    } else {
        let raw_restrictions = raw_restrictions
            .downcast_or_throw::<JsNumber, _>(cx)?
            .value(cx);
        Ok(match raw_restrictions as i8 {
            0 => Some(CallLinkRestrictions::None),
            1 => Some(CallLinkRestrictions::AdminApproval),
            _ => None,
        })
    }
}

#[allow(non_snake_case)]
fn createCallLink(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);
    let create_presentation = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();
    let root_key_bytes = cx.argument::<JsUint8Array>(3)?;
    let root_key = CallLinkRootKey::try_from(root_key_bytes.as_slice(&cx))
        .or_else(|e| cx.throw_type_error(e.to_string()))?;
    let admin_passkey = cx.argument::<JsUint8Array>(4)?.as_slice(&cx).to_vec();
    let public_zkparams = cx.argument::<JsUint8Array>(5)?.as_slice(&cx).to_vec();
    let restrictions = cx.argument::<JsValue>(6)?;
    let restrictions = jsvalue_to_restrictions(restrictions, &mut cx)?;

    with_call_endpoint(&mut cx, |endpoint| {
        let event_reporter = endpoint.event_reporter.clone();
        call_links::create_call_link(
            endpoint.call_manager.http_client(),
            &sfu_url,
            root_key,
            &create_presentation,
            &admin_passkey,
            &public_zkparams,
            restrictions,
            Box::new(move |result| {
                // Ignore errors, that can only mean we're shutting down.
                let _ = event_reporter.send(Event::CallLinkResponse { request_id, result });
            }),
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn updateCallLink(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);
    let create_presentation = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();
    let root_key_bytes = cx.argument::<JsUint8Array>(3)?;
    let root_key = CallLinkRootKey::try_from(root_key_bytes.as_slice(&cx))
        .or_else(|e| cx.throw_type_error(e.to_string()))?;
    let admin_passkey = cx.argument::<JsUint8Array>(4)?.as_slice(&cx).to_vec();

    let new_name = cx.argument::<JsValue>(5)?;
    let new_name = if new_name.is_a::<JsUndefined, _>(&mut cx) {
        None
    } else {
        let name = new_name
            .downcast_or_throw::<JsString, _>(&mut cx)?
            .value(&mut cx);
        Some(if name.is_empty() {
            vec![]
        } else {
            root_key.encrypt(name.as_bytes(), UnwrapErr(rand::rngs::SysRng))
        })
    };

    let new_restrictions = cx.argument::<JsValue>(6)?;
    let new_restrictions = jsvalue_to_restrictions(new_restrictions, &mut cx)?;

    let new_revoked = cx.argument::<JsValue>(7)?;
    let new_revoked = if new_revoked.is_a::<JsUndefined, _>(&mut cx) {
        None
    } else {
        Some(
            new_revoked
                .downcast_or_throw::<JsBoolean, _>(&mut cx)?
                .value(&mut cx),
        )
    };

    with_call_endpoint(&mut cx, |endpoint| {
        let event_reporter = endpoint.event_reporter.clone();
        call_links::update_call_link(
            endpoint.call_manager.http_client(),
            &sfu_url,
            root_key,
            &create_presentation,
            &CallLinkUpdateRequest {
                admin_passkey: &admin_passkey,
                encrypted_name: new_name.as_deref(),
                restrictions: new_restrictions,
                revoked: new_revoked,
            },
            Box::new(move |result| {
                // Ignore errors, that can only mean we're shutting down.
                let _ = event_reporter.send(Event::CallLinkResponse { request_id, result });
            }),
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn deleteCallLink(mut cx: FunctionContext) -> JsResult<JsValue> {
    let request_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as u32;
    let sfu_url = cx.argument::<JsString>(1)?.value(&mut cx);
    let auth_presentation = cx.argument::<JsUint8Array>(2)?.as_slice(&cx).to_vec();
    let root_key_bytes = cx.argument::<JsUint8Array>(3)?;
    let root_key = CallLinkRootKey::try_from(root_key_bytes.as_slice(&cx))
        .or_else(|e| cx.throw_type_error(e.to_string()))?;
    let admin_passkey = cx.argument::<JsUint8Array>(4)?.as_slice(&cx).to_vec();

    with_call_endpoint(&mut cx, |endpoint| {
        let event_reporter = endpoint.event_reporter.clone();
        call_links::delete_call_link(
            endpoint.call_manager.http_client(),
            &sfu_url,
            root_key,
            &auth_presentation,
            &CallLinkDeleteRequest {
                admin_passkey: &admin_passkey,
            },
            Box::new(move |result| {
                // Ignore errors, that can only mean we're shutting down.
                let _ = event_reporter.send(Event::EmptyResponse { request_id, result });
            }),
        );
        Ok(())
    })
    .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
    Ok(cx.undefined().upcast())
}

// TODO(mutexlox): consider using a Promise / request_id here
// If we remove the 5-second poll in the Desktop client, we could plumb every call of this back to
// an (async) OS API call, which settles a promise.
#[allow(non_snake_case)]
fn getAudioInputs(mut cx: FunctionContext) -> JsResult<JsValue> {
    if let Ok(devices) = with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .endpoint()
            .peer_connection_factory()
            .get_audio_recording_devices()
    }) {
        let js_device_list = device_list_to_js(&mut cx, &devices)?;
        Ok(js_device_list.upcast())
    } else {
        Ok(cx.undefined().upcast())
    }
}

#[allow(non_snake_case)]
fn setAudioInputById(mut cx: FunctionContext) -> JsResult<JsValue> {
    let id = cx.argument::<JsString>(0)?.value(&mut cx);
    let request_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as u32;
    match with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .endpoint()
            .peer_connection_factory()
            .set_audio_recording_device_by_id(&id, request_id)
    }) {
        Ok(_) => (),
        Err(err) => {
            error!("setAudioInputById failed: {}", err);
            cx.throw_error(format!("setAudioInputById: {}", err))?;
        }
    };

    Ok(cx.undefined().upcast())
}

// TODO(mutexlox): consider using a Promise / request_id here
// If we remove the 5-second poll in the Desktop client, we could plumb every call of this back to
// an (async) OS API call, which settles a promise.
#[allow(non_snake_case)]
fn getAudioOutputs(mut cx: FunctionContext) -> JsResult<JsValue> {
    if let Ok(devices) = with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .endpoint()
            .peer_connection_factory()
            .get_audio_playout_devices()
    }) {
        let js_device_list = device_list_to_js(&mut cx, &devices)?;
        Ok(js_device_list.upcast())
    } else {
        Ok(cx.undefined().upcast())
    }
}

#[allow(non_snake_case)]
fn setAudioOutputById(mut cx: FunctionContext) -> JsResult<JsValue> {
    let id = cx.argument::<JsString>(0)?.value(&mut cx);
    let request_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as u32;
    match with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .endpoint()
            .peer_connection_factory()
            .set_audio_playout_device_by_id(&id, request_id)
    }) {
        Ok(_) => (),
        Err(err) => {
            error!("setAudioOutputById failed: {}", err);
            cx.throw_error(format!("setAudioOutputById: {}", err))?;
        }
    };

    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setVoiceProcessingEnabled(mut cx: FunctionContext) -> JsResult<JsValue> {
    let enabled = cx.argument::<JsBoolean>(0)?.value(&mut cx);
    let request_id = cx.argument::<JsNumber>(1)?.value(&mut cx) as u32;
    info!("setVoiceProcessingEnabled({enabled}, {request_id})");

    match with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .endpoint()
            .peer_connection_factory()
            .set_input_voice_processing_enabled(enabled, request_id)
    }) {
        Ok(_) => (),
        Err(err) => {
            error!("setVoiceProcessingEnabled failed: {err}");
            cx.throw_error(format!("setVoiceProcessingEnabled: {err}"))?;
        }
    };

    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn setRtcStatsInterval(mut cx: FunctionContext) -> JsResult<JsValue> {
    let client_id = cx.argument::<JsNumber>(0)?.value(&mut cx) as group_call::ClientId;
    let interval = Duration::from_millis(cx.argument::<JsNumber>(1)?.value(&mut cx) as u64);
    with_call_endpoint(&mut cx, |endpoint| {
        endpoint
            .call_manager
            .set_rtc_stats_interval(client_id, interval)
    });

    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
#[allow(clippy::unnecessary_wraps)] // neon expects this type
fn logBookmarkMessage(mut cx: FunctionContext) -> JsResult<JsValue> {
    CallManager::<NativePlatform>::log_bookmark_message();
    Ok(cx.undefined().upcast())
}

fn audio_device_to_js_object<'a, T>(cx: &mut T, device: &AudioDevice) -> JsResult<'a, JsObject>
where
    T: Context<'a>,
{
    let js_device = cx.empty_object();
    let js_name = cx.string(&device.name);
    js_device.set(cx, "name", js_name)?;
    let js_unique_id = cx.string(&device.unique_id);
    js_device.set(cx, "uniqueId", js_unique_id)?;
    Ok(js_device)
}

fn defaults_to_js<'a>(
    cx: &mut FunctionContext<'a>,
    defaults: &DefaultAudioDevice,
) -> JsResult<'a, JsObject> {
    let js_default = cx.empty_object();
    match defaults {
        DefaultAudioDevice::Windows(win) => {
            let js_is_win = cx.boolean(true);
            js_default.set(cx, "isWindows", js_is_win)?;
            if let Some(console) = &win.console_device {
                let js_audio_device = audio_device_to_js_object(cx, console)?;
                js_default.set(cx, "consoleDevice", js_audio_device)?;
            }
            if let Some(communications) = &win.communications_device {
                let js_audio_device = audio_device_to_js_object(cx, communications)?;
                js_default.set(cx, "communicationsDevice", js_audio_device)?;
            }
        }
        DefaultAudioDevice::NonWindows(non_win) => {
            let js_is_win = cx.boolean(false);
            js_default.set(cx, "isWindows", js_is_win)?;
            if let Some(device) = non_win {
                let js_audio_device = audio_device_to_js_object(cx, device)?;
                js_default.set(cx, "device", js_audio_device)?;
            }
        }
    }

    Ok(js_default)
}

fn device_list_to_js<'a>(
    cx: &mut FunctionContext<'a>,
    devices: &AudioDeviceList,
) -> JsResult<'a, JsObject> {
    let js_audio_device_list = cx.empty_object();

    let js_devices = JsArray::new(cx, devices.list.len());
    for (i, device) in devices.list.iter().enumerate() {
        let audio_device = audio_device_to_js_object(cx, device)?;
        js_devices.set(cx, i as u32, audio_device)?;
    }
    js_audio_device_list.set(cx, "devices", js_devices)?;

    let defaults = defaults_to_js(cx, &devices.default)?;
    js_audio_device_list.set(cx, "defaults", defaults)?;

    Ok(js_audio_device_list)
}

fn report_audio_method_result_callback<'a>(
    cx: &mut FunctionContext<'a>,
    observer: Handle<JsObject>,
    method_name: &str,
    settle_state: AudioCallbackSettle,
) -> JsResult<'a, JsValue> {
    let success_js = cx.boolean(settle_state.success).upcast();

    let args = if let Some(device) = settle_state.audio_device {
        let js_info = audio_device_to_js_object(cx, &device)?;
        [success_js, js_info.upcast()]
    } else {
        [success_js, cx.undefined().upcast()]
    };
    let method = observer.get::<JsFunction, _, _>(cx, method_name)?;
    method.call(cx, observer, args)?;

    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn processEvents(mut cx: FunctionContext) -> JsResult<JsValue> {
    let this = cx.this::<JsObject>()?;
    let observer = this.get::<JsObject, _, _>(&mut cx, "observer")?;

    {
        let log_entries = std::mem::take(&mut *LOG_MESSAGES.lock().expect("lock log messages"));
        let method = observer.get::<JsFunction, _, _>(&mut cx, "onLogMessage")?;
        for log_entry in log_entries {
            let args = [
                cx.number(log_entry.level).upcast(),
                cx.string(log_entry.file).upcast(),
                cx.number(log_entry.line).upcast(),
                cx.string(log_entry.message).upcast(),
            ];
            method.call(&mut cx, observer, args)?;
        }
    }

    let events: Vec<Event> = with_call_endpoint(&mut cx, |endpoint| {
        endpoint.events_receiver.try_iter().collect()
    });

    for event in events {
        match event {
            Event::SendSignaling(peer_id, maybe_device_id, call_id, signal) => {
                let (method_name, data1, data2, data3): (
                    &str,
                    Handle<JsValue>,
                    Handle<JsValue>,
                    Handle<JsValue>,
                ) = match signal {
                    signaling::Message::Offer(offer) => {
                        let opaque = JsUint8Array::from_slice(&mut cx, offer.opaque.as_slice())?;

                        (
                            "onSendOffer",
                            cx.number(offer.call_media_type as i32).upcast(),
                            opaque.upcast(),
                            cx.undefined().upcast(),
                        )
                    }
                    signaling::Message::Answer(answer) => {
                        let opaque = JsUint8Array::from_slice(&mut cx, answer.opaque.as_slice())?;

                        (
                            "onSendAnswer",
                            opaque.upcast(),
                            cx.undefined().upcast(),
                            cx.undefined().upcast(),
                        )
                    }
                    signaling::Message::Ice(ice) => {
                        let js_candidates = JsArray::new(&mut cx, ice.candidates.len());
                        for (i, candidate) in ice.candidates.iter().enumerate() {
                            let opaque: neon::handle::Handle<JsValue> = {
                                let js_opaque =
                                    JsUint8Array::from_slice(&mut cx, candidate.opaque.as_slice())?;
                                js_opaque.upcast()
                            };

                            js_candidates.set(&mut cx, i as u32, opaque)?;
                        }
                        (
                            "onSendIceCandidates",
                            js_candidates.upcast(),
                            cx.undefined().upcast(),
                            cx.undefined().upcast(),
                        )
                    }
                    signaling::Message::Hangup(hangup) => {
                        let (hangup_type, hangup_device_id) = hangup.to_type_and_device_id();
                        let hangup_type = cx.number(hangup_type as i32).upcast();
                        let device_id = match hangup_device_id {
                            Some(device_id) => cx.number(device_id).upcast(),
                            None => cx.null().upcast(),
                        };
                        (
                            "onSendHangup",
                            hangup_type,
                            device_id,
                            cx.undefined().upcast(),
                        )
                    }
                    signaling::Message::Busy => (
                        "onSendBusy",
                        cx.undefined().upcast(),
                        cx.undefined().upcast(),
                        cx.undefined().upcast(),
                    ),
                };
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                let args = [
                    cx.string(peer_id).upcast(),
                    cx.number(maybe_device_id.unwrap_or(0) as f64).upcast(),
                    create_id_arg(&mut cx, call_id.as_u64()),
                    cx.boolean(maybe_device_id.is_none()).upcast(),
                    data1,
                    data2,
                    data3,
                ];
                method.call(&mut cx, observer, args)?;
            }

            Event::CallState(peer_id, call_id, CallState::Incoming(call_media_type)) => {
                let method_name = "onStartIncomingCall";
                let args = [
                    cx.string(peer_id).upcast(),
                    create_id_arg(&mut cx, call_id.as_u64()),
                    cx.boolean(call_media_type == CallMediaType::Video).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::CallState(peer_id, call_id, CallState::Outgoing(_call_media_type)) => {
                let method_name = "onStartOutgoingCall";
                let args = [
                    cx.string(peer_id).upcast(),
                    create_id_arg(&mut cx, call_id.as_u64()),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::CallState(peer_id, call_id, CallState::Rejected(reason)) => {
                let method_name = "onCallRejected";
                let age = match reason {
                    RejectReason::ReceivedOfferExpired { age } => age,
                    _ => Duration::ZERO,
                };
                let args = [
                    cx.string(peer_id).upcast(),
                    create_id_arg(&mut cx, call_id.as_u64()),
                    cx.number(reason.discriminant() as i32).upcast(),
                    cx.number(age.as_secs_f64()).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::CallState(peer_id, call_id, CallState::Ended(reason, summary)) => {
                let method_name = "onCallEnded";
                let js_summary = to_js_call_summary(&mut cx, summary)?;
                let args = [
                    cx.string(peer_id).upcast(),
                    create_id_arg(&mut cx, call_id.as_u64()),
                    cx.number(reason as i32).upcast(),
                    js_summary.upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::CallState(peer_id, _call_id, state) => {
                let method_name = "onCallState";
                let state_string = match state {
                    CallState::Ringing => "ringing",
                    CallState::Connected => "connected",
                    CallState::Connecting => "connecting",
                    CallState::Concluded => {
                        // "Call Concluded" means that the core won't issue anymore
                        // notifications or events for the call. The Desktop client
                        // doesn't currently need this information for its state.

                        // However, it's a great time to clear things.
                        with_call_endpoint(&mut cx, |endpoint| {
                            endpoint.incoming_video_sink.clear();
                        });

                        // Make sure to keep handling subsequent events in this batch.
                        continue;
                    }
                    // All covered above.
                    CallState::Incoming(_) => "incoming",
                    CallState::Outgoing(_) => "outgoing",
                    CallState::Ended(_, _) => "ended",
                    CallState::Rejected(_) => "rejected",
                };
                let args = [
                    cx.string(peer_id).upcast(),
                    cx.string(state_string).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::NetworkRouteChange(peer_id, network_route) => {
                let method_name = "onNetworkRouteChanged";
                let args = [
                    cx.string(peer_id).upcast::<JsValue>(),
                    cx.number(network_route.local_adapter_type as i32).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::RemoteAudioStateChange(peer_id, enabled) => {
                let method_name = "onRemoteAudioEnabled";
                let args = [cx.string(peer_id).upcast(), cx.boolean(enabled).upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::RemoteVideoStateChange(peer_id, enabled) => {
                if enabled {
                    // Clear out data from the last time video was enabled.
                    with_call_endpoint(&mut cx, |endpoint| {
                        endpoint.incoming_video_sink.clear();
                    });
                }

                let method_name = "onRemoteVideoEnabled";
                let args = [cx.string(peer_id).upcast(), cx.boolean(enabled).upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::RemoteSharingScreenChange(peer_id, enabled) => {
                let method_name = "onRemoteSharingScreen";
                let args = [cx.string(peer_id).upcast(), cx.boolean(enabled).upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::AudioLevels {
                peer_id,
                captured_level,
                received_level,
            } => {
                let method_name = "onAudioLevels";
                let args = [
                    cx.string(peer_id).upcast(),
                    cx.number(captured_level).upcast(),
                    cx.number(received_level).upcast(),
                ];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::LowBandwidthForVideo { peer_id, recovered } => {
                let method_name = "onLowBandwidthForVideo";
                let args = [cx.string(peer_id).upcast(), cx.boolean(recovered).upcast()];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::SendHttpRequest {
                request_id,
                request:
                    http::Request {
                        method,
                        url,
                        headers,
                        body,
                    },
            } => {
                let method_name = "sendHttpRequest";
                // Pass headers as an object with the Fetch API. Only the last value will be sent
                // in case of duplicate headers.
                let js_headers = JsObject::new(&mut cx);
                for (name, value) in headers.iter() {
                    let value = cx.string(value);
                    js_headers.set(&mut cx, name.as_str(), value)?;
                }
                let http_method = method as i32;
                let body = match body {
                    None => cx.undefined().upcast(),
                    Some(body) => JsUint8Array::from_slice(&mut cx, body.as_slice())?.upcast(),
                };
                let args = [
                    cx.number(request_id).upcast(),
                    cx.string(url).upcast(),
                    cx.number(http_method).upcast(),
                    js_headers.upcast(),
                    body,
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::SendCallMessage {
                recipient_id,
                message,
                urgency,
            } => {
                let method_name = "sendCallMessage";
                let recipient_id =
                    JsUint8Array::from_slice(&mut cx, recipient_id.as_slice())?.upcast();
                let message = JsUint8Array::from_slice(&mut cx, message.as_slice())?.upcast();
                let urgency = cx.number(urgency as i32).upcast();
                let args = [recipient_id, message, urgency];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::SendCallMessageToGroup {
                group_id,
                message,
                urgency,
                recipients_override,
            } => {
                let method_name = "sendCallMessageToGroup";
                let group_id = JsUint8Array::from_slice(&mut cx, group_id.as_slice())?.upcast();
                let message = JsUint8Array::from_slice(&mut cx, message.as_slice())?.upcast();
                let urgency = cx.number(urgency as i32).upcast();
                let js_recipients = JsArray::new(&mut cx, recipients_override.len());
                for (i, recipient_id) in recipients_override.iter().enumerate() {
                    let js_recipient_id =
                        JsUint8Array::from_slice(&mut cx, recipient_id.as_slice())?;
                    js_recipients.set(&mut cx, i as u32, js_recipient_id)?;
                }
                let args = [group_id, message, urgency, js_recipients.upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::SendCallMessageToAdhocGroup {
                message,
                urgency,
                expiration,
                recipients_to_endorsements,
            } => {
                let method_name = "sendCallMessageToAdhocGroup";
                let message = JsUint8Array::from_slice(&mut cx, &message)?.upcast();
                let urgency = cx.number(urgency as i32).upcast();
                let expiration_millis = (1000 * expiration) as f64;
                let js_expiration = cx.date(expiration_millis).map_err(|_| {
                    cx.throw_error::<String, Handle<JsDate>>(format!(
                        "Invalid expiration in epoch milliseconds: {expiration_millis}"
                    ))
                    .expect_err("throw_error always returns Err")
                })?;
                let js_recipients_to_endorsements =
                    JsArray::new(&mut cx, recipients_to_endorsements.len());
                for (i, (recipient_id, endorsement)) in
                    recipients_to_endorsements.into_iter().enumerate()
                {
                    let js_recipient_id =
                        JsUint8Array::from_slice(&mut cx, recipient_id.as_slice())?;
                    let js_endorsement = JsUint8Array::from_slice(&mut cx, endorsement.as_slice())?;
                    let obj = cx.empty_object();
                    obj.set(&mut cx, "recipientId", js_recipient_id)?;
                    obj.set(&mut cx, "endorsement", js_endorsement)?;
                    js_recipients_to_endorsements.set(&mut cx, i as u32, obj)?;
                }
                let args = [
                    message,
                    urgency,
                    js_expiration.upcast(),
                    js_recipients_to_endorsements.upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            // Group Calls
            Event::GroupUpdate(GroupUpdate::RequestMembershipProof(client_id)) => {
                let method_name = "requestMembershipProof";

                let args = [cx.number(client_id).upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::RequestGroupMembers(client_id)) => {
                let method_name = "requestGroupMembers";

                let args = [cx.number(client_id).upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::ConnectionStateChanged(
                client_id,
                connection_state,
            )) => {
                let method_name = "handleConnectionStateChanged";

                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(connection_state.ordinal()).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::NetworkRouteChanged(client_id, network_route)) => {
                let method_name = "handleNetworkRouteChanged";

                let args = [
                    cx.number(client_id).upcast::<JsValue>(),
                    cx.number(network_route.local_adapter_type as i32).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::JoinStateChanged(client_id, join_state)) => {
                let method_name = "handleJoinStateChanged";

                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(join_state.ordinal()).upcast(),
                    match join_state {
                        group_call::JoinState::Pending(demux_id)
                        | group_call::JoinState::Joined(demux_id) => cx.number(demux_id).upcast(),
                        _ => cx.null().upcast(),
                    },
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::CallLinkResponse { request_id, result } => {
                let method_name = "handleCallLinkResponse";
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;

                let js_request_id = cx.number(request_id);
                let (status, state_object) = match result {
                    Ok(state) => {
                        let state_object = to_js_call_link_state(&mut cx, Some(&state))?;
                        (cx.number(200), state_object.upcast())
                    }
                    Err(status_code) => (cx.number(status_code.code), cx.undefined().upcast()),
                };

                method.call(
                    &mut cx,
                    observer,
                    [js_request_id.upcast(), status.upcast(), state_object],
                )?;
            }

            Event::EmptyResponse { request_id, result } => {
                let method_name = "handleEmptyResponse";
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;

                let js_request_id = cx.number(request_id);
                let (status, state_object) = match result {
                    Ok(_) => (cx.number(200), cx.empty_object().upcast()),
                    Err(status_code) => (cx.number(status_code.code), cx.undefined().upcast()),
                };

                method.call(
                    &mut cx,
                    observer,
                    [js_request_id.upcast(), status.upcast(), state_object],
                )?;
            }

            Event::GroupUpdate(GroupUpdate::RemoteDeviceStatesChanged(
                client_id,
                remote_device_states,
            )) => {
                let method_name = "handleRemoteDevicesChanged";

                let js_remote_device_states = JsArray::new(&mut cx, remote_device_states.len());
                for (i, remote_device_state) in remote_device_states.iter().enumerate() {
                    let demux_id = cx.number(remote_device_state.demux_id);
                    let user_id =
                        JsUint8Array::from_slice(&mut cx, remote_device_state.user_id.as_slice())?;
                    let media_keys_received = cx.boolean(remote_device_state.media_keys_received);
                    let audio_muted: neon::handle::Handle<JsValue> =
                        match remote_device_state.heartbeat_state.audio_muted {
                            None => cx.undefined().upcast(),
                            Some(muted) => cx.boolean(muted).upcast(),
                        };
                    let video_muted: neon::handle::Handle<JsValue> =
                        match remote_device_state.heartbeat_state.video_muted {
                            None => cx.undefined().upcast(),
                            Some(muted) => cx.boolean(muted).upcast(),
                        };
                    let presenting: neon::handle::Handle<JsValue> =
                        match remote_device_state.heartbeat_state.presenting {
                            None => cx.undefined().upcast(),
                            Some(muted) => cx.boolean(muted).upcast(),
                        };
                    let sharing_screen: neon::handle::Handle<JsValue> =
                        match remote_device_state.heartbeat_state.sharing_screen {
                            None => cx.undefined().upcast(),
                            Some(muted) => cx.boolean(muted).upcast(),
                        };
                    // These are strings because we can't safely convert a u64 to a JavaScript-compatible number. We'll convert them to numeric types on the other side.
                    let added_time: neon::handle::Handle<JsValue> = cx
                        .string(remote_device_state.added_time_as_unix_millis().to_string())
                        .upcast();
                    let speaker_time: neon::handle::Handle<JsValue> = cx
                        .string(
                            remote_device_state
                                .speaker_time_as_unix_millis()
                                .to_string(),
                        )
                        .upcast();
                    let forwarding_video: neon::handle::Handle<JsValue> =
                        match remote_device_state.forwarding_video {
                            None => cx.undefined().upcast(),
                            Some(forwarding_video) => cx.boolean(forwarding_video).upcast(),
                        };
                    let is_higher_resolution_pending =
                        cx.boolean(remote_device_state.is_higher_resolution_pending);

                    let js_remote_device_state = cx.empty_object();
                    js_remote_device_state.set(&mut cx, "demuxId", demux_id)?;
                    js_remote_device_state.set(&mut cx, "userId", user_id)?;
                    js_remote_device_state.set(
                        &mut cx,
                        "mediaKeysReceived",
                        media_keys_received,
                    )?;
                    js_remote_device_state.set(&mut cx, "audioMuted", audio_muted)?;
                    js_remote_device_state.set(&mut cx, "videoMuted", video_muted)?;
                    js_remote_device_state.set(&mut cx, "presenting", presenting)?;
                    js_remote_device_state.set(&mut cx, "sharingScreen", sharing_screen)?;
                    js_remote_device_state.set(&mut cx, "addedTime", added_time)?;
                    js_remote_device_state.set(&mut cx, "speakerTime", speaker_time)?;
                    js_remote_device_state.set(&mut cx, "forwardingVideo", forwarding_video)?;
                    js_remote_device_state.set(
                        &mut cx,
                        "isHigherResolutionPending",
                        is_higher_resolution_pending,
                    )?;

                    js_remote_device_states.set(&mut cx, i as u32, js_remote_device_state)?;
                }

                let args = [
                    cx.number(client_id).upcast(),
                    js_remote_device_states.upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::PeekChanged {
                client_id,
                peek_info,
            }) => {
                let method_name = "handlePeekChanged";
                let js_info = to_js_peek_info(&mut cx, peek_info)?;

                let args = [cx.number(client_id).upcast(), js_info.upcast()];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::PeekResult {
                request_id,
                peek_result,
            }) => {
                let (js_status, js_info) = match peek_result {
                    Ok(peek_info) => {
                        let js_info = to_js_peek_info(&mut cx, peek_info)?;
                        (cx.number(200), js_info.upcast())
                    }
                    Err(status) => (cx.number(status.code), cx.undefined().upcast()),
                };

                let method_name = "handlePeekResponse";

                let args = [cx.number(request_id).upcast(), js_status.upcast(), js_info];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::Ended(client_id, reason, summary)) => {
                let method_name = "handleEnded";
                let js_summary = to_js_call_summary(&mut cx, summary)?;
                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(reason as i32).upcast(),
                    js_summary.upcast(),
                ];
                with_call_endpoint(&mut cx, |endpoint| {
                    endpoint.incoming_video_sink.clear();
                    Ok(())
                })
                .or_else(|err: anyhow::Error| cx.throw_error(format!("{}", err)))?;
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::Ring {
                group_id,
                ring_id,
                sender_id,
                update,
            }) => {
                let method_name = "groupCallRingUpdate";

                let args = [
                    JsUint8Array::from_slice(&mut cx, group_id.as_slice())?.upcast(),
                    JsBigInt::from_i64(&mut cx, ring_id.into()).upcast(),
                    JsUint8Array::from_slice(&mut cx, sender_id.as_slice())?.upcast(),
                    cx.number(update as i32).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::AudioLevels(
                client_id,
                captured_level,
                received_levels,
            )) => {
                let js_received_levels = JsArray::new(&mut cx, received_levels.len());
                for (i, received_level) in received_levels.iter().enumerate() {
                    let js_received_level = JsObject::new(&mut cx);
                    let js_demux_id = cx.number(received_level.demux_id);
                    js_received_level.set(&mut cx, "demuxId", js_demux_id)?;
                    let js_level = cx.number(received_level.level);
                    js_received_level.set(&mut cx, "level", js_level)?;
                    js_received_levels.set(&mut cx, i as u32, js_received_level)?;
                }

                let method_name = "handleAudioLevels";
                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(captured_level).upcast(),
                    js_received_levels.upcast(),
                ];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::LowBandwidthForVideo {
                group_id: client_id,
                recovered,
            }) => {
                let method_name = "handleLowBandwidthForVideo";
                let args = [
                    cx.number(client_id).upcast(),
                    cx.boolean(recovered).upcast(),
                ];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::Reactions(client_id, reactions)) => {
                let method_name = "handleReactions";

                let js_reactions = JsArray::new(&mut cx, reactions.len());
                for (i, reaction) in reactions.into_iter().enumerate() {
                    let js_reaction = JsObject::new(&mut cx);
                    let js_demux_id = cx.number(reaction.demux_id);
                    js_reaction.set(&mut cx, "demuxId", js_demux_id)?;
                    let js_value = cx.string(reaction.value);
                    js_reaction.set(&mut cx, "value", js_value)?;
                    js_reactions.set(&mut cx, i as u32, js_reaction)?;
                }

                let args = [cx.number(client_id).upcast(), js_reactions.upcast()];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::RaisedHands(client_id, raised_hands)) => {
                let js_raised_hands = JsArray::new(&mut cx, raised_hands.len());
                for (i, raised_hand) in raised_hands.into_iter().enumerate() {
                    let js_demux_id = cx.number(raised_hand);
                    js_raised_hands.set(&mut cx, i as u32, js_demux_id)?;
                }

                let method_name = "handleRaisedHands";
                let args = [cx.number(client_id).upcast(), js_raised_hands.upcast()];

                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }

            Event::GroupUpdate(GroupUpdate::RtcStatsReportComplete { report_json }) => {
                let method_name = "handleRtcStatsReportComplete";
                let args = [cx.string(report_json).upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }
            Event::GroupUpdate(GroupUpdate::SpeechEvent(client_id, event)) => {
                let method_name = "handleSpeechEvent";
                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(event as i32).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }
            Event::GroupUpdate(GroupUpdate::RemoteMute {
                client_id,
                mute_source,
            }) => {
                let method_name = "onRemoteMute";
                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(mute_source).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }
            Event::GroupUpdate(GroupUpdate::ObservedRemoteMute {
                client_id,
                mute_source,
                mute_target,
            }) => {
                let method_name = "onObservedRemoteMute";
                let args = [
                    cx.number(client_id).upcast(),
                    cx.number(mute_source).upcast(),
                    cx.number(mute_target).upcast(),
                ];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }
            Event::OutputDeviceChanged(devices) => {
                let method_name = "onOutputDeviceChanged";
                let js_device_list = device_list_to_js(&mut cx, &devices)?;
                let args = [js_device_list.upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }
            Event::InputDeviceChanged(devices) => {
                let method_name = "onInputDeviceChanged";
                let js_device_list = device_list_to_js(&mut cx, &devices)?;
                let args = [js_device_list.upcast()];
                let method = observer.get::<JsFunction, _, _>(&mut cx, method_name)?;
                method.call(&mut cx, observer, args)?;
            }
            Event::SettlePlaybackStart(settle_state) => {
                report_audio_method_result_callback(
                    &mut cx,
                    observer,
                    "onSettleStartPlayback",
                    settle_state,
                )?;
            }
            Event::SettleAudioPromise {
                success,
                audio_device,
                request_id,
            } => {
                let success_js = cx.boolean(success).upcast();

                let request_id_js = cx.number(request_id).upcast();

                let args = if let Some(device) = audio_device {
                    let js_info = audio_device_to_js_object(&mut cx, &device)?;
                    [success_js, js_info.upcast(), request_id_js]
                } else {
                    [success_js, cx.undefined().upcast(), request_id_js]
                };
                let method = observer.get::<JsFunction, _, _>(&mut cx, "onSettleAudioPromise")?;
                method.call(&mut cx, observer, args)?;
            }
            Event::SettleRecordingStart(settle_state) => {
                report_audio_method_result_callback(
                    &mut cx,
                    observer,
                    "onSettleStartRecording",
                    settle_state,
                )?;
            }
        }
    }
    Ok(cx.undefined().upcast())
}

#[allow(non_snake_case)]
fn callIdFromEra(mut cx: FunctionContext) -> JsResult<JsValue> {
    let era = cx.argument::<JsString>(0)?.value(&mut cx);
    let result = i64::from(group_call::RingId::from_era_id(&era)) as u64;
    Ok(create_id_arg(&mut cx, result))
}

#[allow(non_snake_case)]
fn CallLinkRootKey_parse(mut cx: FunctionContext) -> JsResult<JsUint8Array> {
    let string = cx.argument::<JsString>(0)?.value(&mut cx);
    match CallLinkRootKey::try_from(string.as_str()) {
        Ok(key) => JsUint8Array::from_slice(&mut cx, key.as_slice()),
        Err(e) => cx.throw_error(e.to_string()),
    }
}

#[allow(non_snake_case)]
fn CallLinkRootKey_validate(mut cx: FunctionContext) -> JsResult<JsUndefined> {
    let bytes = cx.argument::<JsUint8Array>(0)?;
    match CallLinkRootKey::try_from(bytes.as_slice(&cx)) {
        Ok(_) => Ok(cx.undefined()),
        Err(e) => cx.throw_error(e.to_string()),
    }
}

#[allow(non_snake_case)]
fn CallLinkRootKey_generate(mut cx: FunctionContext) -> JsResult<JsUint8Array> {
    let key = CallLinkRootKey::generate(UnwrapErr(rand::rngs::SysRng));
    JsUint8Array::from_slice(&mut cx, key.as_slice())
}

#[allow(non_snake_case)]
fn CallLinkRootKey_generateAdminPasskey(mut cx: FunctionContext) -> JsResult<JsUint8Array> {
    let passkey = CallLinkRootKey::generate_admin_passkey(UnwrapErr(rand::rngs::SysRng));
    JsUint8Array::from_slice(&mut cx, passkey.as_slice())
}

#[allow(non_snake_case)]
fn CallLinkRootKey_deriveRoomId(mut cx: FunctionContext) -> JsResult<JsUint8Array> {
    let bytes = cx.argument::<JsUint8Array>(0)?;
    match CallLinkRootKey::try_from(bytes.as_slice(&cx)) {
        Ok(key) => {
            let room_id = key.derive_room_id();
            JsUint8Array::from_slice(&mut cx, room_id.as_slice())
        }
        Err(e) => cx.throw_error(e.to_string()),
    }
}

#[allow(non_snake_case)]
fn CallLinkRootKey_toFormattedString(mut cx: FunctionContext) -> JsResult<JsString> {
    let bytes = cx.argument::<JsUint8Array>(0)?;
    match CallLinkRootKey::try_from(bytes.as_slice(&cx)) {
        Ok(key) => {
            let result = key.to_formatted_string();
            Ok(cx.string(result))
        }
        Err(e) => cx.throw_error(e.to_string()),
    }
}

#[allow(non_snake_case)]
fn CallLinkRootKey_toRedactedString(mut cx: FunctionContext) -> JsResult<JsString> {
    let bytes = cx.argument::<JsUint8Array>(0)?;
    match CallLinkRootKey::try_from(bytes.as_slice(&cx)) {
        Ok(key) => {
            let result = key.to_redacted_string();
            Ok(cx.string(result))
        }
        Err(e) => cx.throw_error(e.to_string()),
    }
}

#[neon::main]
fn register(mut cx: ModuleContext) -> NeonResult<()> {
    cx.export_function("createCallEndpoint", createCallEndpoint)?;
    cx.export_function("callIdFromEra", callIdFromEra)?;

    cx.export_function("CallLinkRootKey_parse", CallLinkRootKey_parse)?;
    cx.export_function("CallLinkRootKey_validate", CallLinkRootKey_validate)?;
    cx.export_function("CallLinkRootKey_generate", CallLinkRootKey_generate)?;
    cx.export_function(
        "CallLinkRootKey_generateAdminPasskey",
        CallLinkRootKey_generateAdminPasskey,
    )?;
    cx.export_function("CallLinkRootKey_deriveRoomId", CallLinkRootKey_deriveRoomId)?;
    cx.export_function(
        "CallLinkRootKey_toFormattedString",
        CallLinkRootKey_toFormattedString,
    )?;
    cx.export_function(
        "CallLinkRootKey_toRedactedString",
        CallLinkRootKey_toRedactedString,
    )?;

    let js_property_key = cx.string(CALL_ENDPOINT_PROPERTY_KEY);
    cx.export_value("callEndpointPropertyKey", js_property_key)?;

    cx.export_function("cm_setSelfUuid", setSelfUuid)?;
    cx.export_function("cm_addAsset", addAsset)?;
    cx.export_function("cm_createOutgoingCall", createOutgoingCall)?;
    cx.export_function("cm_cancelGroupRing", cancelGroupRing)?;
    cx.export_function("cm_proceed", proceed)?;
    cx.export_function("cm_accept", accept)?;
    cx.export_function("cm_ignore", ignore)?;
    cx.export_function("cm_hangup", hangup)?;
    cx.export_function("cm_signalingMessageSent", signalingMessageSent)?;
    cx.export_function("cm_signalingMessageSendFailed", signalingMessageSendFailed)?;
    cx.export_function("cm_updateDataMode", updateDataMode)?;
    cx.export_function("cm_receivedOffer", receivedOffer)?;
    cx.export_function("cm_receivedAnswer", receivedAnswer)?;
    cx.export_function("cm_receivedIceCandidates", receivedIceCandidates)?;
    cx.export_function("cm_receivedHangup", receivedHangup)?;
    cx.export_function("cm_receivedBusy", receivedBusy)?;
    cx.export_function("cm_receivedCallMessage", receivedCallMessage)?;
    cx.export_function("cm_receivedHttpResponse", receivedHttpResponse)?;
    cx.export_function("cm_httpRequestFailed", httpRequestFailed)?;
    cx.export_function("cm_setOutgoingAudioEnabled", setOutgoingAudioEnabled)?;
    cx.export_function("cm_setMicrophoneWarmupEnabled", setMicrophoneWarmupEnabled)?;
    cx.export_function("cm_setOutgoingVideoEnabled", setOutgoingVideoEnabled)?;
    cx.export_function(
        "cm_setOutgoingVideoIsScreenShare",
        setOutgoingVideoIsScreenShare,
    )?;
    cx.export_function("cm_sendVideoFrame", sendVideoFrame)?;
    cx.export_function("cm_receiveVideoFrame", receiveVideoFrame)?;
    cx.export_function("cm_receiveGroupCallVideoFrame", receiveGroupCallVideoFrame)?;
    cx.export_function("cm_createGroupCallClient", createGroupCallClient)?;
    cx.export_function("cm_createCallLinkCallClient", createCallLinkCallClient)?;
    cx.export_function("cm_deleteGroupCallClient", deleteGroupCallClient)?;
    cx.export_function("cm_connect", connect)?;
    cx.export_function("cm_join", join)?;
    cx.export_function("cm_leave", leave)?;
    cx.export_function("cm_disconnect", disconnect)?;
    cx.export_function("cm_setOutgoingAudioMuted", setOutgoingAudioMuted)?;
    cx.export_function(
        "cm_setOutgoingAudioMutedRemotely",
        setOutgoingAudioMutedRemotely,
    )?;
    cx.export_function("cm_sendRemoteMuteRequest", sendRemoteMuteRequest)?;
    cx.export_function("cm_setIncomingAudioMuted", setIncomingAudioMuted)?;
    cx.export_function("cm_setIncomingAudioVolume", setIncomingAudioVolume)?;
    cx.export_function("cm_setOutgoingVideoMuted", setOutgoingVideoMuted)?;
    cx.export_function("cm_setPresenting", setPresenting)?;
    cx.export_function(
        "cm_setOutgoingGroupCallVideoIsScreenShare",
        setOutgoingGroupCallVideoIsScreenShare,
    )?;
    cx.export_function("cm_groupRing", groupRing)?;
    cx.export_function("cm_groupReact", groupReact)?;
    cx.export_function("cm_groupRaiseHand", groupRaiseHand)?;
    cx.export_function("cm_resendMediaKeys", resendMediaKeys)?;
    cx.export_function("cm_setDataMode", setDataMode)?;
    cx.export_function("cm_requestVideo", requestVideo)?;
    cx.export_function("cm_approveUser", approveUser)?;
    cx.export_function("cm_denyUser", denyUser)?;
    cx.export_function("cm_removeClient", removeClient)?;
    cx.export_function("cm_blockClient", blockClient)?;
    cx.export_function("cm_setGroupMembers", setGroupMembers)?;
    cx.export_function("cm_setMembershipProof", setMembershipProof)?;
    cx.export_function("cm_peekGroupCall", peekGroupCall)?;
    cx.export_function("cm_peekCallLinkCall", peekCallLinkCall)?;
    cx.export_function("cm_readCallLink", readCallLink)?;
    cx.export_function("cm_createCallLink", createCallLink)?;
    cx.export_function("cm_updateCallLink", updateCallLink)?;
    cx.export_function("cm_deleteCallLink", deleteCallLink)?;
    cx.export_function("cm_getAudioInputs", getAudioInputs)?;
    cx.export_function("cm_setAudioInputById", setAudioInputById)?;
    cx.export_function("cm_getAudioOutputs", getAudioOutputs)?;
    cx.export_function("cm_setAudioOutputById", setAudioOutputById)?;
    cx.export_function("cm_setVoiceProcessingEnabled", setVoiceProcessingEnabled)?;
    cx.export_function("cm_setRtcStatsInterval", setRtcStatsInterval)?;
    cx.export_function("cm_processEvents", processEvents)?;
    cx.export_function("cm_logBookmarkMessage", logBookmarkMessage)?;
    Ok(())
}
