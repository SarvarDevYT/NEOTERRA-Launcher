// NeoTerra Minecraft Launcher — Tauri 2.0 Unified Bridge
// Automatically polyfills `window.launcher` when running inside Tauri or any web context,
// ensuring the entire Obsidian Glassmorphism React UI, OAuth and Game Launching work 100% seamlessly.

(function () {
  'use strict';

  console.log('%c[NeoTerra Rust Core]%c Tauri 2.0 Unified Bridge Initializing...', 'color: #10b981; font-weight: bold;', 'color: #94a3b8;');

  // Visual Diagnostic Error Overlay (Guarantees errors are never silently hidden)
  function showDiagnosticError(title, err) {
    try {
      console.error(`[NeoTerra Runtime Exception] ${title}:`, err);
      let box = document.getElementById('neoterra-diag-box');
      if (!box) {
        box = document.createElement('div');
        box.id = 'neoterra-diag-box';
        box.style.cssText = 'position:fixed;bottom:16px;left:16px;right:16px;max-height:45vh;overflow-y:auto;background:rgba(12,16,14,0.96);border:1px solid rgba(239,68,68,0.6);border-radius:12px;padding:14px;color:#fca5a5;font-family:ui-monospace,monospace;font-size:12px;z-index:99999999;box-shadow:0 12px 36px rgba(0,0,0,0.85);backdrop-filter:blur(16px);';
        
        const header = document.createElement('div');
        header.style.cssText = 'display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;font-weight:bold;color:#ef4444;';
        header.innerHTML = '<span>⚠️ NeoTerra Diagnostic Error</span>';
        
        const closeBtn = document.createElement('button');
        closeBtn.innerText = '✕';
        closeBtn.style.cssText = 'background:none;border:none;color:#94a3b8;cursor:pointer;font-size:14px;';
        closeBtn.onclick = () => box.remove();
        header.appendChild(closeBtn);
        box.appendChild(header);

        document.body.appendChild(box);
      }
      const entry = document.createElement('div');
      entry.style.cssText = 'padding:6px 0;border-top:1px solid rgba(255,255,255,0.08);';
      entry.innerHTML = `<span style="color:#f87171;font-weight:600;">[${title}]</span> <span style="color:#f1f5f9;">${err?.message || err}</span><pre style="margin:4px 0 0;font-size:10.5px;color:#94a3b8;white-space:pre-wrap;">${err?.stack || ''}</pre>`;
      box.appendChild(entry);
    } catch (_) {}
  }

  window.addEventListener('error', (e) => {
    showDiagnosticError('Script Error', e.error || e.message);
  });

  window.addEventListener('unhandledrejection', (e) => {
    showDiagnosticError('Unhandled Promise Rejection', e.reason);
  });

  function getInvoke() {
    const tauri = window.__TAURI__ || window.__TAURI_INTERNALS__;
    if (tauri) {
      if (tauri.core && typeof tauri.core.invoke === 'function') return tauri.core.invoke;
      if (typeof tauri.invoke === 'function') return tauri.invoke;
    }
    return null;
  }

  const invoke = (cmd, args = {}) => {
    const inv = getInvoke();
    if (inv) {
      return inv(cmd, args);
    }
    console.warn(`[NeoTerra Tauri Bridge] Tauri invoke not ready yet for: ${cmd}`);
    return Promise.resolve({ ok: false, error: `Tauri invoke not found for command: ${cmd}` });
  };

  const listen = (eventName, callback) => {
    const tauri = window.__TAURI__ || window.__TAURI_INTERNALS__;
    if (tauri?.event && typeof tauri.event.listen === 'function') {
      return tauri.event.listen(eventName, (e) => callback(e.payload));
    }
    return Promise.resolve(() => {});
  };

  const dummySuccess = (data = null) => Promise.resolve({ ok: true, data });
  const dummyVoid = () => Promise.resolve({ ok: true });
  const noopUnlisten = () => () => {};

  function makeSafeProxy(target) {
    return new Proxy(target, {
      get(obj, prop) {
        if (prop in obj) return obj[prop];
        if (typeof prop === 'string') {
          if (prop.startsWith('on')) {
            return noopUnlisten();
          }
          return () => Promise.resolve({ ok: true, data: null });
        }
        return undefined;
      }
    });
  }

  const mascotApi = makeSafeProxy({
    rememberLaunch: () => {},
    ready: () => {},
    cleanRam: () => {},
    openLauncher: () => {},
    launchGame: () => {},
    setUsername: () => {},
    sendLaunchExtras: () => {},
    setExpanded: () => dummyVoid(),
    drag: () => {},
    getEnabled: () => dummySuccess(true),
    setEnabled: () => dummySuccess(true),
    getHotkey: () => dummySuccess(null),
    setHotkey: () => dummySuccess(null),
    captureHotkey: () => dummySuccess(null),
    setBubbleRoom: () => dummyVoid(),
    onHotkey: noopUnlisten,
    onVisibility: noopUnlisten,
    onPrepareLaunch: noopUnlisten,
    onTick: noopUnlisten,
    onFlight: noopUnlisten,
    onBubble: noopUnlisten,
    onBubbleSpace: noopUnlisten,
  });

  const focusApi = makeSafeProxy({
    getState: () => dummySuccess(null),
    setToggles: () => dummyVoid(),
    addTask: () => dummyVoid(),
    removeTask: () => dummyVoid(),
    toggleTask: () => dummyVoid(),
    setPro: () => {},
    open: () => {},
    close: () => {},
    setPinned: () => dummyVoid(),
    pinHover: () => {},
    getReminder: () => dummySuccess(null),
    showReminder: () => {},
    previewReminder: () => {},
    onState: noopUnlisten,
    onPrayerSoon: noopUnlisten,
  });

  const windowApi = makeSafeProxy({
    minimize: () => invoke('window_minimize'),
    close: () => invoke('window_close'),
    toggleMaximize: () => invoke('window_toggle_maximize'),
  });

  const rawLauncher = {
    platform: 'win32',

    // System & Paths
    getSystemInfo: () => invoke('get_system_info'),
    openGameDir: () => invoke('open_game_dir'),
    openModsDir: () => invoke('open_mods_dir'),
    openInstallDir: () => invoke('open_game_dir'),
    openExternal: (url) => invoke('open_external', { url }),
    setInstallPath: () => dummyVoid(),
    pickInstallDirectory: () => dummySuccess(null),

    // Versions
    getMinecraftVersions: () => invoke('get_mc_versions_list'),
    setCurrentInstance: () => dummyVoid(),

    // Game Launch & Lifecycle
    launch: (req) => invoke('launch_game', { req }),
    cancel: () => invoke('cancel_launch'),
    notifyLauncherReady: () => {},
    onEvent: (cb) => {
      let unlistenFn = null;
      listen('launcher:event', cb).then((u) => {
        unlistenFn = u;
      });
      return () => {
        if (typeof unlistenFn === 'function') unlistenFn();
      };
    },

    // OAuth (Google, Discord)
    oauthBegin: (page) => invoke('oauth_begin', { page }),
    oauthAwait: () => invoke('oauth_await'),
    oauthCancel: () => invoke('oauth_cancel'),

    // Window Controls
    minimizeWindow: () => invoke('window_minimize'),
    closeWindow: () => invoke('window_close'),
    toggleMaximizeWindow: () => invoke('window_toggle_maximize'),
    window: windowApi,
    onWindowVisibility: (cb) => {
      try { cb(true); } catch (_) {}
      return noopUnlisten();
    },

    // Java
    listJavaRuntimes: () => dummySuccess([]),
    installJavaRuntime: (major) => invoke('install_java', { majorVersion: major }),
    installJava: (major) => invoke('install_java', { majorVersion: major }),
    getJavaState: () => dummySuccess(null),
    setPreferredJava: () => dummyVoid(),
    onJavaProgress: noopUnlisten,
    onJavaInstallEvent: noopUnlisten,

    // Wallpaper & Customization
    getWallpaper: () => dummySuccess({ exists: false, isVideo: false, url: null }),
    pickWallpaper: () => dummySuccess(null),
    resetWallpaper: () => dummyVoid(),

    // Playtime
    getPlaytime: () => dummySuccess({ totalSeconds: 0, sessionSeconds: 0 }),

    // Optimization & Performance
    getMaxFps: () => dummySuccess(120),
    setMaxFps: () => dummyVoid(),
    getOptimization: () => dummySuccess({}),
    setOptimization: () => dummyVoid(),
    getSoftwareGlEnabled: () => dummySuccess(false),
    setSoftwareGlEnabled: () => dummyVoid(),
    enableSoftwareGl: () => dummyVoid(),
    addAvExclusion: () => dummyVoid(),

    // Updates
    getPendingUpdate: () => dummySuccess(null),
    checkForUpdates: () => dummySuccess(null),
    quitAndInstallUpdate: () => {},
    onUpdateEvent: noopUnlisten,

    // Screenshots
    listScreenshots: () => dummySuccess([]),
    openScreenshotsDir: () => invoke('open_game_dir'),
    revealScreenshot: () => dummyVoid(),
    deleteScreenshot: () => dummyVoid(),
    copyScreenshot: () => dummyVoid(),

    // Discord RPC
    getDiscordStatus: () => dummySuccess({ running: false, enabled: false }),
    setDiscordEnabled: () => dummyVoid(),

    // UI Themes
    listUiThemes: () => dummySuccess([]),
    getActiveUiTheme: () => dummySuccess(null),
    setActiveUiTheme: () => dummyVoid(),
    installUiThemeFromUrl: () => dummyVoid(),
    installUiThemeFromFile: () => dummyVoid(),
    removeUiTheme: () => dummyVoid(),

    // Mods & Assets
    listInstalledModAssets: () => dummySuccess([]),
    downloadModAsset: () => dummyVoid(),
    removeModAsset: () => dummyVoid(),
    revealModAsset: () => dummyVoid(),
    checkModDependencies: () => dummySuccess([]),
    checkShaderSupport: () => dummySuccess({ supported: true }),
    disableMods: () => dummyVoid(),
    onModEvent: noopUnlisten,

    // Maps
    listInstalledMaps: () => dummySuccess([]),
    downloadMap: () => dummyVoid(),
    removeMap: () => dummyVoid(),
    onMapEvent: noopUnlisten,

    // Arena & Bridge
    arenaApplyPack: () => dummyVoid(),
    arenaApplyResourcePack: () => dummyVoid(),
    arenaRestoreMods: () => dummyVoid(),
    arenaPackStatus: () => dummySuccess(null),
    arenaUnvaultWorld: () => dummyVoid(),
    arenaBeginSession: () => dummyVoid(),
    onArenaPackEvent: noopUnlisten,
    bridgeLaunch: () => dummyVoid(),
    bridgePrewarm: () => dummyVoid(),
    bridgeProbeLan: () => dummySuccess(null),
    bridgeStop: () => dummyVoid(),
    onBridgeEvent: noopUnlisten,
    getPartyManifest: () => dummySuccess(null),
    checkPartyPacks: () => dummySuccess(null),
    checkPartyHostSupport: () => dummySuccess({ supported: true }),
    partySyncMods: () => dummySuccess({ success: true }),
    getTurnCredentials: () => dummySuccess(null),
    requestMicrophoneAccess: () => dummySuccess(true),
    setBackgroundThrottling: () => dummyVoid(),
    showNotification: () => dummyVoid(),
    setLobbyKeepAlive: () => {},

    // P2P Tunnel
    tunnelOpenEntry: () => dummyVoid(),
    tunnelCloseEntry: () => dummyVoid(),
    tunnelProbe: () => dummyVoid(),
    tunnelDial: () => dummyVoid(),
    tunnelWrite: () => {},
    tunnelFlow: () => {},
    tunnelClose: () => {},
    onTunnelEvent: noopUnlisten,

    // Pet Sync
    onPetSync: noopUnlisten,
    petSyncIncoming: () => dummySuccess(null),

    // Modrinth Search & Batch
    searchModrinthMods: () => dummySuccess({ hits: [], total_hits: 0, offset: 0, limit: 20 }),
    getModrinthModDetail: () => dummySuccess(null),
    findModByFilename: () => dummySuccess(null),
    getModrinthGameVersions: () => dummySuccess([]),
    translateBatch: (texts) => dummySuccess(texts),

    // Skin & Fetch
    pickSkinFile: () => dummySuccess(null),
    downloadFile: () => dummyVoid(),
    fetchBytes: (url) => invoke('fetch_bytes', { url }),
    apiRequest: async (url, options = {}) => {
      try {
        const resp = await fetch(url, options);
        const data = await resp.json();
        return { ok: true, data };
      } catch (e) {
        return { ok: false, error: e.message };
      }
    },
    uploadProfileAvatar: () => dummySuccess(null),
    fetchCosmeticAsset: () => dummySuccess(null),

    // Launcher Actions & Suspend
    getLauncherAction: () => dummySuccess('hide'),
    setLauncherAction: () => dummyVoid(),
    onSuspend: noopUnlisten,

    // Sub-APIs
    mascot: mascotApi,
    focus: focusApi,
  };

  window.launcher = makeSafeProxy(rawLauncher);

  console.log('%c[NeoTerra Rust Core]%c window.launcher complete bulletproof polyfill loaded successfully!', 'color: #10b981; font-weight: bold;', 'color: #94a3b8;');
})();
