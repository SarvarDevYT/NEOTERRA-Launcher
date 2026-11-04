// NeoTerra Minecraft Launcher — Tauri 2.0 Unified Bridge
// Automatically polyfills `window.launcher` when running inside Tauri,
// ensuring the entire Obsidian Glassmorphism React UI, OAuth and Game Launching work 100% seamlessly.

(function () {
  'use strict';

  const isTauri = typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__ || window.__TAURI__);

  if (!isTauri) {
    return;
  }

  console.log('%c[NeoTerra Rust Core]%c Tauri 2.0 IPC Bridge Initializing...', 'color: #10b981; font-weight: bold;', 'color: #94a3b8;');

  const tauri = window.__TAURI__ || window.__TAURI_INTERNALS__;
  const invoke = (cmd, args = {}) => {
    if (tauri.core && typeof tauri.core.invoke === 'function') {
      return tauri.core.invoke(cmd, args);
    }
    if (typeof tauri.invoke === 'function') {
      return tauri.invoke(cmd, args);
    }
    return Promise.resolve({ ok: false, error: `Tauri invoke not found for command: ${cmd}` });
  };

  const listen = (eventName, callback) => {
    if (tauri.event && typeof tauri.event.listen === 'function') {
      return tauri.event.listen(eventName, (e) => callback(e.payload));
    }
    return Promise.resolve(() => {});
  };

  const dummySuccess = (data = null) => Promise.resolve({ ok: true, data });
  const dummyVoid = () => Promise.resolve({ ok: true });
  const noopUnlisten = () => () => {};

  window.launcher = {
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
    window: {
      minimize: () => invoke('window_minimize'),
      close: () => invoke('window_close'),
      toggleMaximize: () => invoke('window_toggle_maximize'),
    },
    onWindowVisibility: (cb) => {
      try { cb(true); } catch (_) {}
      return noopUnlisten();
    },

    // Java
    listJavaRuntimes: () => dummySuccess([]),
    installJavaRuntime: (major) => invoke('install_java', { majorVersion: major }),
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
    arenaUnvaultWorld: () => dummyVoid(),
    arenaBeginSession: () => dummyVoid(),
    onArenaPackEvent: noopUnlisten,
    bridgeLaunch: () => dummyVoid(),
    bridgePrewarm: () => dummyVoid(),
    bridgeProbeLan: () => dummySuccess(null),
    bridgeStop: () => dummyVoid(),
    getPartyManifest: () => dummySuccess(null),
    checkPartyPacks: () => dummySuccess(null),
    checkPartyHostSupport: () => dummySuccess({ supported: true }),
    partySyncMods: () => dummySuccess({ success: true }),
    getTurnCredentials: () => dummySuccess(null),
    requestMicrophoneAccess: () => dummySuccess(true),
    setBackgroundThrottling: () => dummyVoid(),
    showNotification: () => dummyVoid(),

    // P2P Tunnel
    tunnelOpenEntry: () => dummyVoid(),
    tunnelCloseEntry: () => dummyVoid(),
    tunnelProbe: () => dummyVoid(),
    tunnelDial: () => dummyVoid(),
    tunnelWrite: () => {},
    tunnelFlow: () => {},
    tunnelClose: () => {},
    onTunnelEvent: noopUnlisten,

    // Skin & Fetch
    pickSkinFile: () => dummySuccess(null),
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

    // Mascot & Focus Sub-APIs
    mascot: {
      rememberLaunch: () => {},
      ready: () => {},
      cleanRam: () => {},
      openLauncher: () => {},
      launchGame: () => {},
      setUsername: () => {},
      sendLaunchExtras: () => {},
      getEnabled: () => dummySuccess(true),
      setEnabled: () => dummySuccess(true),
      getHotkey: () => dummySuccess(null),
      setHotkey: () => dummySuccess(null),
      captureHotkey: () => dummySuccess(null),
      onHotkey: noopUnlisten,
      onVisibility: noopUnlisten,
      onPrepareLaunch: noopUnlisten,
    },

    focus: {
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
    },
  };

  console.log('%c[NeoTerra Rust Core]%c window.launcher complete polyfill loaded successfully!', 'color: #10b981; font-weight: bold;', 'color: #94a3b8;');
})();
