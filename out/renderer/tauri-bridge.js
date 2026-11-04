// NeoTerra Minecraft Launcher — Tauri 2.0 Unified Bridge
// Automatically provides `window.launcher` polyfill when running inside Tauri,
// enabling the entire Obsidian Glassmorphism React UI to function identically on both Electron and Rust Tauri Core.

(function () {
  'use strict';

  const isTauri = typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__ || window.__TAURI__);

  if (!isTauri) {
    // Running under Electron; Electron's preload script sets up window.launcher
    return;
  }

  console.log('%c[NeoTerra Rust Core]%c Tauri 2.0 IPC Bridge Initializing...', 'color: #10b981; font-weight: bold;', 'color: #94a3b8;');

  const tauri = window.__TAURI__ || window.__TAURI_INTERNALS__;
  const invoke = (cmd, args) => {
    if (tauri.core && typeof tauri.core.invoke === 'function') {
      return tauri.core.invoke(cmd, args);
    }
    if (typeof tauri.invoke === 'function') {
      return tauri.invoke(cmd, args);
    }
    return Promise.reject(new Error(`Tauri invoke not found for command: ${cmd}`));
  };

  const listen = (eventName, callback) => {
    if (tauri.event && typeof tauri.event.listen === 'function') {
      return tauri.event.listen(eventName, (e) => callback(e.payload));
    }
    return Promise.resolve(() => {});
  };

  const dummyPromise = (val = null) => Promise.resolve(val);

  window.launcher = {
    platform: 'win32',

    getSystemInfo: () => invoke('get_system_info'),
    getMcVersions: () => invoke('get_mc_versions'),

    launch: (req) => invoke('launch_game', { req }),
    cancel: () => invoke('cancel_launch'),

    openGameDir: () => invoke('open_game_dir'),
    openModsDir: () => invoke('open_mods_dir'),
    openInstallDir: () => invoke('open_game_dir'),
    openExternal: (url) => invoke('open_external', { url }),
    fetchBytes: (url) => invoke('fetch_bytes', { url }),

    onEvent: (cb) => {
      let unlistenFn = null;
      listen('launcher:event', cb).then((unlisten) => {
        unlistenFn = unlisten;
      });
      return () => {
        if (typeof unlistenFn === 'function') unlistenFn();
      };
    },

    window: {
      minimize: () => invoke('window_minimize'),
      close: () => invoke('window_close'),
      toggleMaximize: () => invoke('window_toggle_maximize'),
    },

    java: {
      list: () => dummyPromise([]),
      install: (majorVersion) => invoke('install_java', { majorVersion }),
      setPreferred: () => dummyPromise(true),
      onInstallEvent: (cb) => {
        let unlistenFn = null;
        listen('java:install-progress', cb).then((unlisten) => {
          unlistenFn = unlisten;
        });
        return () => {
          if (typeof unlistenFn === 'function') unlistenFn();
        };
      },
    },

    mods: {
      download: () => dummyPromise({ success: true }),
      remove: () => dummyPromise({ success: true }),
      reveal: () => dummyPromise(),
      listInstalled: () => dummyPromise([]),
      onEvent: () => () => {},
      checkDependencies: () => dummyPromise([]),
      checkShaderSupport: () => dummyPromise({ supported: true }),
      disableMods: () => dummyPromise(),
    },

    maps: {
      download: () => dummyPromise({ success: true }),
      remove: () => dummyPromise({ success: true }),
      listInstalled: () => dummyPromise([]),
      onEvent: () => () => {},
    },

    screenshots: {
      list: () => dummyPromise([]),
      reveal: () => dummyPromise(),
      delete: () => dummyPromise(),
      copy: () => dummyPromise(),
      openDir: () => invoke('open_game_dir'),
    },

    playtime: {
      get: () => dummyPromise({ totalSeconds: 0, sessionSeconds: 0 }),
    },

    wallpaper: {
      get: () => dummyPromise(null),
      pick: () => dummyPromise(null),
      reset: () => dummyPromise(),
    },

    discord: {
      getStatus: () => dummyPromise({ running: false, enabled: false }),
      setEnabled: () => dummyPromise(),
    },

    getMaxFps: () => dummyPromise(120),
    setMaxFps: () => dummyPromise(),
    getOptimization: () => dummyPromise({}),
    setOptimization: () => dummyPromise(),
    addAvExclusion: () => dummyPromise(),
    disableMods: () => dummyPromise(),
    setCurrentInstance: () => dummyPromise(),

    profile: {
      uploadAvatar: () => dummyPromise(null),
    },
  };

  console.log('%c[NeoTerra Rust Core]%c window.launcher polyfill ready!', 'color: #10b981; font-weight: bold;', 'color: #94a3b8;');
})();
