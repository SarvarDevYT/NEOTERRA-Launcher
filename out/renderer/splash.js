// NeoTerra Launcher — Cinematic Splash Screen & Audio Cue Controller
(function () {
  const SOUND_SRC = "sounds/intro-hit.mp3";
  const HIT_IN_FILE = 2.08;
  const HIT_AT = 1.15;
  const VOLUME = 0.75;

  let audioCtx = null;
  let audioGain = null;
  let audioSource = null;
  let htmlAudio = null;
  let isReady = false;
  let minTimePassed = false;
  let dismissed = false;

  function playWithHtmlAudio(offset) {
    try {
      htmlAudio = new Audio(SOUND_SRC);
      htmlAudio.volume = VOLUME;
      htmlAudio.addEventListener(
        "loadedmetadata",
        () => {
          try {
            if (offset > 0) htmlAudio.currentTime = offset;
          } catch (_) {}
          htmlAudio.play().catch(() => {});
        },
        { once: true }
      );
      htmlAudio.play().catch(() => {});
    } catch (_) {}
  }

  function playAudio() {
    const offset = Math.max(0, HIT_IN_FILE - HIT_AT);
    const AudioContextClass = window.AudioContext || window.webkitAudioContext;
    if (AudioContextClass) {
      try {
        audioCtx = new AudioContextClass();
        fetch(SOUND_SRC)
          .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`HTTP ${r.status}`))))
          .then((buf) => audioCtx.decodeAudioData(buf))
          .then((decoded) => {
            if (dismissed || !audioCtx) return;
            if (audioCtx.state === "suspended") {
              audioCtx.resume().catch(() => {});
            }
            audioSource = audioCtx.createBufferSource();
            audioGain = audioCtx.createGain();
            audioSource.buffer = decoded;
            audioGain.gain.setValueAtTime(VOLUME, audioCtx.currentTime);
            audioSource.connect(audioGain);
            audioGain.connect(audioCtx.destination);
            audioSource.start(0, offset);

            audioSource.onended = () => {
              try {
                if (audioCtx && audioCtx.state !== "closed") {
                  audioCtx.close().catch(() => {});
                }
              } catch (_) {}
            };
          })
          .catch((err) => {
            console.warn("[NeoTerra Splash] AudioContext fallback:", err);
            playWithHtmlAudio(offset);
          });
        return;
      } catch (_) {}
    }
    playWithHtmlAudio(offset);
  }

  function tryDismiss() {
    if (dismissed) return;
    if (isReady && minTimePassed) {
      dismissed = true;
      const splash = document.getElementById("splash-screen");

      // Smooth audio fade-out
      if (audioGain && audioCtx && audioCtx.state !== "closed") {
        try {
          const now = audioCtx.currentTime;
          audioGain.gain.cancelScheduledValues(now);
          audioGain.gain.setValueAtTime(audioGain.gain.value, now);
          audioGain.gain.linearRampToValueAtTime(0, now + 0.35);
          setTimeout(() => {
            try {
              audioSource?.stop();
              audioCtx?.close().catch(() => {});
            } catch (_) {}
          }, 360);
        } catch (_) {}
      } else if (htmlAudio) {
        try {
          let v = htmlAudio.volume;
          const fadeInterval = setInterval(() => {
            v = Math.max(0, v - 0.15);
            htmlAudio.volume = v;
            if (v <= 0) {
              clearInterval(fadeInterval);
              htmlAudio.pause();
            }
          }, 50);
        } catch (_) {}
      }

      if (splash) {
        splash.classList.add("splash-dismiss");
        setTimeout(() => {
          try {
            splash.remove();
          } catch (_) {}
        }, 700);
      }
    }
  }

  // React App mounting hook
  window.__markLauncherReady = function () {
    isReady = true;
    tryDismiss();
  };

  // Allow user to skip intro with Escape, Space, Enter, or Click
  function onUserSkip(e) {
    if (e.type === "keydown") {
      if (e.key !== "Escape" && e.key !== " " && e.key !== "Enter") return;
    }
    isReady = true;
    minTimePassed = true;
    tryDismiss();
  }

  window.addEventListener("keydown", onUserSkip, { passive: false });
  document.addEventListener("DOMContentLoaded", () => {
    const splash = document.getElementById("splash-screen");
    splash?.addEventListener("click", onUserSkip);
  });

  // Start sound immediately
  playAudio();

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
