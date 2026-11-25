//
// Copyright 2019-2021 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

//! Android CallManager Interface.

use std::{borrow::Cow, convert::TryFrom, panic, sync::Arc, time::Duration};

use jni::{
    Env, jni_sig, jni_str,
    objects::{JByteArray, JObject, JString},
    signature::FieldSignature,
    sys::{jbyte, jint, jlong, jobject},
};
use log::Level;
use rand::rand_core::UnwrapErr;

use crate::{
    android::{
        android_platform::{AndroidCallContext, AndroidPlatform},
        error::AndroidError,
        logging::init_logging,
    },
    common::{CallConfig, CallId, CallMediaType, DataMode, DeviceId, Result},
    core::{
        call_manager::{CallManager, CreateCallLinkCallParams, CreateGroupCallParams, SvcConfig},
        endpoint::{IceConfig, LocalMedia},
        group_call, signaling,
        util::{ptr_as_box, ptr_as_mut},
    },
    error::RingRtcError,
    lite::{
        call_links::{
            self, CallLinkDeleteRequest, CallLinkMemberResolver, CallLinkRestrictions,
            CallLinkUpdateRequest, auth_header_from_auth_credential,
        },
        http,
        sfu::{self, Delegate, GroupMember, PeekArgs},
    },
    webrtc::{
        self, media,
        media::{RffiAudioTrack, RffiVideoTrack},
        peer_connection_factory::{self as pcf, IceServers, PeerConnectionFactory},
    },
};

/// Public type for Android CallManager
pub type AndroidCallManager = CallManager<AndroidPlatform>;

/// CMI request for build time information
pub fn get_build_info<'a>(env: &mut Env<'a>) -> Result<JObject<'a>> {
    #[cfg(all(debug_assertions, not(test)))]
    let debug = true;
    #[cfg(any(not(debug_assertions), test))]
    let debug = false;

    Ok(jni_new_object!(
        env,
        jni_str!("org/signal/ringrtc/BuildInfo"),
        (debug => boolean)
    )?)
}

/// Library initialization routine.
///
/// Sets up the logging infrastructure.
pub fn initialize(env: &mut Env) -> Result<()> {
    init_logging(env, Level::Debug)?;

    // Set a custom panic handler that uses the logger instead of
    // stderr, which is of no use on Android.
    panic::set_hook(Box::new(|panic_info| {
        error!("Critical error: {}", panic_info);
    }));

    Ok(())
}

/// Creates a new AndroidCallManager object.
pub fn create_call_manager(
    env: &mut Env,
    jni_call_manager: JObject,
    direct_pcf_borrowed_rc: jlong,
    group_pcf_borrowed_rc: jlong,
) -> Result<jlong> {
    let platform = AndroidPlatform::new(env, env.new_global_ref(jni_call_manager)?)?;

    let http_client = http::DelegatingClient::new(platform.try_clone()?);

    let direct_call_peer_connection_factory = unsafe {
        PeerConnectionFactory::from_native_factory(webrtc::Arc::from_borrowed(
            webrtc::ptr::BorrowedRc::from_ptr(
                direct_pcf_borrowed_rc as *const pcf::RffiPeerConnectionFactoryInterface,
            ),
        ))
    };

    let group_call_peer_connection_factory = if group_pcf_borrowed_rc != 0 {
        unsafe {
            Some(PeerConnectionFactory::from_native_factory(
                webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(
                    group_pcf_borrowed_rc as *const pcf::RffiPeerConnectionFactoryInterface,
                )),
            ))
        }
    } else {
        None
    };

    let call_manager = AndroidCallManager::new(
        platform,
        http_client,
        direct_call_peer_connection_factory,
        group_call_peer_connection_factory,
    )?;

    let call_manager_box = Box::new(call_manager);
    Ok(Box::into_raw(call_manager_box) as jlong)
}

/// Application notification updating the current user's UUID
pub fn set_self_uuid(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    uuid: JByteArray,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_self_uuid(env.convert_byte_array(uuid)?)
}

/// Adds an asset to the asset manager.
pub fn add_asset(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    asset_group: JString,
    file_path: JString,
    content: JByteArray,
) -> Result<()> {
    use crate::core::assets::AssetHandle;

    let asset_group: String = asset_group.try_to_string(env)?;

    let handle = if !content.is_null() {
        AssetHandle::Content(env.convert_byte_array(content)?)
    } else if !file_path.is_null() {
        let path: String = file_path.try_to_string(env)?;
        AssetHandle::FilePath(path)
    } else {
        return Err(anyhow::anyhow!(
            "addAsset requires either a filePath or content"
        ));
    };

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.add_asset(&asset_group, handle)
}

/// Application notification to start a new call
pub fn call(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    jni_remote: JObject,
    call_media_type: CallMediaType,
    local_device_id: DeviceId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let app_remote_peer = Arc::new(env.new_global_ref(jni_remote)?);
    call_manager.call(app_remote_peer, call_media_type, local_device_id);
    Ok(())
}

/// Application notification to proceed with a new call
#[allow(clippy::too_many_arguments)]
pub fn proceed(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    call_id: jlong,
    jni_call_context: JObject,
    call_config: CallConfig,
    audio_levels_interval: Option<Duration>,
    hide_ip: bool,
    ice_servers: IceServers,
    audio_track_borrowed_rc: *mut RffiAudioTrack,
    video_track_borrowed_rc: *mut RffiVideoTrack,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    let platform = call_manager.platform()?.try_clone()?;
    let android_call_context =
        AndroidCallContext::new(platform, env.new_global_ref(jni_call_context)?);
    if audio_track_borrowed_rc.is_null() {
        return Err(AndroidError::NullNativeAudioTrack.into());
    }
    let peer_connection_factory_rffi = call_manager
        .endpoint()
        .direct_call_peer_connection_factory()
        .rffi()
        .clone();
    // Safety: the Java CallContext owns both tracks and outlives this call.
    // `from_borrowed` takes RingRTC's own reference; Java keeps its own.
    // The video track is absent when the camera has no capturer.
    let outgoing_audio_track = media::AudioTrack::new(
        unsafe {
            webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(audio_track_borrowed_rc))
        },
        Some(peer_connection_factory_rffi.clone()),
    );
    let outgoing_video_track = if video_track_borrowed_rc.is_null() {
        None
    } else {
        Some(media::VideoTrack::new(
            unsafe {
                webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(
                    video_track_borrowed_rc,
                ))
            },
            Some(peer_connection_factory_rffi),
        ))
    };
    let local_media = LocalMedia {
        outgoing_audio_track,
        outgoing_video_track,
    };
    let ice_config = IceConfig {
        hide_ip,
        ice_servers,
    };
    call_manager.proceed(
        call_id,
        android_call_context,
        call_config,
        audio_levels_interval,
        local_media,
        ice_config,
        None,
    );
    Ok(())
}

/// Application notification that signal message was sent successfully
pub fn message_sent(call_manager: *mut AndroidCallManager, call_id: jlong) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    call_manager.message_sent(call_id);
    Ok(())
}

/// Application notification that signal message was not sent successfully
pub fn message_send_failure(call_manager: *mut AndroidCallManager, call_id: jlong) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    call_manager.message_send_failure(call_id);
    Ok(())
}

/// Application notification of local hangup
pub fn hangup(call_manager: *mut AndroidCallManager) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.hangup();
    Ok(())
}

/// Application notification cancelling a group call ring
pub fn cancel_group_ring(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    group_id: JByteArray,
    ring_id: jlong,
    reason: jint,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    let reason = if reason == -1 {
        None
    } else {
        Some(group_call::RingCancelReason::try_from(reason)?)
    };
    call_manager.cancel_group_ring(
        env.convert_byte_array(group_id)?,
        group_call::RingId::from(ring_id),
        reason,
    )
}

/// Application notification of received answer message
#[allow(clippy::too_many_arguments)]
pub fn received_answer(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    call_id: jlong,
    remote_peer: JObject,
    sender_device_id: DeviceId,
    opaque: JByteArray,
    sender_identity_key: JByteArray,
    receiver_identity_key: JByteArray,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    let remote_peer = Arc::new(env.new_global_ref(remote_peer)?);

    let opaque = if opaque.is_null() {
        return Err(RingRtcError::OptionValueNotSet(
            "received_answer()".to_owned(),
            "opaque".to_owned(),
        )
        .into());
    } else {
        env.convert_byte_array(opaque)?
    };

    let sender_identity_key = env.convert_byte_array(sender_identity_key)?;
    let receiver_identity_key = env.convert_byte_array(receiver_identity_key)?;
    call_manager.received_answer(
        remote_peer,
        call_id,
        signaling::ReceivedAnswer {
            answer: signaling::Answer::new(opaque)?,
            sender_device_id,
            sender_identity_key,
            receiver_identity_key,
        },
    );
    Ok(())
}

/// Application notification of received offer message
#[allow(clippy::too_many_arguments)]
pub fn received_offer(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    call_id: jlong,
    remote_peer: JObject,
    sender_device_id: DeviceId,
    opaque: JByteArray,
    age_sec: u64,
    call_media_type: CallMediaType,
    receiver_device_id: DeviceId,
    sender_identity_key: JByteArray,
    receiver_identity_key: JByteArray,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    let remote_peer = Arc::new(env.new_global_ref(remote_peer)?);

    let opaque = if opaque.is_null() {
        return Err(RingRtcError::OptionValueNotSet(
            "received_offer()".to_owned(),
            "opaque".to_owned(),
        )
        .into());
    } else {
        env.convert_byte_array(opaque)?
    };

    let sender_identity_key = env.convert_byte_array(sender_identity_key)?;
    let receiver_identity_key = env.convert_byte_array(receiver_identity_key)?;
    call_manager.received_offer(
        remote_peer,
        call_id,
        signaling::ReceivedOffer {
            offer: signaling::Offer::new(call_media_type, opaque)?,
            age: Duration::from_secs(age_sec),
            sender_device_id,
            receiver_device_id,
            sender_identity_key,
            receiver_identity_key,
        },
    );
    Ok(())
}

/// Application notification to add ICE candidates to a Connection
pub fn received_ice(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    call_id: jlong,
    remote_peer: JObject,
    sender_device_id: DeviceId,
    candidates: JObject,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    let remote_peer = Arc::new(env.new_global_ref(remote_peer)?);

    // Convert Java list of byte[] into Rust Vector of IceCandidate
    let jni_ice_candidates = jni::objects::JList::cast_local(env, candidates)?;
    let mut ice_candidates = Vec::new();
    let iterator = jni_ice_candidates.iter(env)?;
    while let Some(jni_ice_candidate) = iterator.next(env)? {
        // SAFETY: Java side must provide a `List<byte[]>`, so each element is `byte[]`.
        let jni_ice_candidate = unsafe { JByteArray::from_raw(env, jni_ice_candidate.as_raw()) };
        let opaque = env.convert_byte_array(jni_ice_candidate)?;
        ice_candidates.push(signaling::IceCandidate::new(opaque));
    }

    call_manager.received_ice(
        remote_peer,
        call_id,
        signaling::ReceivedIce {
            ice: signaling::Ice {
                candidates: ice_candidates,
            },
            sender_device_id,
        },
    );
    Ok(())
}

/// Application notification of received Hangup message
pub fn received_hangup(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    call_id: jlong,
    remote_peer: JObject,
    sender_device_id: DeviceId,
    hangup_type: signaling::HangupType,
    hangup_device_id: DeviceId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    let remote_peer = Arc::new(env.new_global_ref(remote_peer)?);

    call_manager.received_hangup(
        remote_peer,
        call_id,
        signaling::ReceivedHangup {
            sender_device_id,
            hangup: signaling::Hangup::from_type_and_device_id(hangup_type, hangup_device_id),
        },
    );
    Ok(())
}

/// Application notification of received Busy message
pub fn received_busy(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    call_id: jlong,
    remote_peer: JObject,
    sender_device_id: DeviceId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call_id = CallId::from(call_id);
    let remote_peer = Arc::new(env.new_global_ref(remote_peer)?);

    call_manager.received_busy(
        remote_peer,
        call_id,
        signaling::ReceivedBusy { sender_device_id },
    );
    Ok(())
}

/// Application notification of received call message.
pub fn received_call_message(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    sender_uuid: JByteArray,
    sender_device_id: DeviceId,
    local_device_id: DeviceId,
    message: JByteArray,
    message_age_sec: u64,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    let sender_uuid = if sender_uuid.is_null() {
        error!("Invalid sender_uuid");
        return Ok(());
    } else {
        env.convert_byte_array(sender_uuid)?
    };

    let message = if message.is_null() {
        error!("Invalid message");
        return Ok(());
    } else {
        env.convert_byte_array(message)?
    };

    call_manager.received_call_message(
        sender_uuid,
        sender_device_id,
        local_device_id,
        message,
        Duration::from_secs(message_age_sec),
    );
    Ok(())
}

/// Application notification of received HTTP response.
pub fn received_http_response(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    request_id: jlong,
    status_code: jint,
    body: JByteArray,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    let body = if body.is_null() {
        error!("Invalid body");
        return Ok(());
    } else {
        env.convert_byte_array(body)?
    };

    let response = http::Response {
        status: (status_code as u16).into(),
        body,
    };

    call_manager.received_http_response(request_id as u32, Some(response));
    Ok(())
}

/// Application notification of failed HTTP request.
pub fn http_request_failed(call_manager: *mut AndroidCallManager, request_id: jlong) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.received_http_response(request_id as u32, None);
    Ok(())
}

/// Application notification to accept the incoming call
pub fn accept_call(call_manager: *mut AndroidCallManager, call_id: jlong) -> Result<()> {
    let call_id = CallId::from(call_id);
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.accept_call(call_id);
    Ok(())
}

/// CMI request to get the active CallContext object (a raw jobject pointing to the Global ref)
pub fn get_active_call_context(call_manager: *mut AndroidCallManager) -> Result<jobject> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let call = call_manager.active_call()?;
    let android_call_context = call.call_context()?;

    Ok(android_call_context.to_jni().as_raw())
}

/// CMI request to set the audio status
pub fn set_audio_enable(call_manager: *mut AndroidCallManager, enable: bool) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    if let Ok(mut active_connection) = call_manager.active_connection() {
        active_connection.update_sender_status(signaling::SenderStatus {
            audio_enabled: Some(enable),
            ..Default::default()
        })
    } else {
        Ok(())
    }
}

/// CMI request to set the video status
pub fn set_video_enable(call_manager: *mut AndroidCallManager, enable: bool) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    if let Ok(mut active_connection) = call_manager.active_connection() {
        active_connection.update_sender_status(signaling::SenderStatus {
            video_enabled: Some(enable),
            ..Default::default()
        })
    } else {
        Ok(())
    }
}

/// CMI request to set whether the outgoing video is a screen share
pub fn set_outgoing_video_is_screenshare(
    call_manager: *mut AndroidCallManager,
    is_screenshare: bool,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    if let Ok(mut active_connection) = call_manager.active_connection() {
        active_connection.send_is_screenshare_update(is_screenshare)
    } else {
        Ok(())
    }
}

/// Request to update the data mode on the direct connection
pub fn update_data_mode(call_manager: *mut AndroidCallManager, data_mode: DataMode) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let mut active_connection = call_manager.active_connection()?;
    active_connection.inject_update_data_mode(data_mode)
}

/// CMI request to drop the active call
pub fn drop_call(call_manager: *mut AndroidCallManager, call_id: jlong) -> Result<()> {
    let call_id = CallId::from(call_id);
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.drop_call(call_id);
    Ok(())
}

/// CMI request to reset the Call Manager
pub fn reset(call_manager: *mut AndroidCallManager) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.reset();
    Ok(())
}

/// CMI request to close down the Call Manager.
///
/// This is a blocking call.
pub fn close(call_manager: *mut AndroidCallManager) -> Result<()> {
    // Convert the raw pointer back into a Box and let it go out of
    // scope when this function exits.
    let mut call_manager = unsafe { ptr_as_box(call_manager)? };
    call_manager.close()
}

// Call Links

pub fn read_call_link(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    sfu_url: JString,
    auth_credential_presentation: JByteArray,
    root_key: JByteArray,
    request_id: jlong,
) -> Result<()> {
    let sfu_url = sfu_url.try_to_string(env)?;
    let auth_credential_presentation = env.convert_byte_array(auth_credential_presentation)?;
    let root_key =
        call_links::CallLinkRootKey::try_from(env.convert_byte_array(root_key)?.as_slice())?;

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let platform = call_manager.platform()?.try_clone()?;
    call_links::read_call_link(
        call_manager.http_client(),
        &Cow::from(&sfu_url),
        root_key,
        &auth_credential_presentation,
        Box::new(move |result| {
            platform.handle_call_link_result(request_id as u32, result);
        }),
    );

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn create_call_link(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    sfu_url: JString,
    create_credential_presentation: JByteArray,
    root_key: JByteArray,
    admin_passkey: JByteArray,
    call_link_public_params: JByteArray,
    restrictions: jint,
    request_id: jlong,
) -> Result<()> {
    let sfu_url = sfu_url.try_to_string(env)?;
    let create_credential_presentation = env.convert_byte_array(create_credential_presentation)?;
    let root_key =
        call_links::CallLinkRootKey::try_from(env.convert_byte_array(root_key)?.as_slice())?;
    let admin_passkey = env.convert_byte_array(admin_passkey)?;
    let call_link_public_params = env.convert_byte_array(call_link_public_params)?;
    let restrictions = jint_to_restrictions(restrictions);

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let platform = call_manager.platform()?.try_clone()?;
    call_links::create_call_link(
        call_manager.http_client(),
        &Cow::from(&sfu_url),
        root_key,
        &create_credential_presentation,
        &admin_passkey,
        &call_link_public_params,
        restrictions,
        Box::new(move |result| {
            platform.handle_call_link_result(request_id as u32, result);
        }),
    );

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn update_call_link(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    sfu_url: JString,
    auth_credential_presentation: JByteArray,
    root_key: JByteArray,
    admin_passkey: JByteArray,
    new_name: JString,
    new_restrictions: jint,
    new_revoked: jint,
    request_id: jlong,
) -> Result<()> {
    let sfu_url = sfu_url.try_to_string(env)?;
    let auth_credential_presentation = env.convert_byte_array(auth_credential_presentation)?;
    let root_key =
        call_links::CallLinkRootKey::try_from(env.convert_byte_array(root_key)?.as_slice())?;
    let admin_passkey = env.convert_byte_array(admin_passkey)?;
    let new_name = if new_name.is_null() {
        None
    } else {
        Some(new_name.try_to_string(env)?)
    };
    let encrypted_name = new_name.map(|name| {
        let name: &str = &name;
        if name.is_empty() {
            vec![]
        } else {
            root_key.encrypt(name.as_bytes(), UnwrapErr(rand::rngs::SysRng))
        }
    });
    let new_restrictions = jint_to_restrictions(new_restrictions);
    let new_revoked = match new_revoked {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    };

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let platform = call_manager.platform()?.try_clone()?;
    call_links::update_call_link(
        call_manager.http_client(),
        &Cow::from(&sfu_url),
        root_key,
        &auth_credential_presentation,
        &CallLinkUpdateRequest {
            admin_passkey: &admin_passkey,
            encrypted_name: encrypted_name.as_deref(),
            restrictions: new_restrictions,
            revoked: new_revoked,
        },
        Box::new(move |result| {
            platform.handle_call_link_result(request_id as u32, result);
        }),
    );

    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn delete_call_link(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    sfu_url: JString,
    auth_credential_presentation: JByteArray,
    root_key: JByteArray,
    admin_passkey: JByteArray,
    request_id: jlong,
) -> Result<()> {
    let sfu_url = sfu_url.try_to_string(env)?;
    let auth_credential_presentation = env.convert_byte_array(auth_credential_presentation)?;
    let root_key =
        call_links::CallLinkRootKey::try_from(env.convert_byte_array(root_key)?.as_slice())?;
    let admin_passkey = env.convert_byte_array(admin_passkey)?;

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let platform = call_manager.platform()?.try_clone()?;
    call_links::delete_call_link(
        call_manager.http_client(),
        &Cow::from(&sfu_url),
        root_key,
        &auth_credential_presentation,
        &CallLinkDeleteRequest {
            admin_passkey: &admin_passkey,
        },
        Box::new(move |result| {
            platform.handle_empty_result(request_id as u32, result);
        }),
    );

    Ok(())
}

// Group Calls

/// Convert a byte[] with 32-byte chunks in to a GroupMember struct vector.
fn deserialize_to_group_member_info(
    mut serialized_group_members: Vec<u8>,
) -> Result<Vec<GroupMember>> {
    if !serialized_group_members.len().is_multiple_of(81) {
        error!(
            "Serialized buffer is not a multiple of 81: {}",
            serialized_group_members.len()
        );
        return Err(AndroidError::JniInvalidSerializedBuffer.into());
    }

    let mut group_members = Vec::new();
    for chunk in serialized_group_members.chunks_exact_mut(81) {
        group_members.push(GroupMember {
            user_id: chunk[..16].into(),
            member_id: chunk[16..].into(),
        })
    }

    Ok(group_members)
}

pub fn peek_group_call(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    request_id: jlong,
    sfu_url: JString,
    membership_proof: JByteArray,
    jni_serialized_group_members: JByteArray,
) -> Result<()> {
    let request_id = request_id as u32;

    let sfu_url = sfu_url.try_to_string(env)?;

    let membership_proof = env.convert_byte_array(membership_proof)?;

    let group_members =
        deserialize_to_group_member_info(env.convert_byte_array(jni_serialized_group_members)?)?;

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.peek_group_call(request_id, sfu_url, membership_proof, group_members);
    Ok(())
}

pub fn peek_call_link_call(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    request_id: jlong,
    sfu_url: JString,
    auth_credential_presentation: JByteArray,
    root_key: JByteArray,
) -> Result<()> {
    let request_id = request_id as u32;

    let sfu_url = sfu_url.try_to_string(env)?;

    let auth_credential_presentation = env.convert_byte_array(auth_credential_presentation)?;
    let root_key =
        call_links::CallLinkRootKey::try_from(env.convert_byte_array(root_key)?.as_slice())?;

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    let platform = call_manager.platform()?.try_clone()?;
    sfu::peek(
        call_manager.http_client(),
        &Cow::from(&sfu_url),
        PeekArgs {
            room_id_header: None,
            auth_header: auth_header_from_auth_credential(&auth_credential_presentation),
            member_resolver: Arc::new(CallLinkMemberResolver::from(&root_key)),
            call_link_root_key: Some(root_key),
        },
        Box::new(move |result| platform.handle_peek_result(request_id, result)),
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn create_group_call_client(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    group_id: JByteArray,
    sfu_url: JString,
    hkdf_extra_info: JByteArray,
    audio_levels_interval_millis: jint,
    dred_duration: jbyte,
    svc_config: JObject,
    native_audio_track_borrowed_rc: jlong,
    native_video_track_borrowed_rc: jlong,
) -> Result<group_call::ClientId> {
    let group_id = env.convert_byte_array(group_id)?;
    let sfu_url = sfu_url.try_to_string(env)?;
    let hkdf_extra_info = env.convert_byte_array(hkdf_extra_info)?;

    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    let peer_connection_factory = call_manager.endpoint().group_call_peer_connection_factory();

    // This is safe because the track given to us should still be alive.
    let outgoing_audio_track = media::AudioTrack::new(
        unsafe {
            webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(
                native_audio_track_borrowed_rc as *const media::RffiAudioTrack,
            ))
        },
        Some(peer_connection_factory.rffi().clone()),
    );

    // This is safe because the track given to us should still be alive.
    let outgoing_video_track = media::VideoTrack::new(
        unsafe {
            webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(
                native_video_track_borrowed_rc as *const media::RffiVideoTrack,
            ))
        },
        Some(peer_connection_factory.rffi().clone()),
    );

    let audio_levels_interval = if audio_levels_interval_millis <= 0 {
        None
    } else {
        Some(Duration::from_millis(audio_levels_interval_millis as u64))
    };

    let svc_config = jobject_to_svc_config(env, svc_config)?;

    call_manager.create_group_call_client(CreateGroupCallParams {
        group_id,
        sfu_url,
        hkdf_extra_info,
        audio_levels_interval,
        dred_duration: dred_duration as u8,
        svc_config,
        outgoing_audio_track,
        outgoing_video_track,
        incoming_video_sink: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn create_call_link_call_client(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    sfu_url: JString,
    endorsement_public_key: JByteArray,
    auth_presentation: JByteArray,
    root_key: JByteArray,
    admin_passkey: JByteArray,
    hkdf_extra_info: JByteArray,
    audio_levels_interval_millis: jint,
    dred_duration: jbyte,
    svc_config: JObject,
    native_audio_track_borrowed_rc: jlong,
    native_video_track_borrowed_rc: jlong,
) -> Result<group_call::ClientId> {
    let sfu_url = sfu_url.try_to_string(env)?;
    let endorsement_public_key = env.convert_byte_array(endorsement_public_key)?;
    let auth_presentation = env.convert_byte_array(auth_presentation)?;
    let root_key =
        call_links::CallLinkRootKey::try_from(env.convert_byte_array(root_key)?.as_slice())?;
    let admin_passkey = if admin_passkey.is_null() {
        None
    } else {
        Some(env.convert_byte_array(admin_passkey)?)
    };
    let hkdf_extra_info = env.convert_byte_array(hkdf_extra_info)?;

    let call_manager = unsafe { ptr_as_mut(call_manager)? };

    let peer_connection_factory = call_manager.endpoint().group_call_peer_connection_factory();

    // This is safe because the track given to us should still be alive.
    let outgoing_audio_track = media::AudioTrack::new(
        unsafe {
            webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(
                native_audio_track_borrowed_rc as *const media::RffiAudioTrack,
            ))
        },
        Some(peer_connection_factory.rffi().clone()),
    );

    // This is safe because the track given to us should still be alive.
    let outgoing_video_track = media::VideoTrack::new(
        unsafe {
            webrtc::Arc::from_borrowed(webrtc::ptr::BorrowedRc::from_ptr(
                native_video_track_borrowed_rc as *const media::RffiVideoTrack,
            ))
        },
        Some(peer_connection_factory.rffi().clone()),
    );

    let audio_levels_interval = if audio_levels_interval_millis <= 0 {
        None
    } else {
        Some(Duration::from_millis(audio_levels_interval_millis as u64))
    };

    let svc_config = jobject_to_svc_config(env, svc_config)?;

    call_manager.create_call_link_call_client(CreateCallLinkCallParams {
        sfu_url,
        endorsement_public_key: &endorsement_public_key,
        auth_presentation: &auth_presentation,
        root_key,
        admin_passkey,
        hkdf_extra_info,
        audio_levels_interval,
        dred_duration: dred_duration as u8,
        svc_config,
        outgoing_audio_track,
        outgoing_video_track,
        incoming_video_sink: None,
    })
}

pub fn delete_group_call_client(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.delete_group_call_client(client_id);
    Ok(())
}

pub fn connect(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.connect(client_id);
    Ok(())
}

pub fn join(call_manager: *mut AndroidCallManager, client_id: group_call::ClientId) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.join(client_id);
    Ok(())
}

pub fn leave(call_manager: *mut AndroidCallManager, client_id: group_call::ClientId) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.leave(client_id);
    Ok(())
}

pub fn disconnect(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.disconnect(client_id);
    Ok(())
}

pub fn set_outgoing_audio_muted(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    muted: bool,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_outgoing_audio_muted(client_id, muted);
    Ok(())
}

pub fn set_outgoing_audio_muted_remotely(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    source_demux_id: jlong,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_outgoing_audio_muted_remotely(client_id, source_demux_id as u32);
    Ok(())
}

pub fn send_remote_mute_request(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    target_demux_id: jlong,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.send_remote_mute_request(client_id, target_demux_id as u32);
    Ok(())
}

pub fn set_outgoing_video_muted(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    muted: bool,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_outgoing_video_muted(client_id, muted);
    Ok(())
}

pub fn set_presenting(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    presenting: bool,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_presenting(client_id, presenting);
    Ok(())
}

pub fn set_outgoing_group_call_video_is_screenshare(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    is_screenshare: bool,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_sharing_screen(client_id, is_screenshare);
    Ok(())
}

pub fn group_ring(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    recipient: JByteArray,
) -> Result<()> {
    let recipient = if recipient.is_null() {
        None
    } else {
        Some(env.convert_byte_array(recipient)?)
    };

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.group_ring(client_id, recipient);
    Ok(())
}

pub fn resend_media_keys(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.resend_media_keys(client_id);
    Ok(())
}

pub fn set_data_mode(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    data_mode: DataMode,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_data_mode(client_id, data_mode);
    Ok(())
}

pub fn request_video(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    jni_rendered_resolutions: JObject,
    active_speaker_height: jint,
) -> Result<()> {
    // Convert Java list of VideoRequest into Rust Vec<group_call::VideoRequest>.
    let jni_rendered_resolution_list =
        jni::objects::JList::cast_local(env, jni_rendered_resolutions)?;
    let mut rendered_resolutions: Vec<group_call::VideoRequest> = Vec::new();

    let iterator = jni_rendered_resolution_list.iter(env)?;
    while let Some(jni_rendered_resolution) = iterator.next(env)? {
        const LONG_TYPE: FieldSignature<'static> = jni_sig!(long);
        const INT_TYPE: FieldSignature<'static> = jni_sig!(int);
        const NULLABLE_INT_TYPE: FieldSignature<'static> = jni_sig!(java.lang.Integer);

        let demux_id = env
            .get_field(&jni_rendered_resolution, jni_str!("demuxId"), &LONG_TYPE)?
            .into_long()?;
        let demux_id = demux_id as u32;

        let width = env
            .get_field(&jni_rendered_resolution, jni_str!("width"), &INT_TYPE)?
            .into_int()?;
        let width = width as u16;

        let height = env
            .get_field(&jni_rendered_resolution, jni_str!("height"), &INT_TYPE)?
            .into_int()?;
        let height = height as u16;

        let framerate = env
            .get_field(
                &jni_rendered_resolution,
                jni_str!("framerate"),
                &NULLABLE_INT_TYPE,
            )?
            .into_object()?;
        let framerate = if framerate.is_null() {
            None
        } else {
            // We have java.lang.Integer, so we need to invoke the function to get the actual
            // int value that is attached to it.
            match env.call_method(framerate, jni_str!("intValue"), jni_sig!(() -> int), &[]) {
                Ok(jvalue) => {
                    match jvalue.into_int() {
                        Ok(int) => Some(int.to_owned() as u16),
                        Err(_) => {
                            // The framerate can be ignored.
                            None
                        }
                    }
                }
                Err(_) => {
                    // The framerate can be ignored.
                    None
                }
            }
        };

        let rendered_resolution = group_call::VideoRequest {
            demux_id,
            width,
            height,
            framerate,
        };

        rendered_resolutions.push(rendered_resolution);
    }

    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.request_video(
        client_id,
        rendered_resolutions,
        active_speaker_height as u16,
    );
    Ok(())
}

pub fn approve_user(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    other_user_id: JByteArray,
) -> Result<()> {
    let other_user_id = env.convert_byte_array(other_user_id)?;
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.approve_user(client_id, other_user_id);
    Ok(())
}

pub fn deny_user(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    other_user_id: JByteArray,
) -> Result<()> {
    let other_user_id = env.convert_byte_array(other_user_id)?;
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.deny_user(client_id, other_user_id);
    Ok(())
}

pub fn remove_client(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    other_client_demux_id: jlong,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.remove_client(client_id, other_client_demux_id as u32);
    Ok(())
}

pub fn block_client(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    other_client_demux_id: jlong,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.block_client(client_id, other_client_demux_id as u32);
    Ok(())
}

pub fn set_group_members(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    jni_serialized_group_members: JByteArray,
) -> Result<()> {
    let group_members =
        deserialize_to_group_member_info(env.convert_byte_array(jni_serialized_group_members)?)?;
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_group_members(client_id, group_members);
    Ok(())
}

pub fn set_membership_proof(
    env: &Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    proof: JByteArray,
) -> Result<()> {
    let proof = env.convert_byte_array(proof)?;
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.set_membership_proof(client_id, proof);
    Ok(())
}

pub fn react(
    env: &mut Env,
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    value: JString,
) -> Result<()> {
    let value: String = value.try_to_string(env)?;
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.react(client_id, value);
    Ok(())
}

pub fn raise_hand(
    call_manager: *mut AndroidCallManager,
    client_id: group_call::ClientId,
    raise: bool,
) -> Result<()> {
    let call_manager = unsafe { ptr_as_mut(call_manager)? };
    call_manager.raise_hand(client_id, raise);
    Ok(())
}

pub fn log_bookmark_message() {
    CallManager::<AndroidPlatform>::log_bookmark_message();
}

fn jint_to_restrictions(raw_restrictions: jint) -> Option<CallLinkRestrictions> {
    match raw_restrictions {
        0 => Some(CallLinkRestrictions::None),
        1 => Some(CallLinkRestrictions::AdminApproval),
        _ => None,
    }
}

fn jobject_to_svc_config(env: &mut Env, svc_config: JObject) -> Result<Option<SvcConfig>> {
    const STRING_TYPE: FieldSignature<'static> = jni_sig!(java.lang.String);
    const NULLABLE_INT_TYPE: FieldSignature<'static> = jni_sig!(java.lang.Integer);

    if svc_config.is_null() {
        return Ok(None);
    }

    let mode = env
        .get_field(&svc_config, jni_str!("mode"), &STRING_TYPE)?
        .into_object()?;
    let mode = env.cast_local::<JString>(mode)?.try_to_string(env)?;
    let mode_for_screenshare = env
        .get_field(&svc_config, jni_str!("modeForScreenshare"), &STRING_TYPE)?
        .into_object()?;
    let mode_for_screenshare = env
        .cast_local::<JString>(mode_for_screenshare)?
        .try_to_string(env)?;
    let max_bitrate_bps = env
        .get_field(&svc_config, jni_str!("maxBitrateBps"), &NULLABLE_INT_TYPE)?
        .into_object()?;
    let max_bitrate_bps = if max_bitrate_bps.is_null() {
        None
    } else {
        let value = env.call_method(
            max_bitrate_bps,
            jni_str!("intValue"),
            jni_sig!(() -> int),
            &[],
        )?;
        Some(value.into_int()?)
    };
    Ok(Some(SvcConfig {
        mode,
        mode_for_screenshare,
        max_bitrate_bps,
    }))
}
