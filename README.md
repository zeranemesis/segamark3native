# segamark3native

**Français** · [English](README.en.md)

Tes jeux Master System et Mark III recompilés en code natif x86-64 pour PC Windows, dans un seul lanceur. Écrit en Rust, sans dépendance.

**Aucun jeu n'est inclus**, ni aucun code de Sega : il te faut tes propres copies.

## Démarrer

Télécharger `segamark3native-0.6.0-windows-x64.zip` dans les [Releases](https://github.com/zeranemesis/segamark3native/releases), le décompresser et lancer `segamark3native.exe`.
Il faut Windows 64 bits. Le programme n'est pas signé : Windows ou un antivirus peut demander une confirmation, ou le bloquer.

- Double-clic : le lanceur. Choisir le dossier des jeux (`.sms`, `.zip`, et zip dans un zip) : rien n'est extrait.
- Ou déposer un jeu, un zip ou un dossier sur le programme.
- Joueur 1 : flèches, W et X, Entrée pour PAUSE. Joueur 2 : I J K L, G et H. Tout se change dans le menu, page Commandes.
- Pistolet, molette et boule : la souris, dans les jeux qui s'en servent.
- F1 en jeu : le menu, le même que dans les autres lanceurs : Sauvegardes, Affichage, Fluidité, Son, Commandes, Codes, Succès, Redémarrer, Quitter le jeu. F1 encore : retour au jeu, d'où que l'on soit dans le menu. Échap l'ouvre aussi.
  Dans le lanceur, F1 ouvre les réglages, dossier des jeux compris, et Échap quitte.
- Les menus se font au clavier, à la manette ou à la souris : clic pour choisir, clic droit pour revenir, molette pour défiler.
- F5 / F7 : sauver / charger l'état (6 emplacements avec leur image, à choisir dans le menu).
  F6 : changer de place. F8 : ralenti. F9 : image par image. F12 : photo de l'écran (`%APPDATA%\segamark3native\captures`).
  Tab : accéléré. Retour arrière : remonter le temps.
- Affichage : « Force du lissage » (Léger, Moyen, Fort) pour le filtre lissé ; « Pixels tous identiques » (agrandissement entier, coupé d'origine).
  Fluidité : « Pause hors fenêtre » (activée d'origine) et « Reprendre où j'ai quitté ».
- Tout s'ouvre en plein écran. F11, Alt+Entrée ou le réglage « Plein écran » passent en fenêtre ; un jeu démarre toujours en plein écran.
- Manettes Xbox et autres : gâchettes pour accélérer et remonter le temps, Select + Start pour le menu.
  Les boutons de chaque joueur, le tir automatique et le jeu du stick se choisissent page Commandes.
- Une partie de plus de dix secondes est gardée quand on la quitte : dans le lanceur, REPRENDRE LA PARTIE y revient.
- Une sauvegarde `.sav` ou `.srm` à côté du jeu est reprise la première fois ; elle n'est jamais modifiée.

## Linux

Le même programme : décompresser `segamark3native-linux-x64.tar.gz`, puis lancer `./segamark3native`. Pour le compiler soi-même, `./livraison-linux.sh` (Rust suffit) fait cette archive dans `dist`.
Il faut un PC 64 bits et SDL2, présent sur presque toutes les distributions (Debian et Ubuntu : `sudo apt install libsdl2-2.0-0`).
En plus, selon l'usage : libcurl pour les succès, jaquettes et mods, `bsdtar` pour les mods en 7z ou rar (`libarchive-tools`), libwebp pour certaines images.
Là où ces pages disent `%APPDATA%\segamark3native`, c'est `~/.local/share/segamark3native`.

## Mods

Dans le lanceur, choisir un jeu puis MODS. Un mod peut venir :

- de GameBanana : le lanceur cherche le jeu et montre les mods en images. Entrée ouvre la page du mod : image, auteur, description,
  et la taille de chaque fichier avant de l'installer. Seuls les fichiers que l'antivirus du site a déclarés sains sont proposés ;
- d'ailleurs : poser `Jeu.ips` ou `Jeu - Nom.bps` à côté du jeu, ou n'importe quel nom dans `%APPDATA%\segamark3native\mods\Jeu.sms`.

Patchs IPS, BPS, UPS et xdelta, ou jeu `.sms` complet, seuls ou dans une archive zip, 7z ou rar. Tout est appliqué en mémoire :
le jeu d'origine n'est jamais modifié, et chaque mod a ses propres sauvegardes et états.
Un BPS, un UPS ou un xdelta refuse un jeu d'une autre version ; un IPS ne peut pas le savoir. Non gérés : les xdelta compressés en DJW ou FGK, deux options rares.

### Espace disque

MODS puis ESPACE DISQUE : place prise par les mods, les images et les parties, et place libre du disque.
Les mods de tous les jeux y sont rangés du plus lourd au plus léger, avec leur image et leur description.

- Entrée, ou Suppr dans la liste d'un jeu : supprimer un mod, après une question. C'est définitif.
- VIDER LES IMAGES GARDEES : les jaquettes et badges reviennent d'internet quand ils sont affichés.
- Un mod posé à côté du jeu n'est jamais supprimé par le programme.

Seul dossier écrit : `%APPDATA%\segamark3native` (réglages, sauvegardes, états, codes de triche, mods, images).

## Codes de triche

En jeu : F1, puis Codes. Entrée active ou arrête un code, Suppr l'efface ; sous « Nouveau code », taper le code et son nom puis « Ajouter ce code ».

- Game Genie : `123-456` ou `123-456-789`. Il change le programme du jeu, sans toucher au fichier.
- Action Replay : `00C0-A103`. Il garde une valeur en mémoire, réécrite à chaque image.
- Adresse et valeur : `C0A1:03`, ou `4123?3E:00` pour ne changer que la valeur `3E`.
- Plusieurs codes pour une seule triche : `00C-5DE-5D4+03C-59E-91A`.

Aucun code n'est fourni. Ceux de chaque jeu, et de chaque mod, sont dans `%APPDATA%\segamark3native\triches\Jeu.sms.txt`, un par ligne avec son nom ; `- ` devant un code l'arrête.
Certains codes n'agissent qu'au début d'une partie : « Redémarrer » les prend en compte. Un mauvais code peut bloquer le jeu : il suffit de l'arrêter puis de recommencer.
Un code trouvé pour la Game Gear, ou pour une autre version du jeu, ne fait en général rien.

## Réglages

En français ou en anglais : la langue de Windows choisit au premier lancement, puis la ligne « Langue / Language ».
Par défaut, plus de sprites qui clignotent, et le son FM des consoles japonaises dans les jeux qui en ont un.
Au choix : filtres (xBR, télé plate ou bombée, écran LCD), trames fondues en vraies transparences, bord gauche caché, processeur +50 % ou ×2 contre les ralentissements, 50 ou 60 images par seconde,
images jouées en avance pour réduire le temps de réponse, jeux 3-D sans lunettes ou en rouge et cyan.
« Image calée sur l'écran » règle la cadence sur celle de l'écran, pour des défilements réguliers : écrans de 60, 120, 180 ou 240 Hz,
et de 50, 100 ou 200 Hz pour les jeux européens. Sur les autres, et sans Direct3D 11, une minuterie donne le rythme. Les touches sont lues au dernier moment avant l'affichage quand l'écran donne le rythme.
Avec une carte graphique, c'est elle qui calcule les filtres, et la télé gagne un halo et un masque ; sans elle, la télé reste plate et plus simple.
« Réglages à part pour ce jeu », page Affichage du menu, garde pour lui seul l'image, la console, les touches et la manette.
Le son FM, la cadence et la console changent au prochain départ du jeu.

## Jaquettes

Celles du projet libretro, sur GitHub : pour chaque jeu affiché, le lanceur y demande l'image de son nom, puis la garde en petit
(environ 100 Ko). Sans image, il dessine la cartouche. Le réglage « Jaquettes (Internet) » arrête ces demandes.

## RetroAchievements

Page Succès du menu : nom et mot de passe du compte. Le mot de passe est envoyé une fois au site, jamais écrit ;
le jeton reçu est gardé en clair dans les réglages, et « Se déconnecter » l'efface. Sans compte, rien n'est envoyé à RetroAchievements.
Mode « softcore » seulement. Un succès gagné sans réseau est gardé et envoyé plus tard.
Le site ne connaît pas ce programme : il peut refuser les succès tant qu'il ne l'a pas accepté.

## Si le programme plante

Il écrit `%APPDATA%\segamark3native\plantage.txt` : version, nom du jeu et endroit de l'erreur. Le lanceur le signale au démarrage suivant.
Ce fichier n'est envoyé à personne ; tu peux le joindre à une [demande sur GitHub](https://github.com/zeranemesis/segamark3native/issues).

## État

Version jeune : tous les jeux ont été lancés, aucun n'a été joué jusqu'au bout.

- Quelques programmes de test et démos restent figés ou vides.
- Certains jeux n'ont fait aucun son au démarrage, sans qu'on ait vérifié un par un si c'est normal.
- Manettes, visée à la souris et connexion à RetroAchievements encore peu essayées.

## Comment

| Fichier | Rôle |
|---|---|
| `sms.rs` | plan mémoire, horloge, ports, manettes, pistolet, molette, boule |
| `carts.rs` | puces des cartouches, accessoire et pays de chaque jeu |
| `z80.rs` | traducteur du processeur |
| `jit.rs`, `asm.rs` | code natif en mémoire et liens entre blocs ; assembleur x64 |
| `vdp.rs`, `psg.rs`, `fm.rs` | image, son, son FM |
| `console.rs`, `filter.rs`, `ui.rs`, `win.rs`, `zip.rs` | états, filtres, menus, fenêtre, archives |
| `menu.rs`, `font.rs` | menu en jeu et réglages, les mêmes fichiers que dans nes-recomp, snes-recomp et mk-1601native ; au style de Decompii |
| `pause.rs` | les lignes de ce menu propres à cette console |
| `lang.rs` | choix de la langue ; chaque texte est écrit en français et en anglais là où il s'affiche |
| `art.rs`, `image.rs` | jaquettes, badges des succès et images des mods |
| `cheats.rs` | lecture des codes de triche ; `sms.rs` les applique |
| `mods.rs`, `xdelta.rs` | patchs, GameBanana et espace disque |
| `screen.rs`, `filter.hlsl` | image par Direct3D, calée sur l'écran ; filtres de la carte graphique |
| `late.rs`, `audio.rs` | moment où les touches sont lues ; son à délai court |
| `crash.rs` | rapport de plantage |
| `ra.rs`, `net.rs` | règles des succès ; échanges avec les sites |
| `check.rs`, `bench.rs` | Z80 témoin des tests ; mesures et contrôles |

Aucune instruction d'un jeu n'est interprétée : les blocs sont cherchés et traduits en avance au chargement,
et ceux qui n'ont pas pu être trouvés le sont à leur première exécution.

## Construire et vérifier

    cargo build --release
    cargo test --release
    target\release\segamark3native.exe --bench jeu.sms 600 image.bmp
    target\release\segamark3native.exe --window jeu.sms 900
    python tests/collection.py "../Master System" sortie

`--window` joue le jeu à l'écran et mesure la régularité des images. La dernière commande joue tous les jeux d'un dossier et écrit `sortie/report.txt`.
Sans jeu sous la main, `python tests/demo.py demo.sms` fabrique un petit programme d'essai. GitHub refait ces essais à chaque envoi.

Non géré : jeux Game Gear et SG-1000, Graphic Board, jeu en réseau, classements et mode « hardcore » de RetroAchievements.

## Licences

Logiciel libre, licence GPL-3.0 ou ultérieure : voir [LICENSE](LICENSE). Tu peux l'utiliser, le modifier et le redistribuer, à condition de donner aussi le code source sous la même licence.

Le son FM suit emu2413, les règles des succès suivent rcheevos et le filtre lisse suit xBR, de Hyllian ; les lettres du menu sont les Rounded M+, comme dans Decompii : leurs licences sont dans [LICENCES.txt](LICENCES.txt).

Sega, Master System et Mark III sont des marques de Sega. segamark3native n'est ni affilié à Sega ni approuvé par Sega.
