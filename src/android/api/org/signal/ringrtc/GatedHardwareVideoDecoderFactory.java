/*
 * Copyright 2026 Signal Messenger, LLC
 * SPDX-License-Identifier: AGPL-3.0-only
 */

package org.signal.ringrtc;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import org.webrtc.EglBase;
import org.webrtc.HardwareVideoDecoderFactory;
import org.webrtc.VideoCodecInfo;
import org.webrtc.VideoDecoder;
import org.webrtc.VideoDecoderFactory;

import java.util.concurrent.atomic.AtomicReference;

/**
 * Hardware decoder factory that applies the current call's {@link VideoConfig} in
 * {@link #createDecoder}. The supported codecs are left unfiltered so they don't
 * depend on the current call, even though there is no caching in WebRTC.
 */
final class GatedHardwareVideoDecoderFactory implements VideoDecoderFactory {
  @NonNull private final HardwareVideoDecoderFactory  delegate;
  @NonNull private final AtomicReference<VideoConfig> directCallVideoConfig;

  GatedHardwareVideoDecoderFactory(@NonNull EglBase.Context              eglContext,
                                   @NonNull AtomicReference<VideoConfig> directCallVideoConfig) {
    this.delegate = new HardwareVideoDecoderFactory(eglContext);
    this.directCallVideoConfig = directCallVideoConfig;
  }

  @Override
  @Nullable
  public VideoDecoder createDecoder(@NonNull VideoCodecInfo info) {
    VideoConfig config = directCallVideoConfig.get();
    if (Util.isVp9(info) && !config.enableHardwareVp9Decode) {
      return null;
    }
    if (Util.isH265(info) && !config.enableHardwareH265Decode) {
      return null;
    }
    return delegate.createDecoder(info);
  }

  @Override
  @NonNull
  public VideoCodecInfo[] getSupportedCodecs() {
    return delegate.getSupportedCodecs();
  }
}
