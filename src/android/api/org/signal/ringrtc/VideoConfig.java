/*
 * Copyright 2026 Signal Messenger, LLC
 * SPDX-License-Identifier: AGPL-3.0-only
 */

package org.signal.ringrtc;

import androidx.annotation.NonNull;

import java.util.Objects;

public class VideoConfig {
  public boolean enableHardwareVp9Encode;
  public boolean enableHardwareVp9Decode;
  public boolean enableSoftwareVp9Encode;
  public boolean enableSoftwareVp9Decode;
  public boolean enableHardwareH265Encode;
  public boolean enableHardwareH265Decode;

  public VideoConfig() {
    this.enableHardwareVp9Encode = false;
    this.enableHardwareVp9Decode = false;
    this.enableSoftwareVp9Encode = false;
    this.enableSoftwareVp9Decode = false;
    this.enableHardwareH265Encode = false;
    this.enableHardwareH265Decode = false;
  }

  public VideoConfig(@NonNull VideoConfig other) {
    this.enableHardwareVp9Encode = other.enableHardwareVp9Encode;
    this.enableHardwareVp9Decode = other.enableHardwareVp9Decode;
    this.enableSoftwareVp9Encode = other.enableSoftwareVp9Encode;
    this.enableSoftwareVp9Decode = other.enableSoftwareVp9Decode;
    this.enableHardwareH265Encode = other.enableHardwareH265Encode;
    this.enableHardwareH265Decode = other.enableHardwareH265Decode;
  }

  boolean isVp9EncodeEnabled() {
    return enableSoftwareVp9Encode || enableHardwareVp9Encode;
  }

  boolean isVp9DecodeEnabled() {
    return enableSoftwareVp9Decode || enableHardwareVp9Decode;
  }

  /**
   * Returns a new VideoConfig with each flag enabled only if it is enabled in both configs.
   */
  @NonNull
  VideoConfig intersect(@NonNull VideoConfig other) {
    VideoConfig result = new VideoConfig();
    result.enableHardwareVp9Encode  = enableHardwareVp9Encode  && other.enableHardwareVp9Encode;
    result.enableHardwareVp9Decode  = enableHardwareVp9Decode  && other.enableHardwareVp9Decode;
    result.enableSoftwareVp9Encode  = enableSoftwareVp9Encode  && other.enableSoftwareVp9Encode;
    result.enableSoftwareVp9Decode  = enableSoftwareVp9Decode  && other.enableSoftwareVp9Decode;
    result.enableHardwareH265Encode = enableHardwareH265Encode && other.enableHardwareH265Encode;
    result.enableHardwareH265Decode = enableHardwareH265Decode && other.enableHardwareH265Decode;
    return result;
  }

  @Override
  public String toString() {
    return "VideoConfig{" +
           "enableHardwareVp9Encode=" + enableHardwareVp9Encode +
           ", enableHardwareVp9Decode=" + enableHardwareVp9Decode +
           ", enableSoftwareVp9Encode=" + enableSoftwareVp9Encode +
           ", enableSoftwareVp9Decode=" + enableSoftwareVp9Decode +
           ", enableHardwareH265Encode=" + enableHardwareH265Encode +
           ", enableHardwareH265Decode=" + enableHardwareH265Decode +
           "}";
  }

  @Override
  public boolean equals(Object o) {
    if (this == o) return true;
    if (o == null || getClass() != o.getClass()) return false;
    VideoConfig that = (VideoConfig) o;
    return enableHardwareVp9Encode == that.enableHardwareVp9Encode &&
           enableHardwareVp9Decode == that.enableHardwareVp9Decode &&
           enableSoftwareVp9Encode == that.enableSoftwareVp9Encode &&
           enableSoftwareVp9Decode == that.enableSoftwareVp9Decode &&
           enableHardwareH265Encode == that.enableHardwareH265Encode &&
           enableHardwareH265Decode == that.enableHardwareH265Decode;
  }

  @Override
  public int hashCode() {
    return Objects.hash(enableHardwareVp9Encode, enableHardwareVp9Decode, enableSoftwareVp9Encode, enableSoftwareVp9Decode, enableHardwareH265Encode, enableHardwareH265Decode);
  }
}
