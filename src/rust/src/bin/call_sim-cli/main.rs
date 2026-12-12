//
// Copyright 2023 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

mod endpoint;
mod network;
mod relay;
mod scenario;
mod util;
mod video;

use std::sync::Arc;

use anyhow::Result;
use base64::prelude::*;
use clap::Parser;
use fern::Dispatch;
use log::*;
use ringrtc::{
    common::{CallConfig, DataMode, DeviceId, units},
    core::group_call::GroupId,
    lite::sfu::{GroupMember, MembershipProof, UserId},
    webrtc::{
        media::{AUDIO_ADAPTATION_VERSION, AudioBandwidth, AudioDecoderConfig, AudioEncoderConfig},
        peer_connection_factory::{AudioConfig, AudioJitterBufferConfig, IceServer},
    },
};
use scenario::ScenarioCallTypeConfig;

use crate::{scenario::ScenarioManager, util::convert_relay_config_to_ice_servers};

#[derive(Parser, Debug)]
struct Args {
    /// Sets the name of the client.
    #[arg(long, default_value = "default")]
    name: String,

    /// If set, specifies the file to use for logging.
    #[arg(long)]
    log_file: Option<String>,

    /// How often to post stats to the log file.
    #[arg(long, default_value = "10")]
    stats_interval_secs: u16,

    /// How soon to post stats to the log file before the first interval.
    #[arg(long, default_value = "2")]
    stats_initial_offset_secs: u16,

    #[arg(long, default_value = "30")]
    call_summary_time_limit_secs: u16,

    /// Specifies the file (including path) to use for video input.
    ///
    /// Only supported in managed scenario mode at this time.
    /// The video file must be in raw YUV I420 format, and will be played at 30fps.
    ///
    /// If the file stem ends with a resolution in the format "@640x480",
    /// the width and height arguments can be omitted.
    #[arg(long)]
    input_video_file: Option<String>,

    #[arg(long, default_value_t = 0)]
    input_video_width: u32,

    #[arg(long, default_value_t = 0)]
    input_video_height: u32,

    #[arg(long, default_value_t = 0)]
    output_video_width: u32,

    #[arg(long, default_value_t = 0)]
    output_video_height: u32,

    #[arg(long)]
    output_video_file: Option<String>,

    /// The allowed bitrate for all media.
    #[arg(long, default_value = "2000", value_parser = clap::value_parser!(u16).range(30..))]
    allowed_bitrate_kbps: u16,

    /// The initial bitrate for encoding audio.
    #[arg(long, default_value = "32000", value_parser = clap::value_parser!(i32).range(500..))]
    initial_bitrate_bps: i32,

    /// The minimum bitrate for encoding audio.
    #[arg(long, default_value = "16000", value_parser = clap::value_parser!(i32).range(500..))]
    min_bitrate_bps: i32,

    /// The maximum bitrate for encoding audio.
    #[arg(long, default_value = "32000", value_parser = clap::value_parser!(i32).range(500..))]
    max_bitrate_bps: i32,

    /// The encoding bandwidth for audio.
    #[arg(long, default_value_t = AudioBandwidth::Auto, value_enum)]
    bandwidth: AudioBandwidth,

    /// The encoding complexity for audio.
    #[arg(long, default_value = "9", value_parser = clap::value_parser!(u8).range(0..=10))]
    complexity: u8,

    /// The size of an audio frame (ptime).
    #[arg(long, default_value = "20", value_parser = clap::builder::PossibleValuesParser::new(["20", "40", "60", "80", "100", "120"]))]
    initial_packet_size_ms: String,

    /// The minimum size of an audio frame (ptime).
    #[arg(long, default_value = "20", value_parser = clap::builder::PossibleValuesParser::new(["20", "40", "60", "80", "100", "120"]))]
    min_packet_size_ms: String,

    /// The maximum size of an audio frame (ptime).
    #[arg(long, default_value = "20", value_parser = clap::builder::PossibleValuesParser::new(["20", "40", "60", "80", "100", "120"]))]
    max_packet_size_ms: String,

    /// Whether to use CBR for encoding audio. False means VBR.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    cbr: bool,

    /// Whether to use DTX when encoding audio.
    #[arg(long, action = clap::ArgAction::Set, default_value = "false")]
    dtx: bool,

    /// Whether to use FEC when encoding audio.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    fec: bool,

    /// The duration of dred to use in 10ms units. Set to 0 to disable (default).
    #[arg(long, default_value = "0", value_parser = clap::value_parser!(u8).range(0..=100))]
    dred_duration: u8,

    /// Minimum packet loss percentage reported to encoder (0-100).
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=100))]
    min_packet_loss_percent: u8,

    /// Whether to adapt the audio encoding to the network.
    #[arg(long, action = clap::ArgAction::Set, default_value = "false")]
    enable_adaptation: bool,

    /// The decoding complexity for audio.
    #[arg(long, default_value = None, value_parser = clap::value_parser!(u8).range(0..=10))]
    decoder_complexity: Option<u8>,

    /// Specifies the path to the Opus DNN weights file.
    #[arg(long, default_value = "")]
    dnn_weights_path: String,

    /// Whether to enable transport-cc feedback for audio. This will allow the bitrate to vary
    /// between `min_bitrate_bps` and `max_bitrate_bps` when using CBR.
    #[arg(long, action = clap::ArgAction::Set, default_value = "false")]
    tcc: bool,

    /// Whether to enable the VP9 codec for video.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    vp9: bool,

    /// Whether to enable a high pass filter on audio input.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    high_pass_filter: bool,

    /// Whether to enable Acoustic Echo Cancellation (AEC) on audio input.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    aec: bool,

    /// Whether to enable Noise Suppression (NS) on audio input.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    ns: bool,

    /// Whether to enable Automatic Gain Control (AGC) on audio input.
    #[arg(long, action = clap::ArgAction::Set, default_value = "true")]
    agc: bool,

    /// Specifies the field trials to configure in WebRTC. The format of the string is
    /// "$FIELD_TRIAL_NAME/$FIELD_TRIAL_VALUE/" (concatenated for each field trial to configure).
    /// Note that if any field trials are configured, the string must end in a "/".
    #[arg(long, default_value = "")]
    field_trials: String,

    /// A list of relay server urls to provide to WebRTC for connectivity options.
    #[arg(long)]
    relay_urls: Vec<String>,

    /// A list of relay server ips to provide to WebRTC for connectivity options.
    #[arg(long)]
    relay_ips: Vec<String>,

    #[arg(long, default_value = "")]
    relay_username: String,

    #[arg(long, default_value = "")]
    relay_password: String,

    #[arg(long, default_value = "")]
    relay_hostname: Option<String>,

    /// Whether to force the use of relay servers or not.
    #[arg(long, action = clap::ArgAction::Set, default_value = "false")]
    force_relay: bool,

    #[arg(long, default_value = "50")]
    audio_jitter_buffer_max_packets: i32,

    #[arg(long, default_value = "0")]
    audio_jitter_buffer_min_delay_ms: i32,

    #[arg(long, default_value = "500")]
    audio_jitter_buffer_max_target_delay_ms: i32,

    #[arg(long, action = clap::ArgAction::Set, default_value = "false")]
    audio_jitter_buffer_fast_accelerate: bool,

    #[arg(long, default_value = "5000")]
    audio_rtcp_report_interval_ms: i32,

    /// The IP address of the client (the main interface to test with).
    #[arg(long, default_value = "")]
    ip: String,

    /// Deterministic loss percent to use to determine when to drop packets. This will
    /// turn on the injectable network using a UDP socket.
    #[arg(long)]
    deterministic_loss: Option<u8>,

    #[arg(short = 'g', long)]
    is_group_call: bool,

    /// Our UUID we use to identify our selves to the SFU. Should be a UUID.
    #[arg(long, value_parser = parse_uuid)]
    user_id: Option<UserId>,

    #[arg(long, default_value = "1")]
    device_id: DeviceId,

    /// URL that exposes both the HTTP API and UDP media ports
    #[arg(long)]
    sfu_url: Option<String>,

    /// Base64 encoded ID of the GroupV2
    #[arg(long, value_parser = parse_base64)]
    group_id: Option<GroupId>,

    /// Base64 encoded Membership Proof
    #[arg(long, value_parser = parse_base64)]
    membership_proof: Option<MembershipProof>,

    /// List of GroupMember info. Includes both the userId:memberId in base64 encoding.
    /// Formatted as `{userId}:{memberId}`.
    #[arg(short = 'm', long, value_delimiter = ',', value_parser = parse_group_member_info)]
    pub group_member_info: Option<Vec<GroupMember>>,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let fern_logger = Dispatch::new()
        .format(|out, message, record| {
            out.finish(format_args!(
                "[{} {} {}:{}] {}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
                record.level(),
                record.file().unwrap(),
                record.line().unwrap(),
                message
            ))
        })
        .level(LevelFilter::Debug);

    if let Some(log_file) = args.log_file {
        fern_logger
            .chain(std::io::stdout())
            .chain(fern::log_file(log_file)?)
            .apply()?;
    } else {
        fern_logger.chain(std::io::stdout()).apply()?;
    }

    // Show WebRTC logs via application Logger while debugging.
    ringrtc::webrtc::logging::set_logger(log::LevelFilter::Debug);

    info!("Setting field trials to {}", args.field_trials);

    let ice_servers = if args.relay_urls.is_empty() && args.relay_ips.is_empty() {
        vec![IceServer::none()]
    } else {
        convert_relay_config_to_ice_servers(
            args.relay_username,
            args.relay_password,
            args.relay_urls,
            args.relay_ips,
            args.relay_hostname,
        )
    };

    // Load Opus DNN weights model file if specified.
    let dnn_weights = if !args.dnn_weights_path.is_empty() {
        if let Ok(data) = std::fs::read(args.dnn_weights_path) {
            info!("Loaded Opus DNN weights file: {} bytes", data.len());
            Some(Arc::new(data))
        } else {
            error!("Could not load the Opus DNN weights file!");
            anyhow::bail!("Could not load the Opus DNN weights file!");
        }
    } else {
        None
    };

    // Create a call configuration that should be used for the call.
    let call_config = CallConfig {
        // This configuration is currently the same as `Normal`.
        data_mode: DataMode::Custom {
            max_bitrate: units::DataRate::from_kbps(args.allowed_bitrate_kbps as u64),
            max_group_call_receive_rate: units::DataRate::default(),
        },
        stats_interval_secs: args.stats_interval_secs,
        stats_initial_offset_secs: args.stats_initial_offset_secs,
        call_summary_time_limit_secs: args.call_summary_time_limit_secs,
        audio_config: AudioConfig {
            high_pass_filter_enabled: args.high_pass_filter,
            aec_enabled: args.aec,
            ns_enabled: args.ns,
            agc_enabled: args.agc,
        },
        audio_encoder_config: AudioEncoderConfig {
            initial_packet_size_ms: args
                .initial_packet_size_ms
                .parse()
                .expect("validated by clap"),
            min_packet_size_ms: args.min_packet_size_ms.parse().expect("validated by clap"),
            max_packet_size_ms: args.max_packet_size_ms.parse().expect("validated by clap"),
            initial_bitrate_bps: args.initial_bitrate_bps,
            min_bitrate_bps: args.min_bitrate_bps,
            max_bitrate_bps: args.max_bitrate_bps,
            bandwidth: args.bandwidth,
            complexity: args.complexity,
            adaptation_version: args.enable_adaptation.then_some(AUDIO_ADAPTATION_VERSION),
            enable_cbr: args.cbr,
            enable_dtx: args.dtx,
            enable_fec: args.fec,
            dred_duration: args.dred_duration,
            min_packet_loss_percent: args.min_packet_loss_percent,
            dnn_weights: dnn_weights.as_ref().map(Arc::clone),
        },
        audio_decoder_config: AudioDecoderConfig {
            complexity: args.decoder_complexity,
            dnn_weights,
        },
        enable_tcc_audio: args.tcc,
        audio_jitter_buffer_config: AudioJitterBufferConfig {
            max_packets: args.audio_jitter_buffer_max_packets,
            min_delay_ms: args.audio_jitter_buffer_min_delay_ms,
            max_target_delay_ms: args.audio_jitter_buffer_max_target_delay_ms,
            fast_accelerate: args.audio_jitter_buffer_fast_accelerate,
        },
        audio_rtcp_report_interval_ms: args.audio_rtcp_report_interval_ms,
        enable_vp9_encode: args.vp9,
        enable_vp9_decode: args.vp9,
        enable_h265_encode: false,
        enable_h265_decode: false,
    };

    let mut scenario = ScenarioManager::new()?;
    let call_type_config = if args.is_group_call {
        ScenarioCallTypeConfig::GroupCallConfig {
            sfu_url: args.sfu_url.expect("sfu url should be provided"),
            group_id: args.group_id.expect("group_id should be provided"),
            membership_proof: args
                .membership_proof
                .expect("membership proof should be provided"),
            group_member_info: args
                .group_member_info
                .expect("group_member_info should be provided"),
        }
    } else {
        ScenarioCallTypeConfig::DirectCallConfig {
            ice_servers,
            force_relay: args.force_relay,
        }
    };
    scenario.run(
        &args.name,
        &args.ip,
        args.user_id,
        args.device_id,
        call_config,
        scenario::ScenarioConfig {
            video_width: args.input_video_width,
            video_height: args.input_video_height,
            video_input: args.input_video_file.map(Into::into),
            output_video_width: args.output_video_width,
            output_video_height: args.output_video_height,
            video_output: args.output_video_file.map(Into::into),
            deterministic_loss: args.deterministic_loss,
            call_type_config,
            field_trials: args.field_trials.to_string(),
        },
    );

    Ok(())
}

fn parse_base64(s: &str) -> Result<GroupId, String> {
    BASE64_STANDARD.decode(s).map_err(|e| e.to_string())
}

// parses output of ringrtc::core::util::uuid_to_string
fn parse_uuid(id: &str) -> Result<UserId, String> {
    util::string_to_uuid(id).map_err(|e| e.to_string())
}

/// parses base64 encoded, then formatted as `{base 64 userId}:{base64 memberId}`
fn parse_group_member_info(s: &str) -> Result<GroupMember, String> {
    let splits = s.split(':').collect::<Vec<_>>();
    if splits.len() != 2 {
        return Err(format!("expected `<userId>:<memberId>`, got `{s}`"));
    }
    let user_id = BASE64_STANDARD
        .decode(splits[0])
        .map_err(|e| format!("could not base64 decode user_id: {e}"))?;
    let member_id = BASE64_STANDARD
        .decode(splits[1])
        .map_err(|e| format!("could not base64 decode member_id: {e}"))?;
    Ok(GroupMember { user_id, member_id })
}
