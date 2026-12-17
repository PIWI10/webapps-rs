<h1 align="center">webapps-rs</h1>

<p align="center"><b>Tes sites de tous les jours dans de vraies fenêtres natives, sans un Chromium par appli.</b></p>

[English](README.md) · **Français**

webapps-rs transforme des sites web en applications Linux natives : une fenêtre WebKitGTK
légère par site, écrite en Rust, à la place d'une arborescence de processus
`chromium --app=URL` par site. Chaque app a sa fenêtre, son profil, une instance unique qui se
pilote en ligne de commande, et la session que tu as déjà dans ton navigateur.

Le projet livre des apps prêtes à l'emploi (GitHub, Reddit, Audible, FT, Best GitHub Repos, un
Dolibarr avec thème) et `webapp-rs`, qui fait une app de n'importe quelle adresse en une
commande.

## Démarrage rapide

```sh
git clone https://github.com/PIWI10/webapps-rs && cd webapps-rs
./install.sh                              # compile, installe dans ~/.local, sans root
webapp-rs add https://excalidraw.com      # n'importe quel site devient une app
```

```
config     ~/.config/webapps-rs/apps/excalidraw.json
icône      ~/.local/share/webapps-rs/icons/excalidraw.png
lanceur    ~/.local/share/applications/webapp-rs-excalidraw.desktop

App « Excalidraw » prête  →  excalidraw-rs
```

L'app est dans ton lanceur, avec l'icône du site. Depuis un terminal : `excalidraw-rs`,
`excalidraw-rs toggle`, `excalidraw-rs quit`.

![Excalidraw ajouté avec webapp-rs add](docs/screenshots/webapp-excalidraw.png)

## Apps livrées

| App | Commande | Site | En plus |
|---|---|---|---|
| GitHub | `github-rs` | github.com | recherche de dépôts |
| Reddit | `reddit-rs` | reddit.com | recherche |
| Audible | `audible-rs` | audible.fr, audible.com | thème glass sombre, icône de barre système (la lecture continue fenêtre fermée) |
| FT | `ft-rs` | ft.com | recherche |
| Best GitHub Repos | `bestgh-rs` | bestgithubrepositories.com | recherche |
| Dolibarr | `dolibarr-rs` | ton propre Dolibarr | thème glass sombre, barre de commande (Ctrl+K) |
| tout le reste | `webapp-rs` | n'importe quelle adresse | voir plus bas |

## Captures

| Dolibarr, thème glass (données de la démo publique) | Une liste dans le même thème |
|---|---|
| ![Tableau de bord Dolibarr](docs/screenshots/dolibarr.png) | ![Tiers Dolibarr](docs/screenshots/dolibarr-list.png) |

| Audible, thème glass | Best GitHub Repos |
|---|---|
| ![Audible](docs/screenshots/audible.png) | ![Best GitHub Repos](docs/screenshots/bestgh.png) |

## N'importe quel site en app

`webapp-rs` ne demande ni Rust ni recompilation : une app est un petit fichier JSON.

```sh
webapp-rs add https://excalidraw.com                    # nom, identifiant et icône viennent du site
webapp-rs add http://192.168.1.20:8123 --name "Maison"  # un service de ton réseau local
webapp-rs add https://music.example.com --tray          # continue de jouer fenêtre fermée
webapp-rs list
webapp-rs run maison                                    # ou simplement : maison-rs
webapp-rs remove maison --purge                         # --purge supprime aussi son profil
```

| Option de `add` | Effet |
|---|---|
| `--name NOM`, `--id ID` | nom affiché et identifiant (par défaut : tirés du domaine) |
| `--host DOMAINE` | un autre domaine gardé dans la fenêtre (répétable), par exemple un fournisseur de connexion |
| `--search URL` | l'adresse de recherche du site, avec `{q}` à la place de la requête |
| `--theme NOM` | un thème intégré (`webapp-rs themes` ; aujourd'hui : `dolibarr`) |
| `--tray` | icône de barre système ; fermer la fenêtre la masque |
| `--size LxH`, `--user-agent UA`, `--icon FICHIER` | taille de fenêtre, agent utilisateur, ta propre icône |
| `--no-launcher`, `--force` | pas de lanceur de bureau ; remplacer une app du même identifiant |

La config est dans `~/.config/webapps-rs/apps/<id>.json` et se modifie à la main :

```json
{
  "name": "Maison",
  "url": "http://192.168.1.20:8123/",
  "hosts": ["192.168.1.20"],
  "tray": true,
  "width": 1200.0,
  "height": 850.0
}
```

## Dolibarr, avec thème

`dolibarr-rs` affiche n'importe quelle instance Dolibarr (testé sur les versions 23 et 24,
thème eldy) dans un thème glass sombre et neutre : rail de modules, panneau contextuel,
cartes, barre de commande avec recherche globale (Ctrl+K), filtres de liste repliables,
actions des fiches sous le bandeau, aperçu PDF qui remplit sa fenêtre. Rien n'est retiré de
Dolibarr, et l'impression garde le thème d'origine. Les textes ajoutés par le thème suivent la
langue de ton interface Dolibarr (français ou anglais).

```sh
dolibarr-rs set-url https://erp.example.com   # une fois
dolibarr-rs                                   # puis le lanceur
```

Plusieurs instances ? Ajoute les autres avec
`webapp-rs add https://autre.example.com --theme dolibarr`.

Limite connue : WebKit ne garde pas le cookie de session de Dolibarr d'un lancement à l'autre,
il faut donc se reconnecter à chaque démarrage de l'app.

## Ce que chaque app apporte

- **Sa fenêtre et son profil** : `~/.local/share/webapps-rs/<id>/`. La taille de la fenêtre et
  le zoom sont retenus dans `~/.config/webapps-rs/<id>.json`.
- **Ta session de navigateur, reprise une fois** : au premier lancement, les cookies des
  domaines de l'app sont lus dans Chromium, Google Chrome ou Brave et copiés dans l'app : tu es
  déjà connecté. `<app> import-session [chromium|chrome|brave]` recommence à la demande.
- **Une instance unique qui se pilote** : un second lancement ramène la fenêtre ; chaque app
  répond en ligne de commande et sur D-Bus (ci-dessous).
- **Des liens qui vont au bon endroit** : un clic vers un autre site ouvre ton navigateur, ou
  l'app sœur quand ce site a la sienne (un lien GitHub cliqué dans Reddit ouvre `github-rs`).
  Les redirections, les cadres intégrés et les pages de connexion restent dans l'app.
- **Notifications natives** : les notifications web deviennent des notifications de bureau ;
  un clic dessus ramène la fenêtre.
- **Le confort d'un navigateur** : téléchargements dans ton dossier de téléchargements, zoom
  avec Ctrl + / - / 0, précédent et suivant avec Alt+← / Alt+→ ou les boutons latéraux de la
  souris, rechargement avec Ctrl+R ou F5.
- **L'icône du site**, récupérée une fois sur le site (balises link, manifeste web) et gardée
  en cache. Le projet ne livre aucun logo tiers ; hors ligne, une icône neutre sert jusqu'au
  lancement suivant.
- **En français ou en anglais** (ligne de commande et menus), selon ta locale.

## Ligne de commande et D-Bus

```
github-rs [--hidden] [URL]              lance, ou ramène l'instance lancée
github-rs show | hide | toggle | quit | reload
github-rs open URL|/chemin              navigue
github-rs search TEXTE                  recherche du site
github-rs url                           adresse de la page en cours
github-rs import-session [chromium|chrome|brave]
github-rs icon [--refresh | FICHIER]    chemin de l'icône ; la rafraîchir ou mettre la tienne
```

Les mêmes commandes valent pour toutes les apps (`webapp-rs run ID …` ou `ID-rs …` pour celles
que tu as ajoutées). `toggle` est pratique sur un raccourci clavier. Chaque instance possède
le nom D-Bus `fr.piwi.webapps.<Nom>`, avec l'interface `fr.piwi.WebApp` sur `/fr/piwi/WebApp`.

## Personnaliser un site

- `~/.config/webapps-rs/<id>.css` : ta feuille de style pour le site, appliquée par-dessus le
  thème intégré de l'app s'il y en a un. Elle est prise en compte dès l'enregistrement, sans
  relancer l'app.
- `~/.config/webapps-rs/<id>.js` : ton script, exécuté au début de chaque page du site. Il est
  lu au lancement de l'app.

## Appels : micro, caméra, partage d'écran (expérimental)

`--media` autorise un site à utiliser le micro, la caméra et le partage d'écran, et active WebRTC pour
cette app seulement (`"media": true` dans son fichier JSON). Les appels demandent en plus un WebKitGTK
compilé **avec WebRTC** :

- WebKitGTK 2.54 et avant (ce que livrent les distributions aujourd'hui) n'a pas WebRTC du tout, ou le
  fait passer par GStreamer, qui n'a pas de *transformations de trames*. Discord chiffre tous ses appels
  (DAVE) par ces transformations (`RTCRtpScriptTransform`) : son vocal ne peut pas y marcher.
- WebKit est passé à **libwebrtc** en juillet 2026. [`scripts/build-webkit-webrtc.sh`](scripts/build-webkit-webrtc.sh)
  compile ce WebKitGTK depuis git et l'installe à part du système (environ 25 minutes sur 10 cœurs).
  `--webkit <dossier>/lib` fait redémarrer une app dessus ; toutes les autres gardent le WebKit du système.
- webapps-rs active alors la fonction `WebRTCEncodedTransform`, livrée coupée par WebKit.

```bash
scripts/build-webkit-webrtc.sh            # → ~/.local/opt/webkitgtk-webrtc
webapp-rs add https://discord.com/app --name Discord --media \
  --webkit ~/.local/opt/webkitgtk-webrtc/lib \
  --user-agent "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.4 Safari/605.1.15" \
  --host discordapp.com --host discordapp.net --host discord.gg
```

L'agent utilisateur Safari compte : avec celui de Chrome, Discord prendrait son chemin propre à Chrome
(`createEncodedStreams`), que WebKit n'a pas. Pour Vencord, poser sa version web (`browser.js`,
`browser.css`) en `~/.config/webapps-rs/discord.js` et `discord.css`.

État (2026-12-17) : dans cette app, sur discord.com, une boucle WebRTC locale fait passer les trames
audio par `RTCRtpScriptTransform` dans les deux sens, comme Chromium ; avec le WebKitGTK 2.54.5 du
système, aucune trame ne passe. Un vrai appel Discord n'a pas encore été essayé.

## Gestionnaire de mots de passe (facultatif)

Quand un programme d'aide est installé, les champs mot de passe reçoivent une petite pastille
clé et Ctrl+Maj+L remplit le formulaire de connexion de la page affichée. Le raccourci est
capté par l'app, pas par la page : un site ne peut pas le déclencher.

Le programme d'aide est n'importe quel programme qui répond à `AIDE fill-url URL` par
`{"username": "…", "password": "…"}` sur sa sortie standard (ou échoue avec un message sur la
sortie d'erreur). Désigne-le avec `WEBAPPS_FILL_HELPER`, ou nomme-le `op-glass` et mets-le
dans ton `PATH`. Sans programme d'aide rien n'est affiché ; `WEBAPPS_FILL_HELPER=none` coupe la
fonction. Le remplissage n'a lieu que sur les pages `https` des domaines de l'app.

## Installation

**Depuis une release** (binaires x86_64 déjà compilés) : télécharge l'archive sur la
[page des releases](https://github.com/PIWI10/webapps-rs/releases), puis

```sh
tar xzf webapps-rs-*-x86_64-linux.tar.gz && cd webapps-rs-*-x86_64-linux
./install.sh
```

Il ne faut que les bibliothèques d'exécution : WebKitGTK 4.1 (`webkit2gtk-4.1` sur Arch,
`libwebkit2gtk-4.1-0` sur Debian et Ubuntu, `webkit2gtk4.1` sur Fedora).

**Depuis les sources** : installe les dépendances de compilation, puis lance `./install.sh`
dans le dépôt cloné.

| Distribution | Dépendances de compilation |
|---|---|
| Arch Linux | `sudo pacman -S --needed webkit2gtk-4.1 gtk3 libsoup3 base-devel rust` |
| Debian, Ubuntu | `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev build-essential pkg-config` et Rust 1.88 ou plus récent ([rustup](https://rustup.rs)) |
| Fedora | `sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel gcc pkgconf-pkg-config cargo` |

`./install.sh` met les binaires dans `~/.local/bin` et un lanceur par app dans
`~/.local/share/applications`. Il ne demande jamais root et ne remplace jamais un lanceur que
tu as déjà pour une app.

```sh
./install.sh webapp github     # seulement certaines apps
./install.sh --no-launchers    # binaires seuls
./install.sh --uninstall       # retire binaires et lanceurs ; réglages et profils sont gardés
PREFIX=~/apps ./install.sh       # binaires dans ~/apps/bin
```

## Compatibilité

- **Linux, x86_64**, Wayland ou X11 (GTK 3). Utilisé tous les jours sous Hyprland (Omarchy) ;
  le test de bout en bout tourne sous sway et sous Xvfb.
- **Distributions** : la compilation et les tests unitaires tournent en CI sur Ubuntu, Arch
  Linux, Fedora et Debian stable, avec exactement les commandes de dépendances ci-dessus.
- **Rien n'exige Omarchy.** Les intégrations sont facultatives et détectées à l'exécution :
  l'icône de barre système demande un hôte StatusNotifierItem (Waybar, KDE, GNOME avec
  l'extension AppIndicator), les notifications un démon de notifications, la reprise de
  session `secret-tool`.
- **Reprise de session** : lit le profil par défaut de Chromium, Google Chrome ou Brave et
  déchiffre les cookies avec la clé que ces navigateurs gardent dans le trousseau Secret
  Service (GNOME Keyring, KeePassXC…). Chromium est celui utilisé ici tous les jours ; Chrome
  et Brave partagent le même format mais n'ont pas encore été essayés sur un vrai profil.
  KWallet et Firefox ne sont pas pris en charge. `WEBAPPS_NO_SESSION_IMPORT=1` coupe la
  reprise automatique.
- **NVIDIA sous Wayland** : `__NV_DISABLE_EXPLICIT_SYNC=1` est posé au démarrage, sinon le
  rendu DMA-BUF de WebKitGTK tombe avec « Error 71 (Protocol error) ».

## Fonctionnement

```
webshell/            la crate socle
  src/lib.rs         fenêtre, profil, instance unique (D-Bus), CLI, liens, notifications, zoom
  src/config.rs      apps décrites par un fichier JSON (webapp-rs, dolibarr-rs)
  src/chromium.rs    reprise des cookies : SQLite, AES-128-CBC, clé PBKDF2 tirée du trousseau
  src/icon.rs        recherche de l'icône du site (balises link, manifeste web), conversion en PNG
  src/registry.rs    apps sœurs : quelle app installée gère quel domaine
  src/desktop.rs     lanceurs de bureau
  src/opfill.rs      programme d'aide du gestionnaire de mots de passe, réponse par FIFO privée
  src/tray.rs        icône de barre système StatusNotifierItem
  src/themes/        thèmes intégrés (dolibarr)
apps/<id>/           une crate mince par app livrée (un AppSpec, CSS/JS éventuels)
apps/webapp/         webapp-rs : add, list, run, remove
tests/e2e.sh         test de bout en bout : vrais binaires, vraie fenêtre, serveur web local
```

La pile : [tao](https://github.com/tauri-apps/tao) et
[wry](https://github.com/tauri-apps/wry) sur WebKitGTK, zbus pour D-Bus, ksni pour la barre
système. Une app livrée tient en vingt lignes : un `AppSpec` (domaines, adresse de recherche,
CSS et JS éventuels) passé à `webshell::run`. Pour en ajouter une, copie `apps/github/`.

Les cookies de session sont lus avec SQLite en mode immuable : le navigateur peut rester
ouvert. Le secret du trousseau n'est demandé que si un cookie des domaines de l'app en a
vraiment besoin, et il ne quitte jamais la mémoire. Les détails sont en tête de
`webshell/src/chromium.rs`.

## Développement

```sh
cargo test --workspace                         # tests unitaires
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release && tests/e2e.sh          # bout en bout, demande un écran (ou xvfb-run -a)
```

Le test de bout en bout lance un serveur web local et de vraies fenêtres dans un dossier
personnel temporaire, sur une session D-Bus privée : il ne touche jamais à tes apps.

- `WEBAPP_DEBUG=1 <app>` active l'inspecteur WebKit et `<app> eval 'return document.title'`.
- `WEBAPP_DEV=1 <app>` lance une instance de développement à côté de l'instance normale (nom
  D-Bus séparé, copie du profil). Dans ce mode `<id>.css` remplace le thème intégré au lieu de
  s'y ajouter : on travaille sur une copie complète d'un thème, rechargée à chaud.

## Vie privée et limites

- Aucune télémétrie, aucun serveur à nous : les apps ne parlent qu'aux sites que tu ouvres. La
  seule requête en plus est celle qui va chercher l'icône d'un site, une fois.
- La reprise de session copie des cookies entre deux de tes programmes, sur ta machine. Elle
  est automatique au premier lancement ; voir Compatibilité pour la couper.
- Ces apps sont des vues web, pas des clients d'une API. Ce qu'un site fait dans un navigateur,
  il le fait ici ; un site qui bloque WebKit ne marchera pas.
- Ce projet n'est affilié à aucun des sites qu'il ouvre. Les noms et logos appartiennent à
  leurs propriétaires ; les icônes sont téléchargées depuis chaque site à l'exécution et ne
  sont pas redistribuées.

## Licence

[MIT](LICENSE).
