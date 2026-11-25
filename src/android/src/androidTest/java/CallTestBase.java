/*
 * Copyright 2023 Signal Messenger, LLC
 * SPDX-License-Identifier: AGPL-3.0-only
 */

import org.signal.ringrtc.AudioConfig;
import org.signal.ringrtc.CallException;
import org.signal.ringrtc.CallManager;
import org.signal.ringrtc.VideoConfig;

import androidx.test.core.app.ApplicationProvider;
import org.junit.After;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;

import static org.mockito.Mockito.mock;

public class CallTestBase {
    static {
        CallManager.initialize(ApplicationProvider.getApplicationContext(), mock(), new HashMap<>());
    }

    private final List<CallManager> callManagers = new ArrayList<>();

    protected CallManager createCallManager(CallManager.Observer observer) throws CallException {
        CallManager callManager =
            CallManager.createCallManager(observer, null, new AudioConfig(), new VideoConfig());
        if (callManager != null) {
            callManagers.add(callManager);
        }
        return callManager;
    }

    @After
    public void closeCallManagers() throws CallException {
        for (CallManager callManager : callManagers) {
            callManager.close();
        }
        callManagers.clear();
    }
}
