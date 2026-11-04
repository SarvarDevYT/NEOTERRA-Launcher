// NeoTerra Launcher — Cinematic Splash Screen Controller
(function () {
  let isReady = false;
  let minTimePassed = false;
  let dismissed = false;

  function tryDismiss() {
    if (dismissed) return;
    if (isReady && minTimePassed) {
      dismissed = true;
      const splash = document.getElementById("splash-screen");
      if (!splash) return;
      splash.classList.add("splash-dismiss");
      setTimeout(() => {
        try {
          splash.remove();
        } catch (_) {}
      }, 700);
    }
  }

  // React App mounting hook
  window.__markLauncherReady = function () {
    isReady = true;
    tryDismiss();
  };

  // 2.2 seconds minimum display time for cinematic intro
  setTimeout(() => {
    minTimePassed = true;
    tryDismiss();
  }, 2200);

  // Safety fallback if React initialization takes longer
  setTimeout(() => {
    isReady = true;
    minTimePassed = true;
    tryDismiss();
  }, 3800);
})();
