/*
 * Copyright 2026 Signal Messenger, LLC
 * SPDX-License-Identifier: AGPL-3.0-only
 */

package org.signal.ringrtc;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import org.webrtc.EglBase;
import org.webrtc.HardwareVideoEncoderFactory;
import org.webrtc.VideoCodecInfo;
import org.webrtc.VideoEncoder;
import org.webrtc.VideoEncoderFactory;

import java.util.concurrent.atomic.AtomicReference;

/**
 * Hardware encoder factory that applies the current call's {@link VideoConfig} in
 * {@link #createEncoder}. The supported codecs are left unfiltered so they don't
 * depend on the current call, because WebRTC caches them per PeerConnectionFactory.
 */
final class GatedHardwareVideoEncoderFactory implements VideoEncoderFactory {
  @NonNull private final HardwareVideoEncoderFactory       delegate;
  @NonNull private final AtomicReference<VideoConfig>      directCallVideoConfig;

  GatedHardwareVideoEncoderFactory(@NonNull EglBase.Context              eglContext,
                                   @NonNull AtomicReference<VideoConfig> directCallVideoConfig) {
    this.delegate = new HardwareVideoEncoderFactory(eglContext,
                                                    /* enableIntelVp8Encoder= */ true,
                                                    /* enableH264HighProfile= */ true);
    this.directCallVideoConfig = directCallVideoConfig;
  }

  @Override
  @Nullable
  public VideoEncoder createEncoder(@NonNull VideoCodecInfo info) {
    VideoConfig config = directCallVideoConfig.get();
    if (Util.isVp9(info) && !config.enableHardwareVp9Encode) {
      return null;
    }
    if (Util.isH265(info) && !config.enableHardwareH265Encode) {
      return null;
    }
    return delegate.createEncoder(info);
  }

  @Override
  @NonNull
  public VideoCodecInfo[] getSupportedCodecs() {
    return delegate.getSupportedCodecs();
  }
}
