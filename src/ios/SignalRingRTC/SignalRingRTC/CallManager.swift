//
// Copyright 2019-2021 Signal Messenger, LLC
// SPDX-License-Identifier: AGPL-3.0-only
//

internal import RingRTCFfi
import WebRTC

// Errors that the Call Manager APIs can throw.
@available(iOSApplicationExtension, unavailable)
public enum CallManagerError: Error {
    case apiFailed(description: String)
}

//
// NOTE:
// 
// The ordering of CallEndReason must be kept in sync with the ordering of CallEndReason
// in <project-root>/src/rust/common/mod.rs.
// 

@available(iOSApplicationExtension, unavailable)
public enum CallEndReason: Int32 {
    /// The call ended because of a local hangup. For direct calls.
    case localHangup = 0
    /// The call ended because of a remote hangup. For direct calls.
    case remoteHangup
    /// The call ended because the remote needs permission. For direct calls.
    case remoteHangupNeedPermission
    /// The call ended because the call was accepted by a different device. For direct calls.
    case remoteHangupAccepted
    /// The call ended because the call was declined by a different device. For direct calls.
    case remoteHangupDeclined
    /// The call ended because the call was declared busy by a different device. For direct calls.
    case remoteHangupBusy
    /// The call ended because of a remote busy message from a callee. For direct calls.
    case remoteBusy
    /// The call ended because of glare, receiving an offer from the same remote
    /// while calling them. For direct calls.
    case remoteGlare
    /// The call ended because of recall, receiving an offer from the same remote
    /// while still in an existing call with them. For direct calls.
    case remoteReCall
    /// The call ended because it timed out during setup. For direct calls.
    case timeout
    /// The call ended because of an internal error condition. For direct calls.
    case internalFailure
    /// The call ended because a signaling message couldn't be sent. For direct calls.
    case signalingFailure
    /// The call ended because the connection setup failed. For direct calls.
    case connectionFailure
    /// The call ended because the application wanted to drop the call. For direct calls.
    case appDroppedCall
    /// The client disconnected by calling the disconnect() API. For group calls.
    case deviceExplicitlyDisconnected
    /// The server disconnected due to policy or some other controlled reason. For group calls.
    case serverExplicitlyDisconnected
    /// An admin denied your request to join the call. For group calls.
    case deniedRequestToJoinCall
    /// An admin removed you from the call. For group calls.
    case removedFromCall
    /// Another direct call or group call is currently in progress and using media resources.
    /// For group calls.
    case callManagerIsBusy
    /// Could not join the group call. For group calls.
    case sfuClientFailedToJoin
    /// Could not create a usable peer connection factory for media. For group calls.
    case failedToCreatePeerConnectionFactory
    /// Could not negotiate SRTP keys with a DHE. For group calls.
    case failedToNegotiateSrtpKeys
    /// Could not create a peer connection for media. For group calls.
    case failedToCreatePeerConnection
    /// Could not start the peer connection for media. For group calls.
    case failedToStartPeerConnection
    /// Could not update the peer connection for media. For group calls.
    case failedToUpdatePeerConnection
    /// Could not set the requested bitrate for media. For group calls.
    case failedToSetMaxSendBitrate
    /// Could not connect successfully. For group calls.
    case iceFailedWhileConnecting
    /// Lost a connection and retries were unsuccessful. For group calls.
    case iceFailedAfterConnected
    /// Unexpected change in demuxId requiring a new group call. For group calls.
    case serverChangedDemuxId
    /// The SFU reported that the group call is full. For group calls.
    case hasMaxDevices
}

/// Primary events a Call UI can act upon.
@available(iOSApplicationExtension, unavailable)
public enum CallManagerEvent: Int32 {
    /// Inbound call only: The call signaling (ICE) is complete.
    case ringingLocal = 0
    /// Outbound call only: The call signaling (ICE) is complete.
    case ringingRemote
    /// The local side has accepted and connected the call.
    case connectedLocal
    /// The remote side has accepted and connected the call.
    case connectedRemote
    /// The remote side has enabled audio.
    case remoteAudioEnable
    /// The remote side has disabled audio.
    case remoteAudioDisable
    /// The remote side has enabled video.
    case remoteVideoEnable
    /// The remote side has disabled video.
    case remoteVideoDisable
    /// The remote side has enabled screen sharing.
    case remoteSharingScreenEnable
    /// The remote side has disabled screen sharing.
    case remoteSharingScreenDisable
    /// The call dropped while connected and is now reconnecting.
    case reconnecting
    /// The call dropped while connected and is now reconnected.
    case reconnected
    /// The call ended because there was a failure during glare handling.
    case glareHandlingFailure
    /// The received offer is expired.
    case receivedOfferExpired
    /// Received an offer while already handling an active call.
    case receivedOfferWhileActive
    /// Received an offer while already handling an active call and glare detected.
    case receivedOfferWithGlare
}

// In sync with WebRTC's PeerConnection.AdapterType.
// Despite how it looks, this is not an option set.
// A network adapter type can only be one of the listed values.
// And there are a few oddities to note:
// - "cellular" means we don't know if it's 2G, 3G, 4G, 5G, ...
//   If we know, it will be one of those corresponding enum values.
//   This means to know if something is cellular or not, you must
//   check all of those values.
// - "anyAddress" means we don't know the adapter type (like "unknown")
//   but it's because we bound to the default IP address (0.0.0.0)
//   so it's probably the default adapter (wifi if available, for example)
//   This is unlikely to happen in practice.
@available(iOSApplicationExtension, unavailable)
public enum NetworkAdapterType: Int32 {
  case unknown = 0
  case ethernet = 1
  case wifi = 2
  case cellular = 4
  case vpn = 8
  case loopback = 16
  case anyAddress = 32
  case cellular2G = 64
  case cellular3G = 128
  case cellular4G = 256
  case cellular5G = 512
}

/// Info about the current network route for sending audio/video/data
@available(iOSApplicationExtension, unavailable)
public struct NetworkRoute {
    public let localAdapterType: NetworkAdapterType

    public init(localAdapterType: NetworkAdapterType) {
        self.localAdapterType = localAdapterType
    }
}

/// The data mode allows the client to limit the media bandwidth used.
@available(iOSApplicationExtension, unavailable)
public enum DataMode: Int32 {
    /// Intended for low bitrate video calls. Useful to reduce
    /// bandwidth costs, especially on mobile data networks.
    case low = 0
    /// (Default) No specific constraints, but keep a relatively
    /// high bitrate to ensure good quality.
    case normal = 1
}

/// Type of hangup message.
@available(iOSApplicationExtension, unavailable)
public enum HangupType: Int32 {
    /// Normal hangup, typically remote user initiated.
    case normal = 0
    /// Call was accepted elsewhere by a different device.
    case accepted = 1
    /// Call was declined elsewhere by a different device.
    case declined = 2
    /// Call was declared busy elsewhere by a different device.
    case busy = 3
    /// Call needed permission on a different device.
    case needPermission = 4
}

@available(iOSApplicationExtension, unavailable)
public enum CallMessageUrgency: Int32 {
    case droppable = 0
    case handleImmediately
}

/// Describes why a ring was cancelled.
@available(iOSApplicationExtension, unavailable)
public enum RingCancelReason: Int32 {
    /// The user explicitly clicked "Decline".
    case declinedByUser = 0
    /// The device is busy with another call.
    case busy
}

@available(iOSApplicationExtension, unavailable)
public enum RingUpdate: Int32 {
    /// The sender is trying to ring this user.
    case requested = 0
    /// The sender tried to ring this user, but it's been too long.
    case expiredRing
    /// Call was accepted elsewhere by a different device.
    case acceptedOnAnotherDevice
    /// Call was declined elsewhere by a different device.
    case declinedOnAnotherDevice
    /// This device is currently on a different call.
    case busyLocally
    /// A different device is currently on a different call.
    case busyOnAnotherDevice
    /// The sender cancelled the ring request.
    case cancelledByRinger
}

/// Class to wrap the group call dictionary so group call objects can reference
/// it. All operations must be done on the main thread.
@available(iOSApplicationExtension, unavailable)
class GroupCallByClientId {
    private var groupCallByClientId: [UInt32: GroupCall] = [:]

    subscript(clientId: UInt32) -> GroupCall? {
        get { groupCallByClientId[clientId] }
        set { groupCallByClientId[clientId] = newValue }
    }
}

@available(iOSApplicationExtension, unavailable)
public protocol CallManagerDelegate: AnyObject {

    associatedtype CallManagerDelegateCallType: CallManagerCallReference

    /**
     * A call, either outgoing or incoming, should be started by the application.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldStartCall call: CallManagerDelegateCallType, callId: UInt64, isOutgoing: Bool, callMediaType: CallMediaType)
    
    /**
     * onCallEnded will be invoked whenever a call ends.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onCallEnded call: CallManagerDelegateCallType, callId: UInt64, reason: CallEndReason, summary: CallSummary)

    /**
     * onEvent will be invoked in response to Call Manager library operations.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onEvent call: CallManagerDelegateCallType, event: CallManagerEvent)

    /**
     * onNetworkRouteChangedFor will be invoked when changes to the network routing (e.g. wifi/cellular) are detected.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onNetworkRouteChangedFor call: CallManagerDelegateCallType, networkRoute: NetworkRoute)

    /**
     * onAudiolevelsFor will be invoked regularly to provide audio levels.
     * Invoked *synchronously*.
     */
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onAudioLevelsFor call: CallManagerDelegateCallType, capturedLevel: UInt16, receivedLevel: UInt16)

    /**
     * onLowBandwidthForVideoFor will be invoked when the estimated upload
     * bandwidth is too low to send video reliably.
     *
     * When this is first called, recovered will be false. The second call (if
     * any) will have recovered set to true and will be called when the upload
     * bandwidth is high enough to send video reliably.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onLowBandwidthForVideoFor call: CallManagerDelegateCallType, recovered: Bool)

    /**
     * An Offer message should be sent to the given remote.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendOffer callId: UInt64, call: CallManagerDelegateCallType, destinationDeviceId: UInt32?, opaque: Data, callMediaType: CallMediaType)

    /**
     * An Answer message should be sent to the given remote.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendAnswer callId: UInt64, call: CallManagerDelegateCallType, destinationDeviceId: UInt32?, opaque: Data)

    /**
     * An Ice Candidate message should be sent to the given remote.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendIceCandidates callId: UInt64, call: CallManagerDelegateCallType, destinationDeviceId: UInt32?, candidates: [Data])

    /**
     * A Hangup message should be sent to the given remote.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendHangup callId: UInt64, call: CallManagerDelegateCallType, destinationDeviceId: UInt32?, hangupType: HangupType, deviceId: UInt32)

    /**
     * A Busy message should be sent to the given remote.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendBusy callId: UInt64, call: CallManagerDelegateCallType, destinationDeviceId: UInt32?)

    /**
     * Send a generic call message to the given remote recipient.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendCallMessage recipientUuid: UUID, message: Data, urgency: CallMessageUrgency)

    /**
     * Send a generic call message to a group. Send to all members of the group
     * or, if overrideRecipients is not empty, send to the given subset of members
     * using multi-recipient sealed sender. If the sealed sender request fails,
     * clients should provide a fallback mechanism.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendCallMessageToGroup groupId: Data, message: Data, urgency: CallMessageUrgency, overrideRecipients: [UUID])

    /**
     * Send a generic call message to an adhoc group. Send to all members of the group
     * using multi-recipient sealed sender. If the sealed sender request fails,
     * clients should provide a fallback mechanism.
     * If there is any error, the UI can reset UI state and invoke the reset() API.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, shouldSendCallMessageToAdhocGroup message: Data, urgency: CallMessageUrgency, expiration: Date, recipientsToEndorsements: [UUID: Data])

    /**
     * The local video track has been enabled and can be connected to the
     * UI's display surface/view for the outgoing media.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onUpdateLocalVideoSession call: CallManagerDelegateCallType, session: AVCaptureSession?)

    /**
     * The remote peer has connected and their video track can be connected to the
     * UI's display surface/view for the incoming media.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onAddRemoteVideoTrack call: CallManagerDelegateCallType, track: RTCVideoTrack)

    /**
     * Optional: Indication that the call object retained by RingRTC is being released. This is optional and
     * intended mainly for testing. The client does not need to handle this delegate function.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onCallConcluded call: CallManagerDelegateCallType)

    /**
     * An update from `sender` has come in for the ring in `groupId` identified by `ringId`.
     *
     * `sender` will be the current user's ID if the update came from another device.
     */
    @MainActor
    func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, didUpdateRingForGroup groupId: Data, ringId: Int64, sender: UUID, update: RingUpdate)
}

/// Set optional delegates.
@available(iOSApplicationExtension, unavailable)
extension CallManagerDelegate {
    @MainActor
    public func callManager(_ callManager: CallManager<CallManagerDelegateCallType, Self>, onCallConcluded call: CallManagerDelegateCallType) {
        // Default implementation does nothing.
    }
}

@available(iOSApplicationExtension, unavailable)
public protocol CallManagerCallReference: AnyObject { }

// Implementation of the Call Manager for iOS.
@available(iOSApplicationExtension, unavailable)
public class CallManager<CallType, CallManagerDelegateType>: CallManagerInterfaceDelegate where CallManagerDelegateType: CallManagerDelegate, CallManagerDelegateType.CallManagerDelegateCallType == CallType {

    public weak var delegate: CallManagerDelegateType?

    public var httpClient: HTTPClient
    public var sfuClient: SFUClient

    private var factory: RTCPeerConnectionFactory?

    // This dictionary is shared with each groupCall object, but the
    // permanent reference to it is here.
    private let groupCallByClientId: GroupCallByClientId

    private let peekInfoRequests: Requests<PeekInfo> = Requests()

    private var ringRtcCallManager: UnsafeMutableRawPointer!

    private var isAudioEnabled: Bool = true

    private var videoCaptureController: VideoCaptureController?

    public init(httpClient: HTTPClient, fieldTrials: [String: String] = [:], audioDevice: RTCAudioDevice? = nil) {
        // Initialize the global object (mainly for logging).
        CallManagerGlobal.initialize(fieldTrials: fieldTrials)

        self.httpClient = httpClient
        self.sfuClient = SFUClient(httpClient: httpClient)

        // Initialize the WebRTC factory.
        let decoderFactory = RTCDefaultVideoDecoderFactory()
        let encoderFactory = RTCDefaultVideoEncoderFactory()
        if audioDevice != nil {
          self.factory = RTCPeerConnectionFactory(encoderFactory: encoderFactory, decoderFactory: decoderFactory, audioDevice: audioDevice)
        } else {
          self.factory = RTCPeerConnectionFactory(encoderFactory: encoderFactory, decoderFactory: decoderFactory)
        }

        self.groupCallByClientId = GroupCallByClientId()

        // Create an anonymous Call Manager interface. Ownership will
        // be transferred to RingRTC.
        let interface = CallManagerInterface(delegate: self)

        // Create the RingRTC Call Manager itself.
        guard let ringRtcCallManager = ringrtcCreateCallManager(interface.getWrapper(), self.httpClient.rtcClient, self.factory!.getOwnedNativeFactory()) else {
            fail("unable to create ringRtcCallManager")
        }

        self.ringRtcCallManager = ringRtcCallManager

        Logger.debug("object! CallManager created... \(ObjectIdentifier(self))")
    }

    @MainActor
    public func setSelfUuid(_ uuid: UUID) {
        Logger.debug("setSelfUuid")

        let uuidSlice = allocatedAppByteSliceFromData(maybe_data: uuid.data)
        defer { uuidSlice.bytes?.deallocate() }

        let retPtr = ringrtcSetSelfUuid(ringRtcCallManager, uuidSlice)
        if retPtr == nil {
            failDebug("setSelfUuid had an error")
        }
    }

    @MainActor
    public func addAsset(assetGroup: String, filePath: String) throws {
        Logger.debug("addAsset by filePath")

        let assetGroupSlice = allocatedAppByteSliceFromString(maybe_string: assetGroup)
        let filePathSlice = allocatedAppByteSliceFromString(maybe_string: filePath)
        let emptySlice = AppByteSlice(bytes: nil, len: 0)
        defer {
            assetGroupSlice.bytes?.deallocate()
            filePathSlice.bytes?.deallocate()
        }

        let retPtr = ringrtcAddAsset(ringRtcCallManager, assetGroupSlice, filePathSlice, emptySlice)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "addAsset() by filepath function failure")
        }
    }

    @MainActor
    public func addAsset(assetGroup: String, content: Data) throws {
        Logger.debug("addAsset by content")

        let assetGroupSlice = allocatedAppByteSliceFromString(maybe_string: assetGroup)
        let emptySlice = AppByteSlice(bytes: nil, len: 0)
        let contentSlice = allocatedAppByteSliceFromData(maybe_data: content)
        defer {
            assetGroupSlice.bytes?.deallocate()
            contentSlice.bytes?.deallocate()
        }

        let retPtr = ringrtcAddAsset(ringRtcCallManager, assetGroupSlice, emptySlice, contentSlice)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "addAsset() by content function failure")
        }
    }

    deinit {
        // Close the RingRTC Call Manager.
        let retPtr = ringrtcClose(self.ringRtcCallManager)
        if retPtr == nil {
            Logger.warn("Call Manager couldn't be properly closed")
        }

        Logger.debug("object! CallManager destroyed... \(ObjectIdentifier(self))")
    }

    // MARK: - Control API

    /// Place a call to a remote peer.
    ///
    /// - Parameters:
    ///   - call: The application call context
    ///   - callMediaType: The type of call to place (audio or video)
    ///   - localDevice: The local device ID of the client (must be valid for lifetime of the call)
    @MainActor
    public func placeCall(call: CallType, remoteUuid: UUID, callMediaType: CallMediaType, localDevice: UInt32) throws {
        Logger.debug("call")

        let unmanagedCall: Unmanaged<CallType> = Unmanaged.passUnretained(call)

        let remoteUuidSlice = allocatedAppByteSliceFromData(maybe_data: remoteUuid.data)

        defer { remoteUuidSlice.bytes?.deallocate() }

        let retPtr = ringrtcCall(ringRtcCallManager, unmanagedCall.toOpaque(), remoteUuidSlice, callMediaType.rawValue, localDevice)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "call() function failure")
        }

        // Keep the call reference around until rust says we're done with the call.
        _ = unmanagedCall.retain()
    }

    @MainActor
    public func accept(callId: UInt64) throws {
        Logger.debug("accept")

        let retPtr = ringrtcAccept(ringRtcCallManager, callId)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "accept() function failure")
        }
    }

    @MainActor
    public func hangup() throws {
        Logger.debug("hangup")

        let retPtr = ringrtcHangup(ringRtcCallManager)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "hangup() function failure")
        }
    }

    @MainActor
    public func cancelGroupRing(groupId: Data, ringId: Int64, reason: RingCancelReason?) throws {
        Logger.debug("cancelGroupRing")

        let groupId = allocatedAppByteSliceFromData(maybe_data: groupId)
        defer { groupId.bytes?.deallocate() }

        let retPtr = ringrtcCancelGroupRing(ringRtcCallManager, groupId, ringId, reason?.rawValue ?? -1)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "cancelGroupRing() function failure")
        }
    }

    // MARK: - Flow API

    /// Proceed with a call after the shouldStartCall delegate was invoked.
    ///
    /// - Parameters:
    ///   - callId: The callId as provided by the shouldStartCall delegate
    ///   - iceServers: A list of RTC Ice Servers to be provided to WebRTC
    ///   - hideIp: A flag used to hide the IP of the user by using relay (TURN) servers only
    ///   - videoCaptureController: UI provided capturer interface
    ///   - dataMode: The desired data mode to start the session with
    ///   - audioLevelsIntervalMillis: If non-zero, the desired interval between audio level events (in milliseconds)
    ///   - enableVp9Encode: Whether to allow use of the VP9 codec for outgoing (encoded) video for this call
    ///   - enableVp9Decode: Whether to allow use of the VP9 codec for incoming (decoded) video for this call
    ///   - enableH265Encode: Whether to allow use of the H265 codec for outgoing (encoded) video for this call.
    ///   - enableH265Decode: Whether to allow use of the H265 codec for incoming (decoded) video for this call.
    ///   - dredDuration: The DRED redundancy level for the audio encoder (0 = disabled)
    ///   - enableAdaptation: Whether to adapt the audio encoding to the network
    ///   - statsIntervalSecs: If non-nil, overrides the interval between stats reports (in seconds)
    @MainActor
    public func proceed(callId: UInt64, iceServers: [RTCIceServer], hideIp: Bool, videoCaptureController: VideoCaptureController, dataMode: DataMode, audioLevelsIntervalMillis: UInt64?, enableVp9Encode: Bool = false, enableVp9Decode: Bool = true, enableH265Encode: Bool = false, enableH265Decode: Bool = false, dredDuration: UInt8 = 0, enableAdaptation: Bool = false, statsIntervalSecs: UInt16? = nil) throws {
        Logger.info("proceed(): callId: 0x\(String(callId, radix: 16)), hideIp: \(hideIp)")
        for iceServer in iceServers {
            for url in iceServer.urlStrings {
                Logger.info("  server: \(url)");
            }
        }

        // Create a shared media sources.
        let audioConstraints = RTCMediaConstraints(mandatoryConstraints: nil, optionalConstraints: nil)
        let audioSource = self.factory!.audioSource(with: audioConstraints)
        // Note: This must stay "audio1" to stay in sync with V4 signaling.
        let audioTrack = self.factory!.audioTrack(with: audioSource, trackId: "audio1")
        audioTrack.isEnabled = false

        let videoSource = self.factory!.videoSource()
        // Note: This must stay "video1" to stay in sync with V4 signaling.
        let videoTrack = self.factory!.videoTrack(with: videoSource, trackId: "video1")
        videoTrack.isEnabled = false

        // Define maximum output video format for 1:1 calls.
        videoSource.adaptOutputFormat(
            toWidth: 1280,
            height: 720,
            fps: 30
        )

        videoCaptureController.capturerDelegate = videoSource

        let appCallContext = CallContext(audioTrack: audioTrack, videoTrack: videoTrack, videoCaptureController: videoCaptureController)

        let callConfig = AppCallConfig(
            dataMode: dataMode.rawValue,
            dredDuration: dredDuration,
            enableAdaptation: enableAdaptation,
            enableVp9Encode: enableVp9Encode,
            enableVp9Decode: enableVp9Decode,
            enableH265Encode: enableH265Encode && RTCVideoEncoderH264.isH265Supported(),
            enableH265Decode: enableH265Decode && RTCVideoDecoderH264.isH265Supported(),
            statsIntervalSecs: AppOptionalUInt16(value: statsIntervalSecs ?? 0, valid: statsIntervalSecs != nil)
        )
        
        let appIceServerArray = makeAppIceServerArray(iceServers)
        defer {
            destroyAppIceServerArray(appIceServerArray)
        }
        
        let retPtr = ringrtcProceed(ringRtcCallManager, callId, appCallContext.getWrapper(), callConfig, audioLevelsIntervalMillis ?? 0, hideIp, appIceServerArray, audioTrack.getOwnedNativeTrack(), videoTrack.getOwnedNativeTrack())
        
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "proceed() function failure")
        }
    }

    @MainActor
    public func drop(callId: UInt64) {
        Logger.debug("drop")

        let retPtr = ringrtcDrop(ringRtcCallManager, callId)
        if retPtr == nil {
            failDebug("ringrtcDrop() function failure")
        }
    }

    @MainActor
    public func signalingMessageDidSend(callId: UInt64) throws {
        Logger.debug("signalingMessageDidSend")

        let retPtr = ringrtcMessageSent(ringRtcCallManager, callId)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "ringrtcMessageSent() function failure")
        }
    }

    @MainActor
    public func signalingMessageDidFail(callId: UInt64) {
        Logger.debug("signalingMessageDidFail")

        let retPtr = ringrtcMessageSendFailure(ringRtcCallManager, callId)
        if retPtr == nil {
            failDebug("ringrtcMessageSendFailure() function failure")
        }
    }

    @MainActor
    public func reset() {
        Logger.debug("reset")

        let retPtr = ringrtcReset(ringRtcCallManager)
        if retPtr == nil {
            failDebug("ringrtcReset() function failure")
        }
    }

    @MainActor
    public func setLocalAudioEnabled(enabled: Bool) {
        Logger.info("#outgoing_audio_enabled: \(enabled)")

        let retPtr = ringrtcGetActiveCallContext(ringRtcCallManager)
        guard let callContext = retPtr else {
            if enabled {
                failDebug("Can't enable audio on non-existent context")
            }
            return
        }

        let appCallContext: CallContext = Unmanaged.fromOpaque(callContext).takeUnretainedValue()

        appCallContext.setAudioEnabled(enabled: enabled)

        // This will fail silently when called before the call has connected,
        // and we'll try again when the connectedRemote event fires.
        ringrtcSetAudioEnable(ringRtcCallManager, enabled)

        isAudioEnabled = enabled
    }

    @MainActor
    public func setLocalVideoEnabled(call: CallType, enabled: Bool) {
        Logger.debug("setLocalVideoEnabled(\(enabled))")

        let retPtr = ringrtcGetActiveCallContext(ringRtcCallManager)
        guard let callContext = retPtr else {
            if enabled {
                failDebug("Can't enable video on non-existent context")
            }
            return
        }

        let appCallContext: CallContext = Unmanaged.fromOpaque(callContext).takeUnretainedValue()

        if appCallContext.setVideoEnabled(enabled: enabled) {
            // The setting changed, so actually update components to the new state.

            appCallContext.setCameraEnabled(enabled: enabled)

            if ringrtcSetVideoEnable(ringRtcCallManager, enabled) == nil {
                failDebug("ringrtcSetVideoEnable() function failure")
                return
            }

            Task { @MainActor in
                Logger.debug("setLocalVideoEnabled - main async")

                guard let delegate = self.delegate else { return }

                if enabled {
                    delegate.callManager(self, onUpdateLocalVideoSession: call, session: appCallContext.getCaptureSession())
                } else {
                    delegate.callManager(self, onUpdateLocalVideoSession: call, session: nil)
                }
            }
        }
    }

    @MainActor
    public func updateDataMode(dataMode: DataMode) {
        Logger.debug("updateDataMode(\(dataMode))")

        ringrtcUpdateDataMode(ringRtcCallManager, dataMode.rawValue)
    }

    // MARK: - Signaling API

    @MainActor
    public func receivedOffer(call: CallType, remoteUuid: UUID, sourceDevice: UInt32, callId: UInt64, opaque: Data, messageAgeSec: UInt64, callMediaType: CallMediaType, localDevice: UInt32, senderIdentityKey: Data, receiverIdentityKey: Data) throws {
        Logger.debug("receivedOffer")

        let unmanagedRemote: Unmanaged<CallType> = Unmanaged.passUnretained(call)

        let remoteUuidSlice = allocatedAppByteSliceFromData(maybe_data: remoteUuid.data)
        let opaqueSlice = allocatedAppByteSliceFromData(maybe_data: opaque)
        let senderIdentityKeySlice = allocatedAppByteSliceFromData(maybe_data: senderIdentityKey)
        let receiverIdentityKeySlice = allocatedAppByteSliceFromData(maybe_data: receiverIdentityKey)

        // Make sure to release the allocated memory when the function exists,
        // to ensure that the pointers are still valid when used in the RingRTC
        // API function.
        defer {
            remoteUuidSlice.bytes?.deallocate()
            opaqueSlice.bytes?.deallocate()
            senderIdentityKeySlice.bytes?.deallocate()
            receiverIdentityKeySlice.bytes?.deallocate()
        }

        let retPtr = ringrtcReceivedOffer(ringRtcCallManager, callId, unmanagedRemote.toOpaque(), remoteUuidSlice, sourceDevice, opaqueSlice, messageAgeSec, callMediaType.rawValue, localDevice, senderIdentityKeySlice, receiverIdentityKeySlice)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "receivedOffer() function failure")
        }

        // Keep the call reference around until rust says we're done with the call.
        _ = unmanagedRemote.retain()
    }

    @MainActor
    public func receivedAnswer(remoteUuid: UUID, sourceDevice: UInt32, callId: UInt64, opaque: Data, senderIdentityKey: Data, receiverIdentityKey: Data) throws {
        Logger.debug("receivedAnswer")

        let remoteUuidSlice = allocatedAppByteSliceFromData(maybe_data: remoteUuid.data)
        let opaqueSlice = allocatedAppByteSliceFromData(maybe_data: opaque)
        let senderIdentityKeySlice = allocatedAppByteSliceFromData(maybe_data: senderIdentityKey)
        let receiverIdentityKeySlice = allocatedAppByteSliceFromData(maybe_data: receiverIdentityKey)

        // Make sure to release the allocated memory when the function exists,
        // to ensure that the pointers are still valid when used in the RingRTC
        // API function.
        defer {
            remoteUuidSlice.bytes?.deallocate()
            opaqueSlice.bytes?.deallocate()
            senderIdentityKeySlice.bytes?.deallocate()
            receiverIdentityKeySlice.bytes?.deallocate()
        }

        let retPtr = ringrtcReceivedAnswer(ringRtcCallManager, callId, remoteUuidSlice, sourceDevice, opaqueSlice, senderIdentityKeySlice, receiverIdentityKeySlice)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "receivedAnswer() function failure")
        }
    }

    @MainActor
    public func receivedIceCandidates(remoteUuid: UUID, sourceDevice: UInt32, callId: UInt64, candidates: [Data]) throws {
        Logger.debug("receivedIceCandidates")

        let remoteUuidSlice = allocatedAppByteSliceFromData(maybe_data: remoteUuid.data)
        let appIceCandidates: [AppByteSlice] = candidates.map { candidate in
            return allocatedAppByteSliceFromData(maybe_data: candidate)
        }

        // Make sure to release the allocated memory when the function exists,
        // to ensure that the pointers are still valid when used in the RingRTC
        // API function.
        defer {
            remoteUuidSlice.bytes?.deallocate()
            for appIceCandidate in appIceCandidates {
                appIceCandidate.bytes?.deallocate()
            }
        }

        try appIceCandidates.withUnsafeBufferPointer { appIceCandidatesBytes in
            var appIceCandidateArray = AppIceCandidateArray(
                candidates: appIceCandidatesBytes.baseAddress,
                count: candidates.count
            )
            let retPtr = ringrtcReceivedIceCandidates(ringRtcCallManager, callId, remoteUuidSlice, sourceDevice, &appIceCandidateArray)
            if retPtr == nil {
                throw CallManagerError.apiFailed(description: "ringrtcReceivedIceCandidates() function failure")
            }
        }
    }

    @MainActor
    public func receivedHangup(remoteUuid: UUID, sourceDevice: UInt32, callId: UInt64, hangupType: HangupType, deviceId: UInt32) throws {
        Logger.debug("receivedHangup")

        let remoteUuidSlice = allocatedAppByteSliceFromData(maybe_data: remoteUuid.data)

        defer { remoteUuidSlice.bytes?.deallocate() }

        let retPtr = ringrtcReceivedHangup(ringRtcCallManager, callId, remoteUuidSlice, sourceDevice, hangupType.rawValue, deviceId)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "receivedHangup() function failure")
        }
    }

    @MainActor
    public func receivedBusy(remoteUuid: UUID, sourceDevice: UInt32, callId: UInt64) throws {
        Logger.debug("receivedBusy")

        let remoteUuidSlice = allocatedAppByteSliceFromData(maybe_data: remoteUuid.data)

        defer { remoteUuidSlice.bytes?.deallocate() }

        let retPtr = ringrtcReceivedBusy(ringRtcCallManager, callId, remoteUuidSlice, sourceDevice)
        if retPtr == nil {
            throw CallManagerError.apiFailed(description: "receivedBusy() function failure")
        }
    }

    @MainActor
    public func receivedCallMessage(senderUuid: UUID, senderDeviceId: UInt32, localDeviceId: UInt32, message: Data, messageAgeSec: UInt64) {
        Logger.debug("receivedCallMessage")

        let senderUuidSlice = allocatedAppByteSliceFromData(maybe_data: senderUuid.data)
        let messageSlice = allocatedAppByteSliceFromData(maybe_data: message)

        // Make sure to release the allocated memory when the function exists,
        // to ensure that the pointers are still valid when used in the RingRTC
        // API function.
        defer {
             senderUuidSlice.bytes?.deallocate()
             messageSlice.bytes?.deallocate()
        }

        ringrtcReceivedCallMessage(ringRtcCallManager, senderUuidSlice, senderDeviceId, localDeviceId, messageSlice, messageAgeSec)
    }

    // MARK: - Debugging

    // Log a unique "marker" message. Can be used to expose a button to users to indicate
    // when in the call they are experiencing a problem.
    @MainActor
    public func logBookmarkMessage() {
        ringrtcLogBookmarkMessage()
    }

    // MARK: - Group Call

    @MainActor
    public func createGroupCall(groupId: Data, sfuUrl: String, hkdfExtraInfo: Data, audioLevelsIntervalMillis: UInt64?, dredDuration: UInt8 = 0, svcConfig: SvcConfig? = nil, videoCaptureController: VideoCaptureController) -> GroupCall? {
        Logger.debug("createGroupCall")

        guard let factory = self.factory else {
            failDebug("No factory found for GroupCall")
            return nil
        }

        let groupCall = GroupCall(ringRtcCallManager: ringRtcCallManager, factory: factory, groupCallByClientId: self.groupCallByClientId, groupId: groupId, sfuUrl: sfuUrl, hkdfExtraInfo: hkdfExtraInfo, audioLevelsIntervalMillis: audioLevelsIntervalMillis, dredDuration: dredDuration, svcConfig: svcConfig, videoCaptureController: videoCaptureController)
        return groupCall
    }

    @MainActor
    public func createCallLinkCall(sfuUrl: String, endorsementPublicKey: Data, authCredentialPresentation: [UInt8], linkRootKey: CallLinkRootKey, adminPasskey: Data?, hkdfExtraInfo: Data, audioLevelsIntervalMillis: UInt64?, dredDuration: UInt8 = 0, svcConfig: SvcConfig? = nil, videoCaptureController: VideoCaptureController) -> GroupCall? {
        Logger.debug("createCallLinkCall")

        guard let factory = self.factory else {
            failDebug("No factory found for GroupCall")
            return nil
        }

        let groupCall = GroupCall(ringRtcCallManager: ringRtcCallManager, factory: factory, groupCallByClientId: self.groupCallByClientId, sfuUrl: sfuUrl, endorsementPublicKey: endorsementPublicKey, authCredentialPresentation: authCredentialPresentation, linkRootKey: linkRootKey, adminPasskey: adminPasskey, hkdfExtraInfo: hkdfExtraInfo, audioLevelsIntervalMillis: audioLevelsIntervalMillis, dredDuration: dredDuration, svcConfig: svcConfig, videoCaptureController: videoCaptureController)
        return groupCall
    }

    // MARK: - Event Observers

    func onStartCall(remote: UnsafeRawPointer, callId: UInt64, isOutgoing: Bool, callMediaType: CallMediaType) {
        Logger.debug("onStartCall")

        Task { @MainActor in
            Logger.debug("onStartCall - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, shouldStartCall: callReference, callId: callId, isOutgoing: isOutgoing, callMediaType: callMediaType)
        }
    }
    
    func onCallEnded(remote: UnsafeRawPointer, callId: UInt64, reason: CallEndReason, summary: CallSummary) {
        Logger.debug("onCallEnded")
        
        Task { @MainActor in
            Logger.debug("onCallEnded - main.async")
            
            guard let delegate = self.delegate else { return }
            
            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, onCallEnded: callReference, callId: callId, reason: reason, summary: summary)
        }
    }

    func onEvent(remote: UnsafeRawPointer, event: CallManagerEvent) {
        Logger.debug("onEvent")

        Task { @MainActor in
            Logger.debug("onEvent - main.async")

            guard let delegate = self.delegate else { return }

            if event == .connectedRemote {
                // Make sure the status gets sent.
                self.setLocalAudioEnabled(enabled: self.isAudioEnabled)
            }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, onEvent: callReference, event: event)
        }
    }

    func onNetworkRouteChangedFor(remote: UnsafeRawPointer, networkRoute: NetworkRoute) {
        Logger.debug("onNetworkRouteChanged")

        Task { @MainActor in
            Logger.debug("onNetworkRouteChanged - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, onNetworkRouteChangedFor: callReference, networkRoute: networkRoute)
        }
    }

    func onAudioLevelsFor(remote: UnsafeRawPointer, capturedLevel: UInt16, receivedLevel: UInt16) {
        // The frequency of audio level updates is too high for the main thread, so
        // invoke the delegate function synchronously.

        guard let delegate = self.delegate else { return }

        let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
        delegate.callManager(self, onAudioLevelsFor: callReference, capturedLevel: capturedLevel, receivedLevel: receivedLevel)
    }

    func onLowBandwidthForVideoFor(remote: UnsafeRawPointer, recovered: Bool) {
        Logger.debug("onLowBandwidthForVideo")

        Task { @MainActor in
            Logger.debug("onLowBandwidthForVideo - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, onLowBandwidthForVideoFor: callReference, recovered: recovered)
        }
    }

    // MARK: - Signaling Observers

    func onSendOffer(callId: UInt64, remote: UnsafeRawPointer, destinationDeviceId: UInt32?, opaque: Data, callMediaType: CallMediaType) {
        Logger.debug("onSendOffer")

        Task { @MainActor in
            Logger.debug("onSendOffer - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, shouldSendOffer: callId, call: callReference, destinationDeviceId: destinationDeviceId, opaque: opaque, callMediaType: callMediaType)
        }
    }

    func onSendAnswer(callId: UInt64, remote: UnsafeRawPointer, destinationDeviceId: UInt32?, opaque: Data) {
        Logger.debug("onSendAnswer")

        Task { @MainActor in
            Logger.debug("onSendAnswer - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, shouldSendAnswer: callId, call: callReference, destinationDeviceId: destinationDeviceId, opaque: opaque)
        }
    }

    func onSendIceCandidates(callId: UInt64, remote: UnsafeRawPointer, destinationDeviceId: UInt32?, candidates: [Data]) {
        Logger.debug("onSendIceCandidates")

        Task { @MainActor in
            Logger.debug("onSendIceCandidates - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, shouldSendIceCandidates: callId, call: callReference, destinationDeviceId: destinationDeviceId, candidates: candidates)
        }
    }

    func onSendHangup(callId: UInt64, remote: UnsafeRawPointer, destinationDeviceId: UInt32?, hangupType: HangupType, deviceId: UInt32) {
        Logger.debug("onSendHangup")

        Task { @MainActor in
            Logger.debug("onSendHangup - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, shouldSendHangup: callId, call: callReference, destinationDeviceId: destinationDeviceId, hangupType: hangupType, deviceId: deviceId)
        }
    }

    func onSendBusy(callId: UInt64, remote: UnsafeRawPointer, destinationDeviceId: UInt32?) {
        Logger.debug("onSendBusy")

        Task { @MainActor in
            Logger.debug("onSendBusy - main.async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, shouldSendBusy: callId, call: callReference, destinationDeviceId: destinationDeviceId)
        }
    }

    func sendCallMessage(recipientUuid: UUID, message: Data, urgency: CallMessageUrgency) {
        Logger.debug("sendCallMessage")

        Task { @MainActor in
            Logger.debug("sendCallMessage - main.async")

            guard let delegate = self.delegate else { return }

            delegate.callManager(self, shouldSendCallMessage: recipientUuid, message: message, urgency: urgency)
        }
    }

    func sendCallMessageToGroup(groupId: Data, message: Data, urgency: CallMessageUrgency, overrideRecipients: [UUID]) {
        Logger.debug("sendCallMessageToGroup")

        Task { @MainActor in
            Logger.debug("sendCallMessageToGroup - main.async")

            guard let delegate = self.delegate else { return }

            delegate.callManager(self, shouldSendCallMessageToGroup: groupId, message: message, urgency: urgency, overrideRecipients: overrideRecipients)
        }
    }

    func sendCallMessageToAdhocGroup(message: Data, urgency: CallMessageUrgency, expiration: Date, recipientsToEndorsements: [UUID: Data]) {
        Logger.debug("sendCallMessageToAdhocGroup")

        Task { @MainActor in
            Logger.debug("sendCallMessageToAdhocGroup - main.async")

            guard let delegate = self.delegate else { return }

            delegate.callManager(self, shouldSendCallMessageToAdhocGroup: message, urgency: urgency, expiration: expiration, recipientsToEndorsements: recipientsToEndorsements)
        }
    }

    func groupCallRingUpdate(groupId: Data, ringId: Int64, sender: UUID, update: RingUpdate) {
        Logger.debug("onSendHttpRequest")

        Task { @MainActor in
            Logger.debug("onSendHttpRequest - main.async")

            self.delegate?.callManager(self, didUpdateRingForGroup: groupId, ringId: ringId, sender: sender, update: update)
        }
    }

    // MARK: - Utility Observers

    func onConnectMedia(remote: UnsafeRawPointer, appCallContext: CallContext, nativeStream: UnsafeMutableRawPointer) {
        Logger.debug("onConnectMedia")

        let stream = self.factory!.mediaStream(fromNativeStream: nativeStream)

        guard stream.videoTracks.count > 0 else {
            failDebug("Missing video stream")
            return
        }

        // Make sure we retain the media stream
        appCallContext.remoteMediaStream = stream

        Task { @MainActor in
            Logger.debug("onConnectMedia - main async")

            guard let delegate = self.delegate else { return }

            let callReference: CallType = Unmanaged.fromOpaque(remote).takeUnretainedValue()
            delegate.callManager(self, onAddRemoteVideoTrack: callReference, track: stream.videoTracks[0])
        }
    }

    func onCallConcluded(remote: UnsafeRawPointer) {
        Logger.debug("onCallConcluded")

        Task { @MainActor in
            Logger.debug("onCallConcluded - main.async")

            let unmanagedRemote = Unmanaged<CallType>.fromOpaque(remote)

            defer {
                // rust lib has signaled that it's done with the call reference
                unmanagedRemote.release()
            }

            let callReference = unmanagedRemote.takeUnretainedValue()

            guard let delegate = self.delegate else { return }

            delegate.callManager(self, onCallConcluded: callReference)
        }
    }

    // MARK: - Group Call Observers

    func requestMembershipProof(clientId: UInt32) {
        Logger.debug("requestMembershipProof")

        Task { @MainActor in
            Logger.debug("requestMembershipProof - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.requestMembershipProof()
        }
    }

    func requestGroupMembers(clientId: UInt32) {
        Logger.debug("requestGroupMembers")

        Task { @MainActor in
            Logger.debug("requestGroupMembers - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.requestGroupMembers()
        }
    }

    func handleConnectionStateChanged(clientId: UInt32, connectionState: ConnectionState) {
        Logger.debug("handleConnectionStateChanged")

        Task { @MainActor in
            Logger.debug("handleConnectionStateChanged - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleConnectionStateChanged(connectionState: connectionState)
        }
    }

    func handleNetworkRouteChanged(clientId: UInt32, networkRoute: NetworkRoute) {
        Logger.debug("handleNetworkRouteChanged")

        Task { @MainActor in
            Logger.debug("handleNetworkRouteChanged - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleNetworkRouteChanged(networkRoute: networkRoute)
        }
    }

    func handleAudioLevels(clientId: UInt32, capturedLevel: UInt16, receivedLevels: [ReceivedAudioLevel]) {
        Task { @MainActor in
           guard let groupCall = self.groupCallByClientId[clientId] else {
               return
           }
        
           groupCall.handleAudioLevels(capturedLevel: capturedLevel, receivedLevels: receivedLevels)
        }
    }

    func handleLowBandwidthForVideo(clientId: UInt32, recovered: Bool) {
        Logger.debug("handleLowBandwidthForVideo")

        Task { @MainActor in
            Logger.debug("handleLowBandwidthForVideo - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleLowBandwidthForVideo(recovered: recovered)
        }
    }

    func handleReactions(clientId: UInt32, reactions: [Reaction]) {
        Logger.debug("handleReactions")

        Task { @MainActor in
            Logger.debug("handleReactions - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleReactions(reactions: reactions)
        }
    }

    func handleRaisedHands(clientId: UInt32, raisedHands: [UInt32]) {
        Logger.debug("handleRaisedHands")

        Task { @MainActor in
            Logger.debug("handleRaisedHands - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleRaisedHands(raisedHands: raisedHands)
        }
    }

    func handleJoinStateChanged(clientId: UInt32, joinState: JoinState, demuxId: UInt32?) {
        Logger.debug("handleJoinStateChanged")

        Task { @MainActor in
            Logger.debug("handleJoinStateChanged - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleJoinStateChanged(joinState: joinState, demuxId: demuxId)
        }
    }

    func handleRemoteDevicesChanged(clientId: UInt32, remoteDeviceStates: [RemoteDeviceState]) {
        Logger.debug("handleRemoteDevicesChanged")

        Task { @MainActor in
            Logger.debug("handleRemoteDevicesChanged - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleRemoteDevicesChanged(remoteDeviceStates: remoteDeviceStates)
        }
    }

    func handleIncomingVideoTrack(clientId: UInt32, remoteDemuxId: UInt32, nativeVideoTrackBorrowedRc: UnsafeMutableRawPointer?) {
        Logger.debug("handleIncomingVideoTrack")

        guard let factory = self.factory else {
            failDebug("factory was unexpectedly nil")
            return
        }

        guard let nativeVideoTrackBorrowedRc = nativeVideoTrackBorrowedRc else {
            failDebug("videoTrack was unexpectedly nil")
            return
        }

        // This takes a borrowed RC.
        let videoTrack = factory.videoTrack(fromNativeTrack: nativeVideoTrackBorrowedRc)

        Task { @MainActor in
            Logger.debug("handleIncomingVideoTrack - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleIncomingVideoTrack(remoteDemuxId: remoteDemuxId, videoTrack: videoTrack)
        }
    }

    func handlePeekChanged(clientId: UInt32, peekInfo: PeekInfo) {
        Logger.debug("handlePeekChanged")

        Task { @MainActor in
            Logger.debug("handlePeekChanged - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handlePeekChanged(peekInfo: peekInfo)
        }
    }

    func handleEnded(clientId: UInt32, reason: CallEndReason, summary: CallSummary) {
        Logger.debug("handleEnded")

        Task { @MainActor in
            Logger.debug("handleEnded - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleEnded(reason: reason, summary: summary)
        }
    }

    func handleSpeakingNotification(clientId: UInt32, event: SpeechEvent) {
        Logger.debug("handleSpeakingNotification")

        Task { @MainActor in
            Logger.debug("handleSpeakingNotification - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleSpeakingNotification(event: event)
        }
    }

    func handleRemoteMuteRequest(clientId: UInt32, muteSource: UInt32) {
        Logger.debug("handleRemoteMuteRequest")

        Task { @MainActor in
            Logger.debug( "handleRemoteMuteRequest - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleRemoteMuteRequest(muteSource: muteSource)
        }
    }

    func handleObservedRemoteMute(clientId: UInt32, muteSource: UInt32, muteTarget: UInt32) {
        Logger.debug("handleObservedRemoteMute")

        Task { @MainActor in
            Logger.debug("handleObservedRemoteMute - main.async")

            guard let groupCall = self.groupCallByClientId[clientId] else {
                return
            }

            groupCall.handleObservedRemoteMute(muteSource: muteSource, muteTarget: muteTarget)
        }
    }
}

@available(iOSApplicationExtension, unavailable)
func allocatedAppByteSliceFromArray(maybe_bytes: [UInt8]?) -> AppByteSlice {
    guard let bytes = maybe_bytes else {
        return AppByteSlice(bytes: nil, len: 0)
    }
    let ptr = UnsafeMutablePointer<UInt8>.allocate(capacity: bytes.count)
    ptr.initialize(from: bytes, count: bytes.count)
    return AppByteSlice(bytes: ptr, len: bytes.count)
}

@available(iOSApplicationExtension, unavailable)
func allocatedAppByteSliceFromString(maybe_string: String?) -> AppByteSlice {
    guard let string = maybe_string else {
        return allocatedAppByteSliceFromArray(maybe_bytes: nil)
    }
    return allocatedAppByteSliceFromArray(maybe_bytes: Array(string.utf8))
}

@available(iOSApplicationExtension, unavailable)
func allocatedAppByteSliceFromData(maybe_data: Data?) -> AppByteSlice {
    guard let data = maybe_data else {
        return allocatedAppByteSliceFromArray(maybe_bytes: nil)
    }
    return allocatedAppByteSliceFromArray(maybe_bytes: Array(data))
}

@available(iOSApplicationExtension, unavailable)
fileprivate func makeAppIceServerArray(_ iceServers: [RTCIceServer]) -> AppIceServerArray {
    let iceServerCount = iceServers.count
    let serverArray = UnsafeMutablePointer<AppIceServer>.allocate(capacity: iceServers.count)
    for i in 0..<iceServerCount {
        serverArray[i].username = allocatedAppByteSliceFromString(maybe_string: iceServers[i].username)
        serverArray[i].password = allocatedAppByteSliceFromString(maybe_string: iceServers[i].credential)
        serverArray[i].hostname = allocatedAppByteSliceFromString(maybe_string: iceServers[i].hostname)
        let urlStringCount = iceServers[i].urlStrings.count
        if urlStringCount > 0 {
            let urls = iceServers[i].urlStrings
            let urlArray = UnsafeMutablePointer<AppByteSlice>.allocate(capacity: urlStringCount)
            for j in 0..<urlStringCount {
                urlArray[j] = allocatedAppByteSliceFromString(maybe_string: urls[j])
            }
            serverArray[i].urls = AppByteSliceArray(slices: urlArray, count: urlStringCount)
        } else {
            serverArray[i].urls = AppByteSliceArray(slices: nil, count: 0)
        }
    }
    return AppIceServerArray(iceServers: serverArray, count: iceServerCount)
}

@available(iOSApplicationExtension, unavailable)
fileprivate func destroyAppIceServerArray(_ appIceServers: AppIceServerArray) {
    guard let iceServers = appIceServers.iceServers else {
        return
    }

    for i in 0..<appIceServers.count {
        let iceServer = iceServers[i]
        if iceServer.username.bytes != nil {
            iceServer.username.bytes.deallocate()
        }
        if iceServer.password.bytes != nil {
            iceServer.password.bytes.deallocate()
        }
        if iceServer.hostname.bytes != nil {
            iceServer.hostname.bytes.deallocate()
        }
        if let slices = iceServer.urls.slices {
            for j in 0..<iceServer.urls.count {
                let url = slices[j]
                if url.bytes != nil {
                    url.bytes.deallocate()
                }
            }
            slices.deallocate()
        }
    }

    iceServers.deallocate()
}
