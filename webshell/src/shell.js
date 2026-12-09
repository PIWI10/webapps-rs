// Script commun injecté dans chaque web app (cadre principal, au début du
// document) : raccourcis d'un navigateur que la WebView seule n'a pas, et
// canal de réponse pour `<app> eval` (mode debug).
(() => {
  "use strict";
  if (window.__ws) return;
  const post = (m) => {
    try {
      window.ipc.postMessage(JSON.stringify(m));
    } catch (_) {}
  };

  window.__ws = Object.freeze({
    reply(id, ok, value) {
      let v = value === undefined ? null : value;
      try {
        JSON.stringify(v);
      } catch (_) {
        v = String(v);
      }
      post({ t: "reply", id, ok: !!ok, v });
    },
  });

  document.addEventListener(
    "keydown",
    (e) => {
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key;
      let handled = true;
      if (e.altKey && !mod && k === "ArrowLeft") history.back();
      else if (e.altKey && !mod && k === "ArrowRight") history.forward();
      else if (mod && !e.altKey && (k === "=" || k === "+")) post({ t: "zoom", d: 1 });
      else if (mod && !e.altKey && k === "-") post({ t: "zoom", d: -1 });
      else if (mod && !e.altKey && k === "0") post({ t: "zoom", d: 0 });
      else if ((mod && !e.altKey && k.toLowerCase() === "r") || k === "F5") location.reload();
      else handled = false;
      if (handled) {
        e.preventDefault();
        e.stopPropagation();
      }
    },
    true
  );

  // Certains sites (protection anti-robots de zonebourse…) renvoient une page
  // vide au tout premier chargement, puis passent une fois leurs cookies posés :
  // on recharge une fois, au plus toutes les 30 s.
  window.addEventListener("load", () => {
    setTimeout(() => {
      const b = document.body;
      const empty = !b || (b.childElementCount === 0 && !(b.innerText || "").trim());
      if (!empty) return;
      try {
        const key = "__ws_blank_retry";
        if (Date.now() - Number(sessionStorage.getItem(key) || 0) < 30000) return;
        sessionStorage.setItem(key, String(Date.now()));
      } catch (_) {
        return;
      }
      location.reload();
    }, 1200);
  });

  // Gestionnaire de mots de passe : pastille clé dans les champs mot de passe
  // (comme une extension de navigateur) ; clic = remplissage par l'app (même
  // chose que Ctrl+Maj+L). Seuls les identifiants du site affiché sont fournis.
  // Le socle remplace les deux jetons ci-dessous au lancement : la pastille
  // n'existe que si un programme d'aide est installé.
  const FILL = "__WS_FILL__" === "1";
  const FILL_TITLE = "__WS_FILL_TITLE__";
  const addBadges = () => {
    if (!FILL || !document.body) return;
    for (const pw of document.querySelectorAll('input[type="password"]')) {
      if (pw.__wsBadge || !pw.getClientRects().length) continue;
      pw.__wsBadge = true;
      const b = document.createElement("button");
      b.type = "button";
      b.title = FILL_TITLE;
      b.textContent = "\u{1F511}";
      Object.assign(b.style, {
        position: "absolute", zIndex: "2147483647", width: "26px", height: "26px", border: "0",
        borderRadius: "8px", background: "rgba(59,130,246,.92)", color: "#fff", cursor: "pointer",
        fontSize: "13px", lineHeight: "26px", padding: "0", margin: "0", boxShadow: "0 2px 8px rgba(0,0,0,.35)",
      });
      const place = () => {
        const r = pw.getBoundingClientRect();
        b.style.display = r.width && pw.isConnected ? "block" : "none";
        b.style.left = window.scrollX + r.right - 32 + "px";
        b.style.top = window.scrollY + r.top + (r.height - 26) / 2 + "px";
      };
      place();
      document.body.appendChild(b);
      addEventListener("scroll", place, true);
      addEventListener("resize", place);
      setInterval(place, 1000);
      b.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        post({ t: "op-fill" });
      });
    }
  };
  let badgeTimer = 0;
  new MutationObserver(() => {
    clearTimeout(badgeTimer);
    badgeTimer = setTimeout(addBadges, 400);
  }).observe(document.documentElement, { childList: true, subtree: true });
  document.addEventListener("DOMContentLoaded", addBadges);

  // Boutons « précédent / suivant » de la souris
  document.addEventListener(
    "mouseup",
    (e) => {
      if (e.button === 3) {
        history.back();
        e.preventDefault();
      } else if (e.button === 4) {
        history.forward();
        e.preventDefault();
      }
    },
    true
  );
})();
