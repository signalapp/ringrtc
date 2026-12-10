//
// Copyright 2019-2021 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

import {
  CallLinkState,
  CallLinkRestrictions,
  CallLinkRootKey,
} from './CallLinks';
import type { CallSummary } from './CallSummary';
import Native from './Native';

const INVALID_CLIENT_ID = 0;

export const callIdFromEra: (era: string) => CallId = Native.callIdFromEra;

export function callIdFromRingId(ringId: bigint): CallId {
  return BigInt.asUintN(64, ringId);
}

class Config {
  field_trials: Record<string, string> | undefined;
}

class NativeCallManager {
  // Read by Rust
  private readonly observer: CallManagerCallbacks;

  constructor(observer: CallManagerCallbacks) {
    this.observer = observer;
    this.createCallEndpoint(new Config());
  }

  setConfig(config: Config) {
    this.createCallEndpoint(config);
  }

  private createCallEndpoint(config: Config) {
    const fieldTrials = {
      'RingRTC-AnyAddressPortsKillSwitch': 'Enabled',
      'RingRTC-PruneTurnPorts': 'Enabled',
      'WebRTC-Audio-NetEqSmartFlushing': 'enabled:false',
      'WebRTC-Bwe-ProbingConfiguration':
        'skip_if_est_larger_than_fraction_of_max:0.99,probe_max_allocation_without_alr:false',
      'WebRTC-IncreaseIceCandidatePriorityHostSrflx': 'Enabled',
      ...config.field_trials,
    };

    const fieldTrialsString =
      Object.entries(fieldTrials)
        .map(([k, v]) => `${k}/${v}`)
        .join('/') + '/';
    Object.defineProperty(this, Native.callEndpointPropertyKey, {
      configurable: true, // allows it to be changed
      get() {
        const callEndpoint = Native.createCallEndpoint(this, fieldTrialsString);

        Object.defineProperty(this, Native.callEndpointPropertyKey, {
          configurable: true, // allows it to be changed
          value: callEndpoint,
        });
        // oxlint-disable-next-line typescript/no-unsafe-return
        return callEndpoint;
      },
    });
  }
}

// Mirror methods onto NativeCallManager.
// This is done through direct assignment rather than wrapper methods to avoid indirection.
(NativeCallManager.prototype as any).setSelfUuid = Native.cm_setSelfUuid;
(NativeCallManager.prototype as any).addAsset = Native.cm_addAsset;
(NativeCallManager.prototype as any).createOutgoingCall =
  Native.cm_createOutgoingCall;
(NativeCallManager.prototype as any).proceed = Native.cm_proceed;
(NativeCallManager.prototype as any).accept = Native.cm_accept;
(NativeCallManager.prototype as any).ignore = Native.cm_ignore;
(NativeCallManager.prototype as any).hangup = Native.cm_hangup;
(NativeCallManager.prototype as any).cancelGroupRing =
  Native.cm_cancelGroupRing;
(NativeCallManager.prototype as any).signalingMessageSent =
  Native.cm_signalingMessageSent;
(NativeCallManager.prototype as any).signalingMessageSendFailed =
  Native.cm_signalingMessageSendFailed;
(NativeCallManager.prototype as any).updateDataMode = Native.cm_updateDataMode;
(NativeCallManager.prototype as any).receivedOffer = Native.cm_receivedOffer;
(NativeCallManager.prototype as any).receivedAnswer = Native.cm_receivedAnswer;
(NativeCallManager.prototype as any).receivedIceCandidates =
  Native.cm_receivedIceCandidates;
(NativeCallManager.prototype as any).receivedHangup = Native.cm_receivedHangup;
(NativeCallManager.prototype as any).receivedBusy = Native.cm_receivedBusy;
(NativeCallManager.prototype as any).receivedCallMessage =
  Native.cm_receivedCallMessage;
(NativeCallManager.prototype as any).receivedHttpResponse =
  Native.cm_receivedHttpResponse;
(NativeCallManager.prototype as any).httpRequestFailed =
  Native.cm_httpRequestFailed;
(NativeCallManager.prototype as any).setOutgoingAudioEnabled =
  Native.cm_setOutgoingAudioEnabled;
(NativeCallManager.prototype as any).setMicrophoneWarmupEnabled =
  Native.cm_setMicrophoneWarmupEnabled;
(NativeCallManager.prototype as any).setOutgoingVideoEnabled =
  Native.cm_setOutgoingVideoEnabled;
(NativeCallManager.prototype as any).setOutgoingVideoIsScreenShare =
  Native.cm_setOutgoingVideoIsScreenShare;
(NativeCallManager.prototype as any).sendVideoFrame = Native.cm_sendVideoFrame;
(NativeCallManager.prototype as any).receiveVideoFrame =
  Native.cm_receiveVideoFrame;
(NativeCallManager.prototype as any).receiveGroupCallVideoFrame =
  Native.cm_receiveGroupCallVideoFrame;
(NativeCallManager.prototype as any).createGroupCallClient =
  Native.cm_createGroupCallClient;
(NativeCallManager.prototype as any).createCallLinkCallClient =
  Native.cm_createCallLinkCallClient;
(NativeCallManager.prototype as any).deleteGroupCallClient =
  Native.cm_deleteGroupCallClient;
(NativeCallManager.prototype as any).connect = Native.cm_connect;
(NativeCallManager.prototype as any).join = Native.cm_join;
(NativeCallManager.prototype as any).leave = Native.cm_leave;
(NativeCallManager.prototype as any).disconnect = Native.cm_disconnect;
(NativeCallManager.prototype as any).groupRing = Native.cm_groupRing;
(NativeCallManager.prototype as any).groupReact = Native.cm_groupReact;
(NativeCallManager.prototype as any).groupRaiseHand = Native.cm_groupRaiseHand;
(NativeCallManager.prototype as any).setOutgoingAudioMuted =
  Native.cm_setOutgoingAudioMuted;
(NativeCallManager.prototype as any).setOutgoingAudioMutedRemotely =
  Native.cm_setOutgoingAudioMutedRemotely;
(NativeCallManager.prototype as any).sendRemoteMuteRequest =
  Native.cm_sendRemoteMuteRequest;
(NativeCallManager.prototype as any).setIncomingAudioMuted =
  Native.cm_setIncomingAudioMuted;
(NativeCallManager.prototype as any).setIncomingAudioVolume =
  Native.cm_setIncomingAudioVolume;
(NativeCallManager.prototype as any).setOutgoingVideoMuted =
  Native.cm_setOutgoingVideoMuted;
(NativeCallManager.prototype as any).setOutgoingGroupCallVideoIsScreenShare =
  Native.cm_setOutgoingGroupCallVideoIsScreenShare;
(NativeCallManager.prototype as any).setPresenting = Native.cm_setPresenting;
(NativeCallManager.prototype as any).resendMediaKeys =
  Native.cm_resendMediaKeys;
(NativeCallManager.prototype as any).setDataMode = Native.cm_setDataMode;
(NativeCallManager.prototype as any).requestVideo = Native.cm_requestVideo;
(NativeCallManager.prototype as any).approveUser = Native.cm_approveUser;
(NativeCallManager.prototype as any).denyUser = Native.cm_denyUser;
(NativeCallManager.prototype as any).removeClient = Native.cm_removeClient;
(NativeCallManager.prototype as any).blockClient = Native.cm_blockClient;
(NativeCallManager.prototype as any).setGroupMembers =
  Native.cm_setGroupMembers;
(NativeCallManager.prototype as any).setMembershipProof =
  Native.cm_setMembershipProof;
(NativeCallManager.prototype as any).readCallLink = Native.cm_readCallLink;
(NativeCallManager.prototype as any).createCallLink = Native.cm_createCallLink;
(NativeCallManager.prototype as any).updateCallLink = Native.cm_updateCallLink;
(NativeCallManager.prototype as any).deleteCallLink = Native.cm_deleteCallLink;
(NativeCallManager.prototype as any).peekGroupCall = Native.cm_peekGroupCall;
(NativeCallManager.prototype as any).peekCallLinkCall =
  Native.cm_peekCallLinkCall;
(NativeCallManager.prototype as any).getAudioInputs = Native.cm_getAudioInputs;
(NativeCallManager.prototype as any).setAudioInputById =
  Native.cm_setAudioInputById;
(NativeCallManager.prototype as any).getAudioOutputs =
  Native.cm_getAudioOutputs;
(NativeCallManager.prototype as any).setAudioOutputById =
  Native.cm_setAudioOutputById;
(NativeCallManager.prototype as any).setVoiceProcessingEnabled =
  Native.cm_setVoiceProcessingEnabled;
(NativeCallManager.prototype as any).processEvents = Native.cm_processEvents;
(NativeCallManager.prototype as any).setRtcStatsInterval =
  Native.cm_setRtcStatsInterval;
(NativeCallManager.prototype as any).logBookmarkMessage =
  Native.cm_logBookmarkMessage;

type GroupId = Uint8Array<ArrayBuffer>;
type GroupCallUserId = Uint8Array<ArrayBuffer>;

export type PeekDeviceInfo = {
  demuxId: number;
  userId?: GroupCallUserId;
};

export type Reaction = {
  demuxId: number;
  value: string;
};

/** type returned by Rust */
export type RawPeekInfo = {
  devices: Array<PeekDeviceInfo>;
  creator?: GroupCallUserId;
  eraId?: string;
  maxDevices?: number;
  /** @deprecated Use {@link #deviceCountIncludingPendingDevices} and {@link #deviceCountExcludingPendingDevices} as appropriate */
  deviceCount: number;
  deviceCountIncludingPendingDevices: number;
  deviceCountExcludingPendingDevices: number;
  pendingUsers: Array<GroupCallUserId>;
  callLinkState?: RawCallLinkState;
};

/** type derived from RawPeekInfo */
export type PeekInfo = {
  devices: Array<PeekDeviceInfo>;
  creator?: GroupCallUserId;
  eraId?: string;
  maxDevices?: number;
  /** @deprecated Use {@link #deviceCountIncludingPendingDevices} and {@link #deviceCountExcludingPendingDevices} as appropriate */
  deviceCount: number;
  deviceCountIncludingPendingDevices: number;
  deviceCountExcludingPendingDevices: number;
  pendingUsers: Array<GroupCallUserId>;
  callLinkState?: CallLinkState;
};

export enum PeekStatusCodes {
  EXPIRED_CALL_LINK = 703,
  INVALID_CALL_LINK = 704,
}

// In sync with WebRTC's PeerConnection.AdapterType.
// Despite how it looks, this is not an option set.
// A network adapter type can only be one of the listed values.
// And there are a few oddities to note:
// - Cellular means we don't know if it's 2G, 3G, 4G, 5G, ...
//   If we know, it will be one of those corresponding enum values.
//   This means to know if something is cellular or not, you must
//   check all of those values.
// - Default means we don't know the adapter type (like Unknown)
//   but it's because we bound to the default IP address (0.0.0.0)
//   so it's probably the default adapter (wifi if available, for example)
//   This is unlikely to happen in practice.
enum NetworkAdapterType {
  Unknown = 0,
  Ethernet = 1 << 0,
  Wifi = 1 << 1,
  Cellular = 1 << 2,
  Vpn = 1 << 3,
  Loopback = 1 << 4,
  Default = 1 << 5,
  Cellular2G = 1 << 6,
  Cellular3G = 1 << 7,
  Cellular4G = 1 << 8,
  Cellular5G = 1 << 9,
}

// Information about the network route being used for sending audio/video/data
export class NetworkRoute {
  localAdapterType: NetworkAdapterType;

  constructor() {
    this.localAdapterType = NetworkAdapterType.Unknown;
  }
}

// Range of 0-32767 where 0 is silence.
export type RawAudioLevel = number;
// Range of 0-1 where 0 is silence.
export type NormalizedAudioLevel = number;

export class ReceivedAudioLevel {
  demuxId: number; // UInt32
  level: RawAudioLevel;

  constructor(demuxId: number, level: RawAudioLevel) {
    this.demuxId = demuxId;
    this.level = level;
  }
}

type RawCallLinkState = {
  name: string;
  rawRestrictions: number;
  revoked: boolean;
  expiration: Date;
  rootKey: Uint8Array<ArrayBuffer>;
};

function normalizeAudioLevel(raw: RawAudioLevel): NormalizedAudioLevel {
  return raw / 32767;
}

function rawCallLinkStateToCallLinkState(
  raw: RawCallLinkState | undefined
): CallLinkState | undefined {
  if (raw) {
    let restrictions: CallLinkRestrictions;
    switch (raw.rawRestrictions) {
      case 0:
        restrictions = CallLinkRestrictions.None;
        break;
      case 1:
        restrictions = CallLinkRestrictions.AdminApproval;
        break;
      default:
        restrictions = CallLinkRestrictions.Unknown;
        break;
    }
    return new CallLinkState(
      raw.name,
      restrictions,
      raw.revoked,
      raw.expiration,
      new CallLinkRootKey(raw.rootKey)
    );
  }
  return undefined;
}

function rawPeekInfoToPeekInfo(raw: RawPeekInfo): PeekInfo {
  return {
    ...raw,
    callLinkState: rawCallLinkStateToCallLinkState(raw.callLinkState),
  };
}

class Requests<T> {
  private readonly _resolveById = new Map<
    number,
    [(response: T) => void, (error: Error) => void]
  >();
  private _nextId = 1;

  add(): [number, Promise<T>] {
    const id = this._nextId++;
    const promise = new Promise<T>((resolve, reject) => {
      this._resolveById.set(id, [resolve, reject]);
    });
    return [id, promise];
  }

  resolve(id: number, response: T): boolean {
    const callbacks = this._resolveById.get(id);
    if (!callbacks) {
      return false;
    }
    callbacks[0](response);
    this._resolveById.delete(id);
    return true;
  }

  reject(id: number, error: Error) {
    const callbacks = this._resolveById.get(id);
    if (!callbacks) {
      return false;
    }
    callbacks[1](error);
    this._resolveById.delete(id);
    return true;
  }
}

export class AudioDeviceInitError extends Error {
  readonly #audioDevice: AudioDevice | undefined;

  constructor(device?: AudioDevice) {
    super(
      `AudioDeviceInitError: ${JSON.stringify(cleanAudioDeviceForLogging(device))}`
    );
    this.#audioDevice = device;
  }

  get audioDevice(): AudioDevice | undefined {
    return this.#audioDevice;
  }
}

class CallInfo {
  isVideoCall: boolean;
  receivedAtCounter: number;
  receivedAtDate: number;

  constructor(
    isVideoCall: boolean,
    receivedAtCounter: number,
    receivedAtDate: number
  ) {
    this.isVideoCall = isVideoCall;
    this.receivedAtCounter = receivedAtCounter;
    this.receivedAtDate = receivedAtDate;
  }
}

export type EmptyObj = Record<PropertyKey, never>;

export type HttpResult<T> =
  | { success: true; value: T }
  | { success: false; errorStatusCode: number };

class Logger {
  private readonly onLogMessage: (
    level: number,
    fileName: string,
    line: number,
    message: string
  ) => void;

  constructor(
    onLogMessage: (
      level: number,
      fileName: string,
      line: number,
      message: string
    ) => void
  ) {
    this.onLogMessage = onLogMessage;
  }

  logError(cls: string, message: string): void {
    this.onLogMessage(
      CallLogLevel.Error,
      'Service.ts',
      0,
      cls + ': ' + message
    );
  }

  logWarn(cls: string, message: string): void {
    this.onLogMessage(CallLogLevel.Warn, 'Service.ts', 0, cls + ': ' + message);
  }

  // Called from here
  logInfo(cls: string, message: string): void {
    this.onLogMessage(CallLogLevel.Info, 'Service.ts', 0, cls + ': ' + message);
  }
}

export class RingRTCType {
  private readonly callManager: CallManager;
  private _call: Call | null;
  private readonly _groupCallByClientId: Map<GroupCallClientId, GroupCall>;
  private readonly _peekRequests: Requests<HttpResult<PeekInfo>>;
  private readonly _callLinkRequests: Requests<HttpResult<CallLinkState>>;
  private readonly _emptyRequests: Requests<HttpResult<undefined>>;
  private readonly _audioDeviceRequests: Requests<AudioDevice | undefined>;
  private readonly _logger: Logger;

  // A map to hold call information not maintained in RingRTC.
  private readonly _callInfoByCallId: Map<string, CallInfo>;

  private getCallInfoKey(callId: CallId): string {
    return callId.toString();
  }

  // Set by UX
  handleOutgoingSignaling:
    | ((remoteUserId: UserId, message: CallingMessage) => Promise<boolean>)
    | null = null;

  handleIncomingCall: ((call: Call) => Promise<boolean>) | null = null;

  handleStartCall: ((call: Call) => Promise<boolean>) | null = null;

  handleOutputDeviceChanged:
    | ((devices: AudioDeviceList) => Promise<void>)
    | null = null;

  handleInputDeviceChanged:
    | ((devices: AudioDeviceList) => Promise<void>)
    | null = null;

  handleSettleStartPlayback:
    | ((success: boolean, device: AudioDevice | undefined) => Promise<void>)
    | null = null;

  handleSettleStartRecording:
    | ((success: boolean, device: AudioDevice | undefined) => Promise<void>)
    | null = null;

  handleRejectedIncomingCallRequest:
    | ((
        callId: CallId,
        remoteUserId: UserId,
        reason: CallRejectReason,
        ageSec: number,
        wasVideoCall: boolean,
        receivedAtCounter: number | undefined,
        receivedAtDate: number | undefined
      ) => void)
    | null = null;

  handleLogMessage:
    | ((
        level: CallLogLevel,
        fileName: string,
        line: number,
        message: string
      ) => void)
    | null = null;

  handleSendHttpRequest:
    | ((
        requestId: number,
        url: string,
        method: HttpMethod,
        headers: { [name: string]: string },
        body: Uint8Array<ArrayBuffer> | undefined
      ) => void)
    | null = null;

  handleSendCallMessage:
    | ((
        recipientUuid: Uint8Array<ArrayBuffer>,
        message: Uint8Array<ArrayBuffer>,
        urgency: CallMessageUrgency
      ) => void)
    | null = null;

  handleSendCallMessageToGroup:
    | ((
        groupId: GroupId,
        message: Uint8Array<ArrayBuffer>,
        urgency: CallMessageUrgency,
        overrideRecipients: Array<Uint8Array<ArrayBuffer>>
      ) => void)
    | null = null;

  handleSendCallMessageToAdhocGroup:
    | ((
        message: Uint8Array<ArrayBuffer>,
        urgency: CallMessageUrgency,
        expiration: Date,
        recipientsAndEndorsements: Array<{
          recipientId: Uint8Array<ArrayBuffer>;
          endorsement: Uint8Array<ArrayBuffer>;
        }>
      ) => void)
    | null = null;

  handleGroupCallRingUpdate:
    | ((
        groupId: GroupId,
        ringId: bigint,
        sender: GroupCallUserId,
        update: RingUpdate
      ) => void)
    | null = null;

  handleRtcStatsReport: ((reportJson: string) => void) | null = null;

  constructor() {
    this.callManager = new NativeCallManager(this) as unknown as CallManager;
    this._call = null;
    this._groupCallByClientId = new Map();
    this._peekRequests = new Requests();
    this._callLinkRequests = new Requests();
    this._emptyRequests = new Requests();
    this._audioDeviceRequests = new Requests();
    this._callInfoByCallId = new Map();
    this._logger = new Logger((level, fileName, line, message) => {
      this.onLogMessage(level, fileName, line, message);
    });
  }

  setConfig(config: Config): void {
    this.callManager.setConfig(config);
  }

  // Called by UX
  setSelfUuid(uuid: Uint8Array<ArrayBuffer>): void {
    this.callManager.setSelfUuid(uuid);
  }

  // Called by UX
  addAsset(
    assetGroup: string,
    asset: { filePath: string } | { content: Uint8Array<ArrayBuffer> }
  ): void {
    const filePath = 'filePath' in asset ? asset.filePath : null;
    const content = 'content' in asset ? asset.content : null;
    this.callManager.addAsset(assetGroup, filePath, content);
  }

  // Called by UX
  startOutgoingCall(
    remoteUserId: UserId,
    isVideoCall: boolean,
    localDeviceId: DeviceId
  ): Call {
    const callId = this.callManager.createOutgoingCall(
      remoteUserId,
      isVideoCall,
      localDeviceId
    );
    const isIncoming = false;
    const call = new Call(
      this.callManager,
      remoteUserId,
      callId,
      isIncoming,
      isVideoCall,
      CallState.Prering,
      this._logger
    );
    this._call = call;
    return call;
  }

  // Called by UX
  cancelGroupRing(
    groupId: GroupId,
    ringId: bigint,
    reason: RingCancelReason | null
  ): void {
    this.callManager.cancelGroupRing(groupId, ringId.toString(), reason);
  }

  // Called by Rust
  onStartOutgoingCall(remoteUserId: UserId, callId: CallId): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    call.callId = callId;

    const handleStartCall = this.handleStartCall;
    if (!handleStartCall) {
      call.ignore();
      return;
    }

    handleStartCall(call)
      .then(result => {
        if (!result) {
          this.logWarn(
            'RingRTC.handleStartCall failed for outgoing call. Call ignored.'
          );
          call.ignore();
        }
      })
      .catch(e => {
        this.logError(`RingRTC.handleStartCall exception: ${e}`);
        call.ignore();
      });
  }

  // Called by Rust
  onStartIncomingCall(
    remoteUserId: UserId,
    callId: CallId,
    isVideoCall: boolean
  ): void {
    // Temporary: Force hangup in all glare scenarios until handled gracefully.
    // In case of a glare loser, an incoming call will be generated right
    // after the outgoing call is ended. In that case, ignore it once.
    if (
      this._call &&
      (this._call.endedReason === CallEndReason.RemoteGlare ||
        this._call.endedReason === CallEndReason.RemoteReCall)
    ) {
      this._call.endedReason = undefined;
      // EVIL HACK: We are the "loser" of a glare collision and have ended the outgoing call
      // and are now receiving the incoming call from the remote side (the "winner").
      // However, the Desktop client has a bug where it re-orders the events so that
      // instead of seeing ("outgoing call ended", "incoming call"), it sees
      // ("incoming call", "call ended") and it gets messed up.
      // The solution?  Delay processing the incoming call.
      setTimeout(() => {
        this.onStartIncomingCall(remoteUserId, callId, isVideoCall);
      }, 500);
      return;
    }

    const isIncoming = true;
    const call = new Call(
      this.callManager,
      remoteUserId,
      callId,
      isIncoming,
      isVideoCall,
      CallState.Prering,
      this._logger
    );
    const { handleIncomingCall, handleStartCall } = this;
    if (!handleIncomingCall || !handleStartCall) {
      call.ignore();
      return;
    }
    this._call = call;

    handleIncomingCall(call)
      .then(success => {
        if (!success) {
          this.logWarn(
            'RingRTC.handleIncomingCall failed for incoming call. Call ignored.'
          );
          call.ignore();
        } else {
          handleStartCall(call)
            .then(innerSuccess => {
              if (!innerSuccess) {
                this.logWarn(
                  'RingRTC.handleStartCall failed for incoming call. Call ignored.'
                );
                call.ignore();
              }
            })
            .catch(e => {
              this.logError(`RingRTC.handleStartCall exception: ${e}`);
              call.ignore();
            });
        }
      })
      .catch(e => {
        this.logError(`RingRTC.handleIncomingCall exception: ${e}`);
        call.ignore();
      });
  }

  proceed(callId: CallId, settings: CallSettings): void {
    this.callManager.proceed(
      callId,
      settings.iceServers,
      settings.hideIp,
      {
        dataMode: settings.dataMode,
        dredDuration: settings.dredDuration ?? 0,
        enableVp9Encode: settings.enableVp9Encode ?? true,
        enableVp9Decode: settings.enableVp9Decode ?? true,
        statsIntervalSecs: settings.statsIntervalSecs,
      },
      settings.audioLevelsIntervalMillis || 0
    );
  }

  // Called by Rust
  onCallState(remoteUserId: UserId, state: CallState): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }
    call.state = state;
  }

  // Called by Rust
  onCallRejected(
    remoteUserId: UserId,
    callId: CallId,
    reason: CallRejectReason,
    ageSec: number
  ): void {
    const callInfo = this._callInfoByCallId.get(this.getCallInfoKey(callId));
    const { isVideoCall, receivedAtCounter, receivedAtDate } = callInfo || {
      isVideoCall: false,
      receivedAtCounter: undefined,
      receivedAtDate: undefined,
    };

    const call = this._call;
    if (call && reason == CallRejectReason.ReceivedOfferWithGlare) {
      // The current call is the outgoing call.
      // The rejected call is the incoming call.
      // We're the "winner", so ignore the incoming call and keep going with the outgoing call.
      return;
    }

    // If there is no call or the remoteUserId doesn't match that of the current
    // call, or if one of the "receive offer while already in a call or because
    // it expired" reasons are provided, don't end the current call, because
    // there isn't one for this Ended notification, just update the call history.
    // If the incoming call ends while in the prering state, also immediately
    // update the call history because it is just a replay of messages.
    if (
      !call ||
      call.remoteUserId !== remoteUserId ||
      reason === CallRejectReason.ReceivedOfferWhileActive ||
      reason === CallRejectReason.ReceivedOfferExpired ||
      (call.state === CallState.Prering && call.isIncoming)
    ) {
      if (this.handleRejectedIncomingCallRequest) {
        this.handleRejectedIncomingCallRequest(
          callId,
          remoteUserId,
          reason,
          ageSec,
          isVideoCall,
          receivedAtCounter,
          receivedAtDate
        );
      }
    }
  }

  // Called by Rust
  onCallEnded(
    remoteUserId: UserId,
    callId: CallId,
    reason: CallEndReason,
    summary: CallSummary
  ): void {
    this._callInfoByCallId.delete(this.getCallInfoKey(callId));

    const call = this._call;
    if (call) {
      // Set the end reason first because setting the state triggers
      // call.handleStateChanged, which may look at call.endedReason.
      call.endedReason = reason;
      call.summary = summary;
      call.state = CallState.Ended;
    }
  }

  onRemoteAudioEnabled(remoteUserId: UserId, enabled: boolean): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    call.remoteAudioEnabled = enabled;
    if (call.handleRemoteAudioEnabled) {
      call.handleRemoteAudioEnabled();
    }
  }

  onRemoteVideoEnabled(remoteUserId: UserId, enabled: boolean): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    call.remoteVideoEnabled = enabled;
    if (call.handleRemoteVideoEnabled) {
      call.handleRemoteVideoEnabled();
    }
  }

  onRemoteSharingScreen(remoteUserId: UserId, enabled: boolean): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    call.remoteSharingScreen = enabled;
    if (call.handleRemoteSharingScreen) {
      call.handleRemoteSharingScreen();
    }
  }

  onNetworkRouteChanged(
    remoteUserId: UserId,
    localNetworkAdapterType: NetworkAdapterType
  ): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    call.networkRoute.localAdapterType = localNetworkAdapterType;
    if (call.handleNetworkRouteChanged) {
      call.handleNetworkRouteChanged();
    }
  }

  onAudioLevels(
    remoteUserId: UserId,
    capturedLevel: RawAudioLevel,
    receivedLevel: RawAudioLevel
  ): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    call.outgoingAudioLevel = normalizeAudioLevel(capturedLevel);
    call.remoteAudioLevel = normalizeAudioLevel(receivedLevel);
    if (call.handleAudioLevels) {
      call.handleAudioLevels();
    }
  }

  onLowBandwidthForVideo(remoteUserId: UserId, recovered: boolean): void {
    const call = this._call;
    if (!call || call.remoteUserId !== remoteUserId) {
      return;
    }

    if (call.handleLowBandwidthForVideo) {
      call.handleLowBandwidthForVideo(recovered);
    }
  }

  renderVideoFrame(
    width: number,
    height: number,
    buffer: Uint8Array<ArrayBuffer>
  ): void {
    const call = this._call;
    if (!call) {
      return;
    }

    if (this._call?.renderVideoFrame) {
      this._call?.renderVideoFrame(width, height, buffer);
    }
  }

  // Called by Rust
  onSendOffer(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    offerType: OfferType,
    opaque: Uint8Array<ArrayBuffer>
  ): void {
    const message = new CallingMessage();
    message.offer = new OfferMessage(callId, offerType, opaque);
    this.sendSignaling(
      remoteUserId,
      remoteDeviceId,
      callId,
      broadcast,
      message
    );
  }

  // Called by Rust
  onSendAnswer(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    opaque: Uint8Array<ArrayBuffer>
  ): void {
    const message = new CallingMessage();
    message.answer = new AnswerMessage(callId, opaque);
    this.sendSignaling(
      remoteUserId,
      remoteDeviceId,
      callId,
      broadcast,
      message
    );
  }

  // Called by Rust
  onSendIceCandidates(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    candidates: Array<Uint8Array<ArrayBuffer>>
  ): void {
    const message = new CallingMessage();
    message.iceCandidates = [];
    for (const candidate of candidates) {
      const copy = new IceCandidateMessage(callId, candidate);
      message.iceCandidates.push(copy);
    }
    this.sendSignaling(
      remoteUserId,
      remoteDeviceId,
      callId,
      broadcast,
      message
    );
  }

  // Called by Rust
  onSendHangup(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    hangupType: HangupType,
    deviceId: DeviceId | null
  ): void {
    const message = new CallingMessage();
    message.hangup = new HangupMessage(callId, hangupType, deviceId || 0);
    this.sendSignaling(
      remoteUserId,
      remoteDeviceId,
      callId,
      broadcast,
      message
    );
  }

  // Called by Rust
  onSendBusy(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean
  ): void {
    const message = new CallingMessage();
    message.busy = new BusyMessage(callId);
    this.sendSignaling(
      remoteUserId,
      remoteDeviceId,
      callId,
      broadcast,
      message
    );
  }

  private sendSignaling(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    message: CallingMessage
  ): void {
    if (!broadcast) {
      // oxlint-disable-next-line eslint/no-param-reassign
      message.destinationDeviceId = remoteDeviceId;
    }

    (async () => {
      if (this.handleOutgoingSignaling) {
        const signalingResult = await this.handleOutgoingSignaling(
          remoteUserId,
          message
        );
        if (signalingResult) {
          this.callManager.signalingMessageSent(callId);
        } else {
          this.callManager.signalingMessageSendFailed(callId);
        }
      } else {
        this.callManager.signalingMessageSendFailed(callId);
      }
    })().catch(e => this.logError(e.toString()));
  }

  // Call Links

  /**
   * Asynchronous request to get information about a call link.
   *
   * @param sfuUrl - the URL to use when accessing the SFU
   * @param authCredentialPresentation - a serialized CallLinkAuthCredentialPresentation
   * @param linkRootKey - the root key for the call link
   *
   * Expected failure codes include:
   * - 404: the room does not exist (or expired so long ago that it has been removed from the server)
   */
  readCallLink(
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: CallLinkRootKey
  ): Promise<HttpResult<CallLinkState>> {
    const [requestId, promise] = this._callLinkRequests.add();
    // Response comes back via handleCallLinkResponse
    try {
      this.callManager.readCallLink(
        requestId,
        sfuUrl,
        authCredentialPresentation,
        linkRootKey.bytes
      );
    } catch (e) {
      this._callLinkRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  /**
   * Asynchronous request to create a new call link.
   *
   * This request is idempotent; if it fails due to a network issue, it is safe to retry.
   *
   * @example
   * const linkKey = CallLinkRootKey.generate();
   * const adminPasskey = CallLinkRootKey.generateAdminPasskey();
   * const roomId = linkKey.deriveRoomId();
   * const credential = requestCreateCredentialFromChatServer(roomId); // using libsignal
   * const secretParams = CallLinkSecretParams.deriveFromRootKey(linkKey.bytes);
   * const credentialPresentation = credential.present(roomId, secretParams).serialize();
   * const serializedPublicParams = secretParams.getPublicParams().serialize();
   * const restrictions = CallLinkState.Restrictions.None;
   * const result = await RingRTC.createCallLink(sfuUrl, credentialPresentation, linkKey, adminPasskey, serializedPublicParams, restrictions);
   * if (result.success) {
   *   const state = result.value;
   *   // In actuality you may not want to do this until the user clicks Done.
   *   saveToDatabase(linkKey.bytes, adminPasskey, state);
   *   syncToOtherDevices(linkKey.bytes, adminPasskey);
   * } else {
   *   switch (result.errorStatusCode) {
   *   case 409:
   *     // The room already exists (and isn't yours), i.e. you've hit a 1-in-a-billion conflict.
   *     // Fall through to kicking the user out to try again later.
   *   default:
   *     // Unexpected error, kick the user out for now.
   *   }
   * }
   *
   * @param sfuUrl - the URL to use when accessing the SFU
   * @param createCredentialPresentation - a serialized CreateCallLinkCredentialPresentation
   * @param linkRootKey - the root key for the call link
   * @param adminPasskey - the arbitrary passkey to use for the new room
   * @param callLinkPublicParams - the serialized CallLinkPublicParams for the new room
   */
  createCallLink(
    sfuUrl: string,
    createCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: CallLinkRootKey,
    adminPasskey: Uint8Array<ArrayBuffer>,
    callLinkPublicParams: Uint8Array<ArrayBuffer>,
    restrictions: Exclude<CallLinkRestrictions, CallLinkRestrictions.Unknown>
  ): Promise<HttpResult<CallLinkState>> {
    const [requestId, promise] = this._callLinkRequests.add();
    // Response comes back via handleCallLinkResponse
    try {
      this.callManager.createCallLink(
        requestId,
        sfuUrl,
        createCredentialPresentation,
        linkRootKey.bytes,
        adminPasskey,
        callLinkPublicParams,
        restrictions
      );
    } catch (e) {
      this._callLinkRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  /**
   * Asynchronous request to update a call link's name.
   *
   * Possible failure codes include:
   * - 401: the room does not exist (and this is the wrong API to create a new room)
   * - 403: the admin passkey is incorrect
   *
   * This request is idempotent; if it fails due to a network issue, it is safe to retry.
   *
   * @param sfuUrl - the URL to use when accessing the SFU
   * @param authCredentialPresentation - a serialized CallLinkAuthCredentialPresentation
   * @param linkRootKey - the root key for the call link
   * @param adminPasskey - the passkey specified when the link was created
   * @param newName - the new name to use
   */
  updateCallLinkName(
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: CallLinkRootKey,
    adminPasskey: Uint8Array<ArrayBuffer>,
    newName: string
  ): Promise<HttpResult<CallLinkState>> {
    const [requestId, promise] = this._callLinkRequests.add();
    // Response comes back via handleCallLinkResponse
    try {
      this.callManager.updateCallLink(
        requestId,
        sfuUrl,
        authCredentialPresentation,
        linkRootKey.bytes,
        adminPasskey,
        newName,
        undefined,
        undefined
      );
    } catch (e) {
      this._callLinkRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  /**
   * Asynchronous request to update a call link's restrictions.
   *
   * Possible failure codes include:
   * - 401: the room does not exist (and this is the wrong API to create a new room)
   * - 403: the admin passkey is incorrect
   * - 409: the room is currently in use, so restrictions cannot be changed at the moment
   *
   * This request is idempotent; if it fails due to a network issue, it is safe to retry.
   *
   * @param sfuUrl - the URL to use when accessing the SFU
   * @param authCredentialPresentation - a serialized CallLinkAuthCredentialPresentation
   * @param linkRootKey - the root key for the call link
   * @param adminPasskey - the passkey specified when the link was created
   * @param restrictions - the new restrictions to use
   */
  updateCallLinkRestrictions(
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: CallLinkRootKey,
    adminPasskey: Uint8Array<ArrayBuffer>,
    restrictions: Exclude<CallLinkRestrictions, CallLinkRestrictions.Unknown>
  ): Promise<HttpResult<CallLinkState>> {
    const [requestId, promise] = this._callLinkRequests.add();
    // Response comes back via handleCallLinkResponse
    try {
      this.callManager.updateCallLink(
        requestId,
        sfuUrl,
        authCredentialPresentation,
        linkRootKey.bytes,
        adminPasskey,
        undefined,
        restrictions,
        undefined
      );
    } catch (e) {
      this._callLinkRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  /**
   * Asynchronous request to delete a call link.
   *
   * Possible failure codes include:
   * - 403: the admin passkey is incorrect
   * - 409: conflict - there is an ongoing call for this room.
   *
   * This request is idempotent; if it fails due to a network issue, it is safe to retry.
   *
   * @param sfuUrl - the URL to use when accessing the SFU
   * @param authCredentialPresentation - a serialized CallLinkAuthCredentialPresentation
   * @param linkRootKey - the root key for the call link
   * @param adminPasskey - the passkey specified when the link was created
   */
  deleteCallLink(
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: CallLinkRootKey,
    adminPasskey: Uint8Array<ArrayBuffer>
  ): Promise<HttpResult<undefined>> {
    const [requestId, promise] = this._emptyRequests.add();
    // Response comes back via handleCallLinkResponse
    try {
      this.callManager.deleteCallLink(
        requestId,
        sfuUrl,
        authCredentialPresentation,
        linkRootKey.bytes,
        adminPasskey
      );
    } catch (e) {
      this._emptyRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  // HTTP callbacks

  receivedHttpResponse(
    requestId: number,
    status: number,
    body: Uint8Array<ArrayBuffer>
  ): void {
    try {
      this.callManager.receivedHttpResponse(requestId, status, body);
    } catch {
      // We may not have an active connection any more.
      // In which case it doesn't matter
    }
  }

  httpRequestFailed(requestId: number, debugInfo: string | undefined): void {
    try {
      this.callManager.httpRequestFailed(requestId, debugInfo);
    } catch {
      // We may not have an active connection any more.
      // In which case it doesn't matter
    }
  }

  // Group Calls

  // Called by UX
  getGroupCall(
    groupId: GroupId,
    sfuUrl: string,
    hkdfExtraInfo: Uint8Array<ArrayBuffer>,
    audioLevelsIntervalMillis: number | undefined,
    dredDuration: number | undefined,
    svcConfig: GroupCallSvcConfig | undefined,
    observer: GroupCallObserver
  ): GroupCall | undefined {
    const clientId = this.callManager.createGroupCallClient(
      groupId,
      sfuUrl,
      hkdfExtraInfo,
      audioLevelsIntervalMillis ?? 0,
      dredDuration ?? 0,
      svcConfig
    );
    if (clientId === INVALID_CLIENT_ID) {
      // Return undefined since the group call client creation failed.
      return undefined;
    }

    const groupCall = new GroupCall(
      GroupCallKind.SignalGroup,
      this.callManager,
      observer,
      clientId,
      this._logger
    );

    this._groupCallByClientId.set(groupCall.clientId, groupCall);

    return groupCall;
  }

  // Called by UX
  getCallLinkCall(
    sfuUrl: string,
    endorsementPublicKey: Uint8Array<ArrayBuffer>,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    rootKey: CallLinkRootKey,
    adminPasskey: Uint8Array<ArrayBuffer> | undefined,
    hkdfExtraInfo: Uint8Array<ArrayBuffer>,
    audioLevelsIntervalMillis: number | undefined,
    dredDuration: number | undefined,
    svcConfig: GroupCallSvcConfig | undefined,
    observer: GroupCallObserver
  ): GroupCall | undefined {
    const clientId = this.callManager.createCallLinkCallClient(
      sfuUrl,
      endorsementPublicKey,
      authCredentialPresentation,
      rootKey.bytes,
      adminPasskey,
      hkdfExtraInfo,
      audioLevelsIntervalMillis || 0,
      dredDuration ?? 0,
      svcConfig
    );
    if (clientId === INVALID_CLIENT_ID) {
      // Return undefined since the call link client creation failed.
      return undefined;
    }

    const groupCall = new GroupCall(
      GroupCallKind.CallLink,
      this.callManager,
      observer,
      clientId,
      this._logger
    );

    this._groupCallByClientId.set(groupCall.clientId, groupCall);

    return groupCall;
  }

  // Called by UX
  // Returns a list of user IDs
  peekGroupCall(
    sfuUrl: string,
    membershipProof: Uint8Array<ArrayBuffer>,
    groupMembers: Array<GroupMemberInfo>
  ): Promise<PeekInfo> {
    const [requestId, promise] = this._peekRequests.add();
    // Response comes back via handlePeekResponse
    try {
      this.callManager.peekGroupCall(
        requestId,
        sfuUrl,
        membershipProof,
        groupMembers
      );
    } catch (e) {
      this._peekRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise.then(result => {
      if (result.success) {
        return result.value;
      }
      return {
        devices: [],
        deviceCount: 0,
        deviceCountIncludingPendingDevices: 0,
        deviceCountExcludingPendingDevices: 0,
        pendingUsers: [],
      };
    });
  }

  // Called by UX
  // Note: the promise here will resolve right away for a "stop" request; it's
  // only useful to detect start failures.
  setMicrophoneWarmupEnabled(
    warmup: boolean
  ): Promise<AudioDevice | undefined> {
    if (warmup) {
      const [requestId, promise] = this._audioDeviceRequests.add();
      try {
        this.callManager.setMicrophoneWarmupEnabled(warmup, requestId);
      } catch (e) {
        this._audioDeviceRequests.reject(
          requestId,
          e instanceof Error ? e : new Error(String(e))
        );
      }
      return promise;
    }
    try {
      this.callManager.setMicrophoneWarmupEnabled(warmup, 0);
    } catch (e) {
      this.logWarn(`Failed to stop microphone warmup: ${e}`);
    }
    // In general we don't plumb through "stop recording" results because there's
    // nothing that the client can do with a failure there. Just resolve this right away.
    return Promise.resolve(undefined);
  }

  // Called by UX
  peekCallLinkCall(
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    rootKey: CallLinkRootKey
  ): Promise<HttpResult<PeekInfo>> {
    const [requestId, promise] = this._peekRequests.add();
    // Response comes back via handlePeekResponse
    try {
      this.callManager.peekCallLinkCall(
        requestId,
        sfuUrl,
        authCredentialPresentation,
        rootKey.bytes
      );
    } catch (e) {
      this._peekRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  // Called by Rust
  requestMembershipProof(clientId: GroupCallClientId): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError('requestMembershipProof(): GroupCall not found in map!');
      return;
    }

    groupCall.requestMembershipProof();
  }

  // Called by Rust
  requestGroupMembers(clientId: GroupCallClientId): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError('requestGroupMembers(): GroupCall not found in map!');
      return;
    }

    groupCall.requestGroupMembers();
  }

  // Called by Rust
  handleConnectionStateChanged(
    clientId: GroupCallClientId,
    connectionState: ConnectionState
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError(
        'handleConnectionStateChanged(): GroupCall not found in map!'
      );
      return;
    }

    groupCall.handleConnectionStateChanged(connectionState);
  }

  // Called by Rust
  handleJoinStateChanged(
    clientId: GroupCallClientId,
    joinState: JoinState,
    demuxId: number | undefined
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError('handleJoinStateChanged(): GroupCall not found in map!');
      return;
    }

    groupCall.handleJoinStateChanged(joinState, demuxId);
  }

  // Called by Rust
  handleNetworkRouteChanged(
    clientId: GroupCallClientId,
    localNetworkAdapterType: NetworkAdapterType
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError('handleNetworkRouteChanged(): GroupCall not found in map!');
      return;
    }

    groupCall.handleNetworkRouteChanged(localNetworkAdapterType);
  }

  // Called by Rust
  handleAudioLevels(
    clientId: GroupCallClientId,
    capturedLevel: RawAudioLevel,
    receivedLevels: Array<ReceivedAudioLevel>
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.handleAudioLevels(capturedLevel, receivedLevels);
    }
  }

  // Called by Rust
  handleLowBandwidthForVideo(
    clientId: GroupCallClientId,
    recovered: boolean
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.handleLowBandwidthForVideo(recovered);
    }
  }

  // Called by Rust
  handleReactions(
    clientId: GroupCallClientId,
    reactions: Array<Reaction>
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.handleReactions(reactions);
    }
  }

  // Called by Rust
  handleRaisedHands(
    clientId: GroupCallClientId,
    raisedHands: Array<number>
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.handleRaisedHands(raisedHands);
    }
  }

  // Called by Rust
  handleRemoteDevicesChanged(
    clientId: GroupCallClientId,
    remoteDeviceStates: Array<RemoteDeviceState>
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError(
        'handleRemoteDevicesChanged(): GroupCall not found in map!'
      );
      return;
    }

    groupCall.handleRemoteDevicesChanged(remoteDeviceStates);
  }

  // Called by Rust
  handlePeekChanged(clientId: GroupCallClientId, rawInfo: RawPeekInfo): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError('handlePeekChanged(): GroupCall not found in map!');
      return;
    }

    const info = rawPeekInfoToPeekInfo(rawInfo);
    groupCall.handlePeekChanged(info);
  }

  // Called by Rust
  handlePeekResponse(
    requestId: number,
    statusCode: number,
    rawInfo: RawPeekInfo | undefined
  ): void {
    let result: HttpResult<PeekInfo>;
    if (rawInfo) {
      const info = rawPeekInfoToPeekInfo(rawInfo);
      result = { success: true, value: info };
    } else {
      result = { success: false, errorStatusCode: statusCode };
    }
    if (!this._peekRequests.resolve(requestId, result)) {
      this.logWarn(`Invalid request ID for handlePeekResponse: ${requestId}`);
    }
  }

  // Called by Rust
  handleCallLinkResponse(
    requestId: number,
    statusCode: number,
    state: RawCallLinkState | undefined
  ): void {
    // Recreate the state so that we have the correct prototype, in case we add more methods to CallLinkState.
    let result: HttpResult<CallLinkState>;
    const s = rawCallLinkStateToCallLinkState(state);
    if (s) {
      result = {
        success: true,
        value: s,
      };
    } else {
      result = { success: false, errorStatusCode: statusCode };
    }
    if (!this._callLinkRequests.resolve(requestId, result)) {
      this.logWarn(
        `Invalid request ID for handleCallLinkResponse: ${requestId}`
      );
    }
  }

  // Called by Rust
  handleEmptyResponse(
    requestId: number,
    statusCode: number,
    state: EmptyObj | undefined
  ): void {
    let result: HttpResult<undefined>;
    if (state !== undefined) {
      result = { success: true, value: undefined };
    } else {
      result = { success: false, errorStatusCode: statusCode };
    }
    if (!this._emptyRequests.resolve(requestId, result)) {
      this.logWarn(`Invalid request ID for handleEmptyResponse: ${requestId}`);
    }
  }

  // Called by Rust
  handleEnded(
    clientId: GroupCallClientId,
    reason: CallEndReason,
    summary: CallSummary
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (!groupCall) {
      this.logError('handleEnded(): GroupCall not found in map!');
      return;
    }

    this._groupCallByClientId.delete(clientId);

    groupCall.handleEnded(reason, summary);
  }

  // Called by Rust
  groupCallRingUpdate(
    groupId: GroupId,
    ringId: bigint,
    sender: GroupCallUserId,
    state: RingUpdate
  ): void {
    if (this.handleGroupCallRingUpdate) {
      this.handleGroupCallRingUpdate(groupId, ringId, sender, state);
    } else {
      this.logError('RingRTC.handleGroupCallRingUpdate is not set!');
    }
  }

  // Called by Rust
  handleRtcStatsReportComplete(reportJson: string): void {
    if (this.handleRtcStatsReport) {
      this.handleRtcStatsReport(reportJson);
    }
  }

  // Called by Rust
  handleSpeechEvent(clientId: GroupCallClientId, event: SpeechEvent): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.handleSpeechEvent(event);
    }
  }

  // Called by Rust
  onRemoteMute(clientId: GroupCallClientId, demuxId: number): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.onRemoteMute(demuxId);
    }
  }

  // Called by Rust.
  onObservedRemoteMute(
    clientId: GroupCallClientId,
    sourceDemuxId: number,
    targetDemuxId: number
  ): void {
    const groupCall = this._groupCallByClientId.get(clientId);
    if (groupCall) {
      groupCall.onObservedRemoteMute(sourceDemuxId, targetDemuxId);
    }
  }

  // Called by Rust
  onOutputDeviceChanged(devices: AudioDeviceList): void {
    (async () => {
      if (this.handleOutputDeviceChanged) {
        await this.handleOutputDeviceChanged(devices);
      }
    })().catch(e => this.logError(e.toString()));
  }

  // Called by Rust
  onInputDeviceChanged(devices: AudioDeviceList): void {
    (async () => {
      if (this.handleInputDeviceChanged) {
        await this.handleInputDeviceChanged(devices);
      }
    })().catch(e => this.logError(e.toString()));
  }

  // Called by Rust
  onSettleStartPlayback(
    success: boolean,
    device: AudioDevice | undefined
  ): void {
    (async () => {
      if (this.handleSettleStartPlayback) {
        await this.handleSettleStartPlayback(success, device);
      }
    })().catch(e => this.logError(e.toString()));
  }

  // Resolve an audio-device-related promise. Called by rust
  onSettleAudioPromise(
    success: boolean,
    device: AudioDevice | undefined,
    requestId: number
  ): void {
    if (success) {
      if (!this._audioDeviceRequests.resolve(requestId, device)) {
        this.logWarn(
          `Invalid request ID for onSettleAudioPromise: ${requestId}`
        );
      }
    } else if (
      !this._audioDeviceRequests.reject(
        requestId,
        new AudioDeviceInitError(device)
      )
    ) {
      this.logWarn(`Invalid request ID for onSettleAudioPromise: ${requestId}`);
    }
  }

  // Called by Rust
  onSettleStartRecording(
    success: boolean,
    device: AudioDevice | undefined
  ): void {
    (async () => {
      if (this.handleSettleStartRecording) {
        await this.handleSettleStartRecording(success, device);
      }
    })().catch(e => this.logError(e.toString()));
  }

  // Called by Rust
  onLogMessage(
    level: number,
    fileName: string,
    line: number,
    message: string
  ): void {
    if (this.handleLogMessage) {
      this.handleLogMessage(level, fileName, line, message);
    }
  }

  // Called from here
  logError(message: string): void {
    this._logger.logError('RingRTCType', message);
  }

  // Called from here
  logWarn(message: string): void {
    this._logger.logWarn('RingRTCType', message);
  }

  // Called from here
  logInfo(message: string): void {
    this._logger.logInfo('RingRTCType', message);
  }

  // Called by MessageReceiver
  handleCallingMessage(
    message: CallingMessage,
    options: {
      remoteUserId: UserId;
      remoteUuid?: Uint8Array<ArrayBuffer>;
      remoteDeviceId: DeviceId;
      localDeviceId: DeviceId;
      ageSec: number;
      receivedAtCounter: number;
      receivedAtDate: number;
      senderIdentityKey: Uint8Array<ArrayBuffer>;
      receiverIdentityKey: Uint8Array<ArrayBuffer>;
    }
  ): void {
    if (
      message.destinationDeviceId &&
      message.destinationDeviceId !== options.localDeviceId
    ) {
      // Drop the message as it isn't for this device, handleIgnoredCall() is not needed.
      return;
    }

    if (message.offer?.callId) {
      const callId = message.offer.callId;
      const opaque = message.offer.opaque;

      // opaque is required. sdp is obsolete, but it might still come with opaque.
      if (!opaque) {
        // TODO: Remove once the proto is updated to only support opaque and require it.
        this.logError(
          'handleCallingMessage(): opaque not received for offer, remote should update'
        );
        return;
      }

      const offerType = message.offer.type || OfferType.AudioCall;

      // Save the call details for later when the call is ended.
      const callInfo = new CallInfo(
        offerType === OfferType.VideoCall,
        options.receivedAtCounter,
        options.receivedAtDate
      );
      this._callInfoByCallId.set(this.getCallInfoKey(callId), callInfo);

      this.callManager.receivedOffer(
        options.remoteUserId,
        options.remoteDeviceId,
        options.localDeviceId,
        options.ageSec,
        callId,
        offerType,
        opaque,
        options.senderIdentityKey,
        options.receiverIdentityKey
      );
    }
    if (message.answer?.callId) {
      const callId = message.answer.callId;
      const opaque = message.answer.opaque;

      // opaque is required. sdp is obsolete, but it might still come with opaque.
      if (!opaque) {
        // TODO: Remove once the proto is updated to only support opaque and require it.
        this.logError(
          'handleCallingMessage(): opaque not received for answer, remote should update'
        );
        return;
      }

      this.callManager.receivedAnswer(
        options.remoteUserId,
        options.remoteDeviceId,
        callId,
        opaque,
        options.senderIdentityKey,
        options.receiverIdentityKey
      );
    }
    if (message.iceCandidates && message.iceCandidates.length > 0) {
      // We assume they all have the same .callId
      const callId = message.iceCandidates[0].callId;
      const candidates: Array<Uint8Array<ArrayBuffer>> = [];
      for (const candidate of message.iceCandidates) {
        const copy = candidate.opaque;
        if (copy) {
          candidates.push(copy);
        } else {
          // TODO: Remove once the proto is updated to only support opaque and require it.
          this.logError(
            'handleCallingMessage(): opaque not received for ice candidate, remote should update'
          );
          continue;
        }
      }

      if (candidates.length == 0) {
        this.logWarn(
          'handleCallingMessage(): No ice candidates in ice message, remote should update'
        );
        return;
      }

      if (!callId) {
        this.logWarn('handleCallingMessage(): No call ID in ice message');
        return;
      }

      this.callManager.receivedIceCandidates(
        options.remoteUserId,
        options.remoteDeviceId,
        callId,
        candidates
      );
    }
    if (message.hangup?.callId) {
      const callId = message.hangup.callId;
      const hangupType = message.hangup.type || HangupType.Normal;
      const hangupDeviceId = message.hangup.deviceId || null;
      this.callManager.receivedHangup(
        options.remoteUserId,
        options.remoteDeviceId,
        callId,
        hangupType,
        hangupDeviceId
      );
    }
    if (message.busy?.callId) {
      const callId = message.busy.callId;
      this.callManager.receivedBusy(
        options.remoteUserId,
        options.remoteDeviceId,
        callId
      );
    }
    if (message.opaque) {
      if (options.remoteUuid === undefined) {
        this.logError(
          'handleCallingMessage(): opaque message received without UUID!'
        );
        return;
      }
      const data = message.opaque.data;
      if (data == undefined) {
        this.logError(
          'handleCallingMessage(): opaque message received without data!'
        );
        return;
      }
      this.callManager.receivedCallMessage(
        options.remoteUuid,
        options.remoteDeviceId,
        options.localDeviceId,
        data,
        options.ageSec
      );
    }
  }

  // Called by Rust
  sendHttpRequest(
    requestId: number,
    url: string,
    method: HttpMethod,
    headers: { [name: string]: string },
    body: Uint8Array<ArrayBuffer> | undefined
  ): void {
    if (this.handleSendHttpRequest) {
      this.handleSendHttpRequest(requestId, url, method, headers, body);
    } else {
      this.logError('RingRTC.handleSendHttpRequest is not set!');
    }
  }

  // Called by Rust
  sendCallMessage(
    recipientUuid: Uint8Array<ArrayBuffer>,
    message: Uint8Array<ArrayBuffer>,
    urgency: CallMessageUrgency
  ): void {
    if (this.handleSendCallMessage) {
      this.handleSendCallMessage(recipientUuid, message, urgency);
    } else {
      this.logError('RingRTC.handleSendCallMessage is not set!');
    }
  }

  // Called by Rust
  sendCallMessageToGroup(
    groupId: GroupId,
    message: Uint8Array<ArrayBuffer>,
    urgency: CallMessageUrgency,
    overrideRecipients: Array<Uint8Array<ArrayBuffer>>
  ): void {
    if (this.handleSendCallMessageToGroup) {
      this.handleSendCallMessageToGroup(
        groupId,
        message,
        urgency,
        overrideRecipients
      );
    } else {
      this.logError('RingRTC.handleSendCallMessageToGroup is not set!');
    }
  }

  // Called by Rust
  sendCallMessageToAdhocGroup(
    message: Uint8Array<ArrayBuffer>,
    urgency: CallMessageUrgency,
    expiration: Date,
    recipientsAndEndorsements: Array<{
      recipientId: Uint8Array<ArrayBuffer>;
      endorsement: Uint8Array<ArrayBuffer>;
    }>
  ): void {
    if (this.handleSendCallMessageToAdhocGroup) {
      this.handleSendCallMessageToAdhocGroup(
        message,
        urgency,
        expiration,
        recipientsAndEndorsements
      );
    } else {
      this.logError('RingRTC.handleSendCallMessageToAdhocGroup is not set!');
    }
  }

  // These are convenience methods.  One could use the Call class instead.
  get call(): Call | null {
    return this._call;
  }

  getCall(callId: CallId): Call | null {
    const call = this.call;

    if (call && call.callId === callId) {
      return call;
    }
    return null;
  }

  accept(callId: CallId): void {
    const call = this.getCall(callId);
    if (!call) {
      return;
    }

    call.accept();
  }

  decline(callId: CallId): void {
    const call = this.getCall(callId);
    if (!call) {
      return;
    }

    call.decline();
  }

  ignore(callId: CallId): void {
    const call = this.getCall(callId);
    if (!call) {
      return;
    }

    call.ignore();
  }

  hangup(callId: CallId): void {
    const call = this.getCall(callId);
    if (!call) {
      return;
    }

    call.hangup();
  }

  // As of mid-2026, we would not expect undefined returns here to be retriable:
  // They would indicate a poisoned mutex or that we had altogether failed to
  // initialize the ADM.
  // It is possible that will change in the future.
  getAudioInputs(): AudioDeviceList | undefined {
    return this.callManager.getAudioInputs();
  }

  setAudioInputById(id: string): Promise<AudioDevice | undefined> {
    const [requestId, promise] = this._audioDeviceRequests.add();
    try {
      this.callManager.setAudioInputById(id, requestId);
    } catch (e) {
      this._audioDeviceRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  // As of mid-2026, we would not expect undefined returns here to be retriable:
  // They would indicate a poisoned mutex or that we had altogether failed to
  // initialize the ADM.
  // It is possible that will change in the future.
  getAudioOutputs(): AudioDeviceList | undefined {
    return this.callManager.getAudioOutputs();
  }

  setAudioOutputById(id: string): Promise<AudioDevice | undefined> {
    const [requestId, promise] = this._audioDeviceRequests.add();
    try {
      this.callManager.setAudioOutputById(id, requestId);
    } catch (e) {
      this._audioDeviceRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  /**
   *  Enables or disables different voice processing techniques including:
   * - Acoustic Echo Cancellation (AEC)
   * - Noise Supression (NS)
   * - Automatic Gain Control (AGC)
   *
   * This request is idempotent
   *
   * @param enabled - whether to enable voice processing
   */
  setVoiceProcessingEnabled(
    enabled: boolean
  ): Promise<AudioDevice | undefined> {
    const [requestId, promise] = this._audioDeviceRequests.add();
    try {
      this.callManager.setVoiceProcessingEnabled(enabled, requestId);
    } catch (e) {
      this._audioDeviceRequests.reject(
        requestId,
        e instanceof Error ? e : new Error(String(e))
      );
    }
    return promise;
  }

  /**
   * Log a unique "marker" message. Can be used to expose a button to users to indicate
   * when in the call they are experiencing a problem.
   */
  logBookmarkMessage(): void {
    this.callManager.logBookmarkMessage();
  }
}

type CallConfig = {
  dataMode: DataMode;
  dredDuration: number;
  enableVp9Encode: boolean;
  enableVp9Decode: boolean;
  statsIntervalSecs?: number;
};

export type CallSettings = {
  iceServers: Array<IceServer>;
  hideIp: boolean;
  dataMode: DataMode;
  audioLevelsIntervalMillis?: number;
  dredDuration?: number;
  enableVp9Encode?: boolean;
  enableVp9Decode?: boolean;
  // If present, sets the stats log interval
  statsIntervalSecs?: number;
};

type IceServer = {
  username?: string;
  password?: string;
  /** Provide hostname when urls contain IP addresses instead of hostname */
  hostname?: string;
  urls: Array<string>;
};

// Describes an audio input or output device.
export type AudioDevice = {
  // Device name.
  name: string;
  // A unique and somewhat stable identifier of this device.
  uniqueId: string;
};

// See https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-roles
export type WindowsDefaultAudioDevices = {
  isWindows: true;
  // E.g. for VoIP. historically labeled "communications"
  communicationsDevice: AudioDevice | undefined;
  // E.g. for games, system notifications. historically labeled "default"
  consoleDevice: AudioDevice | undefined;
};

export type NonWindowsDefaultAudioDevice = {
  isWindows: false;
  device: AudioDevice | undefined;
};

// Describes a group of input or output devices, along with OS-specified defaults.
export type AudioDeviceList = {
  devices: Array<AudioDevice>;
  // Note: The devices in this list will typically, but not always, appear in
  // the |devices| list.
  // For example, on linux (which uses pulseaudio), we do not list "monitor" inputs
  // in the |devices| list, because users typically do not want to use them for video calls.
  // However, if the user's system default is a monitor input, we do report it here.
  defaults: WindowsDefaultAudioDevices | NonWindowsDefaultAudioDevice;
};

// Given a weird name to not conflict with WebCodec's VideoPixelFormat
export enum VideoPixelFormatEnum {
  I420 = 0,
  Nv12 = 1,
  Rgba = 2,
}

export function truncateForLogging(name: string | undefined): string {
  if (!name) {
    return 'undefined';
  }
  if (name.length <= 4) {
    return name;
  }
  return `${name.slice(0, 2)}...${name.slice(-2)}`;
}

export function cleanAudioDeviceForLogging(device: AudioDevice): AudioDevice;
export function cleanAudioDeviceForLogging(
  device: AudioDevice | undefined
): AudioDevice | undefined;
export function cleanAudioDeviceForLogging(
  device: AudioDevice | undefined
): AudioDevice | undefined {
  if (device === undefined) {
    return device;
  }
  return {
    name: truncateForLogging(device.name),
    uniqueId: truncateForLogging(device.uniqueId),
  };
}

export function cleanAudioDeviceListForLogging(
  deviceList: AudioDeviceList
): AudioDeviceList {
  const devices = [];

  for (const device of deviceList.devices) {
    devices.push(cleanAudioDeviceForLogging(device));
  }

  let defaults: NonWindowsDefaultAudioDevice | WindowsDefaultAudioDevices;

  if (deviceList.defaults.isWindows) {
    defaults = {
      isWindows: true,
      communicationsDevice: cleanAudioDeviceForLogging(
        deviceList.defaults.communicationsDevice
      ),
      consoleDevice: cleanAudioDeviceForLogging(
        deviceList.defaults.consoleDevice
      ),
    };
  } else {
    defaults = {
      isWindows: false,
      device: cleanAudioDeviceForLogging(deviceList.defaults.device),
    };
  }

  return {
    devices,
    defaults,
  };
}

export function videoPixelFormatToEnum(
  format: VideoPixelFormat
): VideoPixelFormatEnum | undefined {
  switch (format) {
    case 'I420': {
      return VideoPixelFormatEnum.I420;
    }
    case 'NV12': {
      return VideoPixelFormatEnum.Nv12;
    }
    case 'RGBA': {
      return VideoPixelFormatEnum.Rgba;
    }
  }
}

/**
 * Interface for sending video frames to the RingRTC library.
 *
 * VideoFrameSender is used to transmit video frames (from a camera or screen share) over
 * RTP via the RingRTC library.
 */
export type VideoFrameSender = {
  /**
   * Sends a video frame to be transmitted via RingRTC.
   *
   * @param width - The width of the video frame in pixels
   * @param height - The height of the video frame in pixels
   * @param format - The pixel format of the video data
   * @param buffer - The raw video frame data
   */
  sendVideoFrame(
    width: number,
    height: number,
    format: VideoPixelFormatEnum,
    buffer: Uint8Array<ArrayBuffer>
  ): void;
};

/**
 * Interface for retrieving received video frames from the RingRTC library.
 */
export type VideoFrameSource = {
  /**
   * Copies the latest frame into `buffer`.
   *
   * Note that `maxWidth` and `maxHeight` specify maximum dimensions, but allow for rotation,
   * i.e. a maximum of 1920x1080 will also allow portrait-mode 1080x1920.
   *
   * @param buffer - The destination buffer where the frame will be copied
   * @param maxWidth - Maximum width of the frame to receive
   * @param maxHeight - Maximum height of the frame to receive
   * @returns
   *   A tuple of [width, height] of the received frame, containing:
   *   - The width in pixels of the received frame
   *   - The height in pixels of the received frame
   *
   *   Returns undefined if no new frame is available
   */
  receiveVideoFrame(
    buffer: Uint8Array<ArrayBuffer>,
    maxWidth: number,
    maxHeight: number
  ): [number, number] | undefined;
};

export class Call {
  // The calls' info and state.
  private readonly _callManager: CallManager;
  private readonly _remoteUserId: UserId;
  // We can have a null CallId while we're waiting for RingRTC to give us one.
  callId: CallId;
  private readonly _isIncoming: boolean;
  private readonly _isVideoCall: boolean;
  private _state: CallState;

  // Media state flags.
  private _mediaSessionStarted = false;
  private _outgoingAudioEnabled = false;
  private _outgoingVideoEnabled = false;
  private _outgoingVideoIsScreenShare = false;

  private _remoteAudioEnabled = false;
  private _remoteVideoEnabled = false;
  outgoingAudioLevel: NormalizedAudioLevel = 0;
  remoteAudioLevel: NormalizedAudioLevel = 0;
  remoteSharingScreen = false;
  networkRoute: NetworkRoute = new NetworkRoute();
  endedReason?: CallEndReason;
  summary?: CallSummary;

  private readonly _logger: Logger;

  // These callbacks should be set by the UX code.
  handleStateChanged?: () => void;
  handleRemoteAudioEnabled?: () => void;
  handleRemoteVideoEnabled?: () => void;
  handleRemoteSharingScreen?: () => void;
  handleNetworkRouteChanged?: () => void;
  handleAudioLevels?: () => void;

  /**
   * Notification of low upload bandwidth for sending video.
   *
   * When this is first called, recovered will be false. The second call (if
   * any) will have recovered set to true and will be called when the upload
   * bandwidth is high enough to send video.
   *
   * @param recovered - whether there is enough bandwidth to send video reliably
   */
  handleLowBandwidthForVideo?: (recovered: boolean) => void;

  // This callback should be set by the VideoCapturer,
  // But could also be set by the UX.
  renderVideoFrame?: (
    width: number,
    height: number,
    buffer: Uint8Array<ArrayBuffer>
  ) => void;

  constructor(
    callManager: CallManager,
    remoteUserId: UserId,
    callId: CallId,
    isIncoming: boolean,
    isVideoCall: boolean,
    state: CallState,
    logger: Logger
  ) {
    this._callManager = callManager;
    this._remoteUserId = remoteUserId;
    this.callId = callId;
    this._isIncoming = isIncoming;
    this._isVideoCall = isVideoCall;
    this._state = state;
    this._logger = logger;
  }

  private logError(message: string): void {
    this._logger.logError('Call', message);
  }

  private logWarn(message: string): void {
    this._logger.logWarn('Call', message);
  }

  private logInfo(message: string): void {
    this._logger.logInfo('Call', message);
  }

  get remoteUserId(): UserId {
    return this._remoteUserId;
  }

  get isIncoming(): boolean {
    return this._isIncoming;
  }

  get isVideoCall(): boolean {
    return this._isVideoCall;
  }

  get state(): CallState {
    return this._state;
  }

  set state(state: CallState) {
    if (state == this._state) {
      return;
    }
    this._state = state;

    if (state === CallState.Accepted) {
      // We might have been in the reconnecting state and already started media.
      if (!this._mediaSessionStarted) {
        try {
          // Set the audio state to the latest setting from the UX.

          this.logInfo(
            `setOutgoingAudioEnabled: ${this._outgoingAudioEnabled}`
          );
          this._callManager.setOutgoingAudioEnabled(this._outgoingAudioEnabled);

          if (this._outgoingVideoIsScreenShare) {
            this._callManager.setOutgoingVideoIsScreenShare(true);
            this._callManager.setOutgoingVideoEnabled(true);
          } else if (this._outgoingVideoEnabled) {
            this._callManager.setOutgoingVideoEnabled(true);
          }
        } catch {
          // Don't let a media failure stop the state change from being reported.
        }
        this._mediaSessionStarted = true;
      }
    } else if (state === CallState.Ended) {
      try {
        this._callManager.setOutgoingAudioEnabled(false);
        this._callManager.setOutgoingVideoEnabled(false);
        this._callManager.setMicrophoneWarmupEnabled(false, 0);
      } catch {
        // Don't let a media failure stop the state change from being reported.
      }
      this._outgoingAudioEnabled = false;
      this._outgoingVideoEnabled = false;
      this._outgoingVideoIsScreenShare = false;
      this._mediaSessionStarted = false;
    }

    if (this.handleStateChanged) {
      this.handleStateChanged();
    }
  }

  setCallEnded(): void {
    this._state = CallState.Ended;
  }

  accept(): void {
    this._callManager.accept(this.callId);
  }

  decline(): void {
    this.hangup();
  }

  ignore(): void {
    this._callManager.ignore(this.callId);
  }

  hangup(): void {
    this._callManager.hangup();
  }

  get remoteAudioEnabled(): boolean {
    return this._remoteAudioEnabled;
  }

  set remoteAudioEnabled(enabled: boolean) {
    this._remoteAudioEnabled = enabled;
  }

  get remoteVideoEnabled(): boolean {
    return this._remoteVideoEnabled;
  }

  set remoteVideoEnabled(enabled: boolean) {
    this._remoteVideoEnabled = enabled;
  }

  setOutgoingAudioMuted(muted: boolean): void {
    const enabled = !muted;

    this.logInfo(`setOutgoingAudioMuted: ${muted}`);
    if (this._mediaSessionStarted && this._outgoingAudioEnabled !== enabled) {
      this._outgoingAudioEnabled = enabled;
      this._callManager.setOutgoingAudioEnabled(enabled);
    } else {
      this._outgoingAudioEnabled = enabled;
    }
  }

  setOutgoingVideoMuted(muted: boolean): void {
    const enabled = !muted;

    if (this._mediaSessionStarted && this._outgoingVideoEnabled !== enabled) {
      this._outgoingVideoEnabled = enabled;
      this._callManager.setOutgoingVideoEnabled(enabled);
    } else {
      this._outgoingVideoEnabled = enabled;
    }
  }

  setOutgoingVideoIsScreenShare(isScreenShare: boolean): void {
    if (
      this._mediaSessionStarted &&
      this._outgoingVideoIsScreenShare !== isScreenShare
    ) {
      this._outgoingVideoIsScreenShare = isScreenShare;
      this._callManager.setOutgoingVideoIsScreenShare(isScreenShare);
    } else {
      this._outgoingVideoIsScreenShare = isScreenShare;
    }
  }

  // With this method, a Call is a VideoFrameSender
  sendVideoFrame(
    width: number,
    height: number,
    format: VideoPixelFormatEnum,
    buffer: Uint8Array<ArrayBuffer>
  ): void {
    this._callManager.sendVideoFrame(width, height, format, buffer);
  }

  // With this method, a Call is a VideoFrameSource
  receiveVideoFrame(
    buffer: Uint8Array<ArrayBuffer>,
    maxWidth: number,
    maxHeight: number
  ): [number, number] | undefined {
    return this._callManager.receiveVideoFrame(buffer, maxWidth, maxHeight);
  }

  updateDataMode(dataMode: DataMode): void {
    try {
      this._callManager.updateDataMode(dataMode);
    } catch {
      // We may not have an active connection any more.
      // In which case it doesn't matter
    }
  }
}

// Group Calls

export type GroupCallClientId = number;

// Represents the connection state to a media server for a group call.
export enum ConnectionState {
  NotConnected = 0,
  Connecting,
  Connected,
  Reconnecting,
}

// Represents whether or not a user is joined to a group call and can exchange media.
export enum JoinState {
  NotJoined = 0,
  Joining,
  Pending,
  Joined,
}

// Matches SpeechEvent in rust.
export enum SpeechEvent {
  // User was speaking but stopped.
  StoppedSpeaking = 0,
  // User has been speaking for a while -- maybe lower hand?
  LowerHandSuggestion,
}

export enum CallMessageUrgency {
  Droppable = 0,
  HandleImmediately,
}

export enum RingUpdate {
  /// The sender is trying to ring this user.
  Requested = 0,
  /// The sender tried to ring this user, but it's been too long.
  ExpiredRequest,
  /// Call was accepted elsewhere by a different device.
  AcceptedOnAnotherDevice,
  /// Call was declined elsewhere by a different device.
  DeclinedOnAnotherDevice,
  /// This device is currently on a different call.
  BusyLocally,
  /// A different device is currently on a different call.
  BusyOnAnotherDevice,
  /// The sender cancelled the ring request.
  CancelledByRinger,
}

// HTTP request methods.
export enum HttpMethod {
  Get = 0,
  Put = 1,
  Post = 2,
  Delete = 3,
}

// The local device state for a group call.
export class LocalDeviceState {
  connectionState: ConnectionState;
  joinState: JoinState;
  // Set after joined
  demuxId?: number;
  audioMuted: boolean;
  videoMuted: boolean;
  audioLevel: NormalizedAudioLevel;
  presenting: boolean;
  sharingScreen: boolean;
  networkRoute: NetworkRoute;

  constructor() {
    this.connectionState = ConnectionState.NotConnected;
    this.joinState = JoinState.NotJoined;
    // By default audio and video are muted.
    this.audioMuted = true;
    this.videoMuted = true;
    this.audioLevel = 0;
    this.presenting = false;
    this.sharingScreen = false;
    this.networkRoute = new NetworkRoute();
  }
}

// All remote devices in a group call and their associated state.
export class RemoteDeviceState {
  demuxId: number; // UInt32
  userId: Uint8Array<ArrayBuffer>;
  mediaKeysReceived: boolean;
  audioMuted: boolean | undefined;
  videoMuted: boolean | undefined;
  audioLevel: NormalizedAudioLevel;
  presenting: boolean | undefined;
  sharingScreen: boolean | undefined;
  videoAspectRatio: number | undefined; // Float
  addedTime: string; // unix millis (to be converted to a numeric type)
  speakerTime: string; // unix millis; 0 if they've never spoken (to be converted to a numeric type)
  forwardingVideo: boolean | undefined;
  isHigherResolutionPending: boolean;

  constructor(
    demuxId: number,
    userId: Uint8Array<ArrayBuffer>,
    addedTime: string,
    speakerTime: string,
    mediaKeysReceived: boolean
  ) {
    this.demuxId = demuxId;
    this.userId = userId;
    this.mediaKeysReceived = mediaKeysReceived;
    this.audioLevel = 0;
    this.addedTime = addedTime;
    this.speakerTime = speakerTime;
    this.isHigherResolutionPending = false;
  }
}

// Used to communicate the group membership to RingRTC for a group call.
export class GroupMemberInfo {
  userId: Uint8Array<ArrayBuffer>;
  userIdCipherText: Uint8Array<ArrayBuffer>;

  constructor(
    userId: Uint8Array<ArrayBuffer>,
    userIdCipherText: Uint8Array<ArrayBuffer>
  ) {
    this.userId = userId;
    this.userIdCipherText = userIdCipherText;
  }
}

// Used for the application to communicate the actual resolutions of
// each device in a group call to RingRTC and the SFU.
export class VideoRequest {
  demuxId: number; // UInt32
  width: number; // UInt16
  height: number; // UInt16
  framerate: number | undefined; // UInt16

  constructor(
    demuxId: number,
    width: number,
    height: number,
    framerate: number | undefined
  ) {
    this.demuxId = demuxId;
    this.width = width;
    this.height = height;
    this.framerate = framerate;
  }
}

export enum GroupCallKind {
  SignalGroup,
  CallLink,
}

export type GroupCallObserver = {
  requestMembershipProof(groupCall: GroupCall): void;
  requestGroupMembers(groupCall: GroupCall): void;
  onLocalDeviceStateChanged(groupCall: GroupCall): void;
  onRemoteDeviceStatesChanged(groupCall: GroupCall): void;
  onAudioLevels(groupCall: GroupCall): void;
  onLowBandwidthForVideo(groupCall: GroupCall, recovered: boolean): void;
  onReactions(groupCall: GroupCall, reactions: Array<Reaction>): void;
  onRaisedHands(groupCall: GroupCall, raisedHands: Array<number>): void;
  onPeekChanged(groupCall: GroupCall): void;
  onEnded(
    groupCall: GroupCall,
    reason: CallEndReason,
    summary: CallSummary
  ): void;
  onSpeechEvent(groupCall: GroupCall, event: SpeechEvent): void;
  onRemoteMute(groupCall: GroupCall, demuxId: number): void;
  onObservedRemoteMute(
    groupCall: GroupCall,
    sourceDemuxId: number,
    targetDemuxId: number
  ): void;
};

export type GroupCallSvcConfig = {
  mode: string;
  modeForScreenshare: string;
  maxBitrateBps: number | undefined;
};

export class GroupCall {
  private readonly _kind: GroupCallKind;
  private readonly _callManager: CallManager;
  private readonly _observer: GroupCallObserver;

  private readonly _clientId: GroupCallClientId;

  private readonly _logger: Logger;

  public get clientId(): GroupCallClientId {
    return this._clientId;
  }

  private readonly _localDeviceState: LocalDeviceState;
  private _remoteDeviceStates: Array<RemoteDeviceState> | undefined;

  private _peekInfo: PeekInfo | undefined;

  // Called by UI via RingRTC object
  constructor(
    kind: GroupCallKind,
    callManager: CallManager,
    observer: GroupCallObserver,
    clientId: GroupCallClientId,
    logger: Logger
  ) {
    this._kind = kind;
    this._callManager = callManager;
    this._observer = observer;
    this._clientId = clientId;
    this._localDeviceState = new LocalDeviceState();
    this._logger = logger;
  }

  private logError(message: string): void {
    this._logger.logError('GroupCall', message);
  }

  private logWarn(message: string): void {
    this._logger.logWarn('GroupCall', message);
  }

  private logInfo(message: string): void {
    this._logger.logInfo('GroupCall', message);
  }

  getKind(): GroupCallKind {
    return this._kind;
  }

  // Called by UI
  connect(): void {
    this._callManager.connect(this._clientId);
  }

  // Called by UI
  join(): void {
    this._callManager.join(this._clientId);
  }

  // Called by UI
  leave(): void {
    this._callManager.leave(this._clientId);
  }

  // Called by UI
  disconnect(): void {
    this._callManager.disconnect(this._clientId);
  }

  // Called by UI
  getLocalDeviceState(): LocalDeviceState {
    return this._localDeviceState;
  }

  // Called by UI
  getRemoteDeviceStates(): Array<RemoteDeviceState> | undefined {
    return this._remoteDeviceStates;
  }

  // Called by UI
  getPeekInfo(): PeekInfo | undefined {
    return this._peekInfo;
  }

  // Called by UI
  getCallId(): CallId | undefined {
    const eraId = this._peekInfo?.eraId;

    if (eraId) {
      return callIdFromEra(eraId);
    }

    return undefined;
  }

  // Called by UI
  setOutgoingAudioMuted(muted: boolean): void {
    this.logInfo(`setOutgoingAudioMuted: ${muted}`);
    this._localDeviceState.audioMuted = muted;
    this._callManager.setOutgoingAudioMuted(this._clientId, muted);
    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by UI
  setOutgoingAudioMutedRemotely(source: number): void {
    this.logInfo(`setOutgoingAudioMutedRemotely: ${source}`);
    this._localDeviceState.audioMuted = true;
    this._callManager.setOutgoingAudioMutedRemotely(this._clientId, source);
    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by UI
  sendRemoteMuteRequest(target: number): void {
    this._callManager.sendRemoteMuteRequest(this._clientId, target);
  }

  // Called by UI
  setIncomingAudioMuted(demuxId: number, muted: boolean): void {
    this.logInfo(`setIncomingAudioMuted: ${demuxId} ${muted}`);
    this._callManager.setIncomingAudioMuted(this._clientId, demuxId, muted);
  }

  // Called by UI
  setIncomingAudioVolume(demuxId: number, volume: number): void {
    this.logInfo(`setIncomingAudioVolume: ${demuxId} ${volume}`);
    this._callManager.setIncomingAudioVolume(this._clientId, demuxId, volume);
  }

  // Called by UI
  react(value: string): void {
    this._callManager.groupReact(this._clientId, value);
  }

  // Called by UI
  raiseHand(raise: boolean): void {
    this._callManager.groupRaiseHand(this._clientId, raise);
  }

  // Called by UI
  setOutgoingVideoMuted(muted: boolean): void {
    this._localDeviceState.videoMuted = muted;
    this._callManager.setOutgoingVideoMuted(this._clientId, muted);
    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by UI
  setPresenting(presenting: boolean): void {
    this._localDeviceState.presenting = presenting;
    this._callManager.setPresenting(this._clientId, presenting);
    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by UI
  setOutgoingVideoIsScreenShare(isScreenShare: boolean): void {
    this._localDeviceState.sharingScreen = isScreenShare;
    this._callManager.setOutgoingGroupCallVideoIsScreenShare(
      this._clientId,
      isScreenShare
    );
    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by UI
  ringAll(): void {
    this._callManager.groupRing(this._clientId, undefined);
  }

  // Called by UI
  resendMediaKeys(): void {
    this._callManager.resendMediaKeys(this._clientId);
  }

  // Called by UI
  setDataMode(dataMode: DataMode): void {
    this._callManager.setDataMode(this._clientId, dataMode);
  }

  // Called by UI
  requestVideo(
    resolutions: Array<VideoRequest>,
    activeSpeakerHeight: number
  ): void {
    this._callManager.requestVideo(
      this._clientId,
      resolutions,
      activeSpeakerHeight
    );
  }

  // Called by UI
  approveUser(otherUserId: Uint8Array<ArrayBuffer>): void {
    this._callManager.approveUser(this._clientId, otherUserId);
  }

  // Called by UI
  denyUser(otherUserId: Uint8Array<ArrayBuffer>): void {
    this._callManager.denyUser(this._clientId, otherUserId);
  }

  // Called by UI
  removeClient(otherClientDemuxId: number): void {
    this._callManager.removeClient(this._clientId, otherClientDemuxId);
  }

  // Called by UI
  blockClient(otherClientDemuxId: number): void {
    this._callManager.blockClient(this._clientId, otherClientDemuxId);
  }

  // Called by UI
  setGroupMembers(members: Array<GroupMemberInfo>): void {
    this._callManager.setGroupMembers(this._clientId, members);
  }

  // Called by UI
  setMembershipProof(proof: Uint8Array<ArrayBuffer>): void {
    this._callManager.setMembershipProof(this._clientId, proof);
  }

  // Called by Rust via RingRTC object
  requestMembershipProof(): void {
    this._observer.requestMembershipProof(this);
  }

  // Called by Rust via RingRTC object
  requestGroupMembers(): void {
    this._observer.requestGroupMembers(this);
  }

  // Called by Rust via RingRTC object
  handleConnectionStateChanged(connectionState: ConnectionState): void {
    this._localDeviceState.connectionState = connectionState;

    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by Rust via RingRTC object
  handleJoinStateChanged(
    joinState: JoinState,
    demuxId: number | undefined
  ): void {
    this._localDeviceState.joinState = joinState;

    // Don't set to undefined after we leave so we can still know the demuxId after we leave.
    if (demuxId != undefined) {
      this._localDeviceState.demuxId = demuxId;
    }

    this._observer.onLocalDeviceStateChanged(this);
  }

  // Called by Rust via RingRTC object
  handleNetworkRouteChanged(localNetworkAdapterType: NetworkAdapterType): void {
    this._localDeviceState.networkRoute.localAdapterType =
      localNetworkAdapterType;

    this._observer.onLocalDeviceStateChanged(this);
  }

  handleAudioLevels(
    capturedLevel: RawAudioLevel,
    receivedLevels: Array<ReceivedAudioLevel>
  ): void {
    this._localDeviceState.audioLevel = normalizeAudioLevel(capturedLevel);
    if (this._remoteDeviceStates != undefined) {
      for (const received of receivedLevels) {
        for (const remoteDeviceState of this._remoteDeviceStates) {
          if (remoteDeviceState.demuxId == received.demuxId) {
            remoteDeviceState.audioLevel = normalizeAudioLevel(received.level);
          }
        }
      }
    }

    this._observer.onAudioLevels(this);
  }

  handleLowBandwidthForVideo(recovered: boolean): void {
    this._observer.onLowBandwidthForVideo(this, recovered);
  }

  handleReactions(reactions: Array<Reaction>): void {
    this._observer.onReactions(this, reactions);
  }

  handleRaisedHands(raisedHands: Array<number>): void {
    this._observer.onRaisedHands(this, raisedHands);
  }

  // Called by Rust via RingRTC object
  handleRemoteDevicesChanged(
    remoteDeviceStates: Array<RemoteDeviceState>
  ): void {
    // We don't get aspect ratios from RingRTC, so make sure to copy them over.
    for (const noo of remoteDeviceStates) {
      const old = this._remoteDeviceStates?.find(
        candidate => candidate.demuxId == noo.demuxId
      );
      noo.videoAspectRatio = old?.videoAspectRatio;
    }

    this._remoteDeviceStates = remoteDeviceStates;

    this._observer.onRemoteDeviceStatesChanged(this);
  }

  // Called by Rust via RingRTC object
  handlePeekChanged(info: PeekInfo): void {
    this._peekInfo = info;

    this._observer.onPeekChanged(this);
  }

  // Called by Rust via RingRTC object
  handleEnded(reason: CallEndReason, summary: CallSummary): void {
    this._callManager.deleteGroupCallClient(this._clientId);

    this._observer.onEnded(this, reason, summary);
  }

  // With this, a GroupCall is a VideoFrameSender
  sendVideoFrame(
    width: number,
    height: number,
    format: VideoPixelFormatEnum,
    buffer: Uint8Array<ArrayBuffer>
  ): void {
    this._callManager.sendVideoFrame(width, height, format, buffer);
  }

  // With this, a GroupCall can provide a VideoFrameSource for each remote device.
  getVideoSource(remoteDemuxId: number): GroupCallVideoFrameSource {
    return new GroupCallVideoFrameSource(
      this._callManager,
      this,
      remoteDemuxId
    );
  }

  // Called by the GroupCallVideoFrameSource when it receives a video frame.
  setRemoteAspectRatio(remoteDemuxId: number, aspectRatio: number): void {
    const remoteDevice = this._remoteDeviceStates?.find(
      device => device.demuxId == remoteDemuxId
    );
    if (!!remoteDevice && remoteDevice.videoAspectRatio != aspectRatio) {
      remoteDevice.videoAspectRatio = aspectRatio;
      this._observer.onRemoteDeviceStatesChanged(this);
    }
  }

  setRtcStatsInterval(intervalMillis: number): void {
    this._callManager.setRtcStatsInterval(this._clientId, intervalMillis);
  }

  handleSpeechEvent(event: SpeechEvent): void {
    this._observer.onSpeechEvent(this, event);
  }

  onRemoteMute(demuxId: number): void {
    this._observer.onRemoteMute(this, demuxId);
  }

  onObservedRemoteMute(sourceDemuxId: number, targetDemuxId: number): void {
    this._observer.onObservedRemoteMute(this, sourceDemuxId, targetDemuxId);
  }
}

class GroupCallVideoFrameSource {
  private readonly _callManager: CallManager;
  private readonly _groupCall: GroupCall;
  private readonly _remoteDemuxId: number; // Uint32

  constructor(
    callManager: CallManager,
    groupCall: GroupCall,
    remoteDemuxId: number // Uint32
  ) {
    this._callManager = callManager;
    this._groupCall = groupCall;
    this._remoteDemuxId = remoteDemuxId;
  }

  receiveVideoFrame(
    buffer: Uint8Array<ArrayBuffer>,
    maxWidth: number,
    maxHeight: number
  ): [number, number] | undefined {
    const frame = this._callManager.receiveGroupCallVideoFrame(
      this._groupCall.clientId,
      this._remoteDemuxId,
      buffer,
      maxWidth,
      maxHeight
    );
    if (frame) {
      const [width, height] = frame;
      this._groupCall.setRemoteAspectRatio(this._remoteDemuxId, width / height);
    }
    return frame;
  }
}

export type UserId = string;

export type DeviceId = number;

export type CallId = bigint;

export class CallingMessage {
  offer?: OfferMessage;
  answer?: AnswerMessage;
  iceCandidates?: Array<IceCandidateMessage>;
  busy?: BusyMessage;
  hangup?: HangupMessage;
  opaque?: OpaqueMessage;
  destinationDeviceId?: DeviceId;
}

export class OfferMessage {
  callId: CallId;
  type: OfferType;
  opaque: Uint8Array<ArrayBuffer>;

  constructor(
    callId: CallId,
    type: OfferType,
    opaque: Uint8Array<ArrayBuffer>
  ) {
    this.callId = callId;
    this.type = type;
    this.opaque = opaque;
  }
}

export enum OfferType {
  AudioCall = 0,
  VideoCall = 1,
}

export class AnswerMessage {
  callId: CallId;
  opaque: Uint8Array<ArrayBuffer>;

  constructor(callId: CallId, opaque: Uint8Array<ArrayBuffer>) {
    this.callId = callId;
    this.opaque = opaque;
  }
}

export class IceCandidateMessage {
  callId: CallId;
  opaque: Uint8Array<ArrayBuffer>;

  constructor(callId: CallId, opaque: Uint8Array<ArrayBuffer>) {
    this.callId = callId;
    this.opaque = opaque;
  }
}

export class BusyMessage {
  callId: CallId;

  constructor(callId: CallId) {
    this.callId = callId;
  }
}

export class HangupMessage {
  callId: CallId;
  type: HangupType;
  deviceId: DeviceId;

  constructor(callId: CallId, type: HangupType, deviceId: DeviceId) {
    this.callId = callId;
    this.type = type;
    this.deviceId = deviceId;
  }
}

export class OpaqueMessage {
  data?: Uint8Array<ArrayBuffer>;
}

export enum HangupType {
  Normal = 0,
  Accepted = 1,
  Declined = 2,
  Busy = 3,
  NeedPermission = 4,
}

export enum DataMode {
  Low = 0,
  Normal = 1,
}

/// Describes why a ring was cancelled.
export enum RingCancelReason {
  /// The user explicitly clicked "Decline".
  DeclinedByUser = 0,
  /// The device is busy with another call.
  Busy,
}

export type CallManager = {
  setConfig(config: Config): void;
  setSelfUuid(uuid: Uint8Array<ArrayBuffer>): void;
  addAsset(
    assetGroup: string,
    filePath: string | null,
    content: Uint8Array<ArrayBuffer> | null
  ): void;
  createOutgoingCall(
    remoteUserId: UserId,
    isVideoCall: boolean,
    localDeviceId: DeviceId
  ): CallId;
  proceed(
    callId: CallId,
    iceServers: Array<IceServer>,
    hideIp: boolean,
    callConfig: CallConfig,
    audioLevelsIntervalMillis: number
  ): void;
  accept(callId: CallId): void;
  ignore(callId: CallId): void;
  hangup(): void;
  cancelGroupRing(
    groupId: GroupId,
    ringId: string,
    reason: RingCancelReason | null
  ): void;
  signalingMessageSent(callId: CallId): void;
  signalingMessageSendFailed(callId: CallId): void;
  setOutgoingAudioEnabled(enabled: boolean): void;
  setMicrophoneWarmupEnabled(enabled: boolean, requestId: number): void;
  setOutgoingVideoEnabled(enabled: boolean): void;
  setOutgoingVideoIsScreenShare(enabled: boolean): void;
  updateDataMode(dataMode: DataMode): void;
  sendVideoFrame(
    width: number,
    height: number,
    format: VideoPixelFormatEnum,
    buffer: Uint8Array<ArrayBuffer>
  ): void;
  receiveVideoFrame(
    buffer: Uint8Array<ArrayBuffer>,
    maxWidth: number,
    maxHeight: number
  ): [number, number] | undefined;
  receivedOffer(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    localDeviceId: DeviceId,
    messageAgeSec: number,
    callId: CallId,
    offerType: OfferType,
    opaque: Uint8Array<ArrayBuffer>,
    senderIdentityKey: Uint8Array<ArrayBuffer>,
    receiverIdentityKey: Uint8Array<ArrayBuffer>
  ): void;
  receivedAnswer(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    opaque: Uint8Array<ArrayBuffer>,
    senderIdentityKey: Uint8Array<ArrayBuffer>,
    receiverIdentityKey: Uint8Array<ArrayBuffer>
  ): void;
  receivedIceCandidates(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    candidates: Array<Uint8Array<ArrayBuffer>>
  ): void;
  receivedHangup(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    hangupType: HangupType,
    hangupDeviceId: DeviceId | null
  ): void;
  receivedBusy(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId
  ): void;
  receivedCallMessage(
    remoteUserId: Uint8Array<ArrayBuffer>,
    remoteDeviceId: DeviceId,
    localDeviceId: DeviceId,
    data: Uint8Array<ArrayBuffer>,
    messageAgeSec: number
  ): void;

  receivedHttpResponse(
    requestId: number,
    status: number,
    body: Uint8Array<ArrayBuffer>
  ): void;
  httpRequestFailed(requestId: number, debugInfo: string | undefined): void;

  // Group Calls

  createGroupCallClient(
    groupId: GroupId,
    sfuUrl: string,
    hkdfExtraInfo: Uint8Array<ArrayBuffer>,
    audioLevelsIntervalMillis: number,
    dredDuration: number,
    svcConfig: GroupCallSvcConfig | undefined
  ): GroupCallClientId;
  createCallLinkCallClient(
    sfuUrl: string,
    endorsementPublicKey: Uint8Array<ArrayBuffer>,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: Uint8Array<ArrayBuffer>,
    adminPasskey: Uint8Array<ArrayBuffer> | undefined,
    hkdfExtraInfo: Uint8Array<ArrayBuffer>,
    audioLevelsIntervalMillis: number,
    dredDuration: number,
    svcConfig: GroupCallSvcConfig | undefined
  ): GroupCallClientId;
  deleteGroupCallClient(clientId: GroupCallClientId): void;
  connect(clientId: GroupCallClientId): void;
  join(clientId: GroupCallClientId): void;
  leave(clientId: GroupCallClientId): void;
  disconnect(clientId: GroupCallClientId): void;
  setOutgoingAudioMuted(clientId: GroupCallClientId, muted: boolean): void;
  setOutgoingAudioMutedRemotely(
    clientId: GroupCallClientId,
    source: number
  ): void;
  sendRemoteMuteRequest(clientId: GroupCallClientId, target: number): void;
  setIncomingAudioMuted(
    clientId: GroupCallClientId,
    demuxId: number,
    muted: boolean
  ): void;
  setIncomingAudioVolume(
    clientId: GroupCallClientId,
    demuxId: number,
    volume: number
  ): void;
  setOutgoingVideoMuted(clientId: GroupCallClientId, muted: boolean): void;
  setPresenting(clientId: GroupCallClientId, presenting: boolean): void;
  setOutgoingGroupCallVideoIsScreenShare(
    clientId: GroupCallClientId,
    isScreenShare: boolean
  ): void;
  groupRing(
    clientId: GroupCallClientId,
    recipient: Uint8Array<ArrayBuffer> | undefined
  ): void;
  groupReact(clientId: GroupCallClientId, value: string): void;
  groupRaiseHand(clientId: GroupCallClientId, raise: boolean): void;
  resendMediaKeys(clientId: GroupCallClientId): void;
  setDataMode(clientId: GroupCallClientId, dataMode: DataMode): void;
  requestVideo(
    clientId: GroupCallClientId,
    resolutions: Array<VideoRequest>,
    activeSpeakerHeight: number
  ): void;
  approveUser(
    clientId: GroupCallClientId,
    otherUserId: Uint8Array<ArrayBuffer>
  ): void;
  denyUser(
    clientId: GroupCallClientId,
    otherUserId: Uint8Array<ArrayBuffer>
  ): void;
  removeClient(clientId: GroupCallClientId, otherClientDemuxId: number): void;
  blockClient(clientId: GroupCallClientId, otherClientDemuxId: number): void;
  setGroupMembers(
    clientId: GroupCallClientId,
    members: Array<GroupMemberInfo>
  ): void;
  setMembershipProof(
    clientId: GroupCallClientId,
    proof: Uint8Array<ArrayBuffer>
  ): void;
  // Same as receiveVideoFrame, but with a specific GroupCallClientId and remoteDemuxId.
  receiveGroupCallVideoFrame(
    clientId: GroupCallClientId,
    remoteDemuxId: number,
    buffer: Uint8Array<ArrayBuffer>,
    maxWidth: number,
    maxHeight: number
  ): [number, number] | undefined;
  setRtcStatsInterval(
    clientId: GroupCallClientId,
    intervalMillis: number
  ): void;
  // Responses come back via handleCallLinkResponse
  readCallLink(
    requestId: number,
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: Uint8Array<ArrayBuffer>
  ): void;
  createCallLink(
    requestId: number,
    sfuUrl: string,
    createCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: Uint8Array<ArrayBuffer>,
    adminPasskey: Uint8Array<ArrayBuffer>,
    callLinkPublicParams: Uint8Array<ArrayBuffer>,
    restrictions: number | undefined
  ): void;
  updateCallLink(
    requestId: number,
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: Uint8Array<ArrayBuffer>,
    adminPasskey: Uint8Array<ArrayBuffer>,
    newName: string | undefined,
    newRestrictions: number | undefined,
    newRevoked: boolean | undefined
  ): void;
  deleteCallLink(
    requestId: number,
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: Uint8Array<ArrayBuffer>,
    adminPasskey: Uint8Array<ArrayBuffer>
  ): void;
  // Response comes back via handlePeekResponse
  peekGroupCall(
    requestId: number,
    sfu_url: string,
    membership_proof: Uint8Array<ArrayBuffer>,
    group_members: Array<GroupMemberInfo>
  ): void;
  // Response comes back via handlePeekResponse
  peekCallLinkCall(
    requestId: number,
    sfuUrl: string,
    authCredentialPresentation: Uint8Array<ArrayBuffer>,
    linkRootKey: Uint8Array<ArrayBuffer>
  ): void;

  getAudioInputs(): AudioDeviceList | undefined;
  setAudioInputById(id: string, requestId: number): void;
  getAudioOutputs(): AudioDeviceList | undefined;
  setAudioOutputById(id: string, requestId: number): void;
  setVoiceProcessingEnabled(enabled: boolean, requestId: number): void;
  logBookmarkMessage(): void;
};

export type CallManagerCallbacks = {
  onStartOutgoingCall(remoteUserId: UserId, callId: CallId): void;
  onStartIncomingCall(
    remoteUserId: UserId,
    callId: CallId,
    isVideoCall: boolean
  ): void;
  onCallState(remoteUserId: UserId, state: CallState): void;
  onCallRejected(
    remoteUserId: UserId,
    callId: CallId,
    rejectReason: CallRejectReason,
    ageSec: number
  ): void;
  onCallEnded(
    remoteUserId: UserId,
    callId: CallId,
    endedReason: CallEndReason,
    summary: CallSummary
  ): void;
  onRemoteAudioEnabled(remoteUserId: UserId, enabled: boolean): void;
  onRemoteVideoEnabled(remoteUserId: UserId, enabled: boolean): void;
  onRemoteSharingScreen(remoteUserId: UserId, enabled: boolean): void;
  onSendOffer(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    mediaType: number,
    opaque: Uint8Array<ArrayBuffer>
  ): void;
  onSendAnswer(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    opaque: Uint8Array<ArrayBuffer>
  ): void;
  onSendIceCandidates(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    candidates: Array<Uint8Array<ArrayBuffer>>
  ): void;
  onSendHangup(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean,
    HangupType: HangupType,
    hangupDeviceId: DeviceId | null
  ): void;
  onSendBusy(
    remoteUserId: UserId,
    remoteDeviceId: DeviceId,
    callId: CallId,
    broadcast: boolean
  ): void;
  sendCallMessage(
    recipientUuid: Uint8Array<ArrayBuffer>,
    message: Uint8Array<ArrayBuffer>,
    urgency: CallMessageUrgency
  ): void;
  sendCallMessageToGroup(
    groupId: GroupId,
    message: Uint8Array<ArrayBuffer>,
    urgency: CallMessageUrgency,
    overrideRecipients: Array<Uint8Array<ArrayBuffer>>
  ): void;
  sendCallMessageToAdhocGroup(
    message: Uint8Array<ArrayBuffer>,
    urgency: CallMessageUrgency,
    expiration: Date,
    recipientsAndEndorsements: Array<{
      recipientId: Uint8Array<ArrayBuffer>;
      endorsement: Uint8Array<ArrayBuffer>;
    }>
  ): void;
  sendHttpRequest(
    requestId: number,
    url: string,
    method: HttpMethod,
    headers: { [name: string]: string },
    body: Uint8Array<ArrayBuffer> | undefined
  ): void;

  // Group Calls

  requestMembershipProof(clientId: GroupCallClientId): void;
  requestGroupMembers(clientId: GroupCallClientId): void;
  handleConnectionStateChanged(
    clientId: GroupCallClientId,
    connectionState: ConnectionState
  ): void;
  handleJoinStateChanged(
    clientId: GroupCallClientId,
    joinState: JoinState,
    demuxId: number | undefined
  ): void;
  handleRemoteDevicesChanged(
    clientId: GroupCallClientId,
    remoteDeviceStates: Array<RemoteDeviceState>
  ): void;
  handlePeekChanged(clientId: GroupCallClientId, rawInfo: RawPeekInfo): void;
  handlePeekResponse(
    requestId: number,
    statusCode: number,
    rawInfo: RawPeekInfo | undefined
  ): void;
  handleEnded(
    clientId: GroupCallClientId,
    reason: CallEndReason,
    summary: CallSummary
  ): void;

  onLogMessage(
    level: number,
    fileName: string,
    line: number,
    message: string
  ): void;
};

export enum CallState {
  Prering = 'idle',
  Ringing = 'ringing',
  Accepted = 'connected',
  Reconnecting = 'connecting',
  Ended = 'ended',
}

//
// NOTE:
//
// The ordering of CallEndReason must be kept in sync with the ordering of CallEndReason
// in <project-root>/src/rust/common/mod.rs.
//

export enum CallEndReason {
  LocalHangup = 0,
  RemoteHangup,
  RemoteHangupNeedPermission,
  RemoteHangupAccepted,
  RemoteHangupDeclined,
  RemoteHangupBusy,
  RemoteBusy,
  RemoteGlare,
  RemoteReCall,
  Timeout,
  InternalFailure,
  SignalingFailure,
  ConnectionFailure,
  AppDroppedCall,
  DeviceExplicitlyDisconnected,
  ServerExplicitlyDisconnected,
  DeniedRequestToJoinCall,
  RemovedFromCall,
  CallManagerIsBusy,
  SfuClientFailedToJoin,
  FailedToCreatePeerConnectionFactory,
  FailedToNegotiatedSrtpKeys,
  FailedToCreatePeerConnection,
  FailedToStartPeerConnection,
  FailedToUpdatePeerConnection,
  FailedToSetMaxSendBitrate,
  IceFailedWhileConnecting,
  IceFailedAfterConnected,
  ServerChangedDemuxId,
  HasMaxDevices,
}

//
// NOTE:
//
// The ordering of CallRejectReason must be kept in sync with the ordering of RejectReason
// in <project-root>/src/rust/src/native.rs.
//

export enum CallRejectReason {
  GlareHandlingFailure,
  ReceivedOfferExpired,
  ReceivedOfferWhileActive,
  ReceivedOfferWithGlare,
}

export enum CallLogLevel {
  Off,
  Error,
  Warn,
  Info,
  Debug,
  Trace,
}
