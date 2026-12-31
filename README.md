<p align="center"><img src="assets/logo.png" width="96" alt="Logo de Bouture"></p>
<h1 align="center">Bouture</h1>
<p align="center">Un éditeur vidéo complet pour Windows, macOS et Linux, écrit en Rust.<br>Gratuit, open source, sans compte, sans filigrane.</p>
<p align="center">
<a href="https://github.com/kenzoob/bouture/releases/latest">Télécharger</a> ·
<a href="#installer">Installer</a> ·
<a href="#ce-que-ça-fait-mieux-chiffres-à-lappui">Mesures</a> ·
<a href="#piloter-avec-claude">Piloter avec Claude</a>
</p>

![L'écran de Bouture : bibliothèque, lecteur, réglages et timeline](docs/ecran.webp)

*Bouture is a free, open-source (MIT) native video editor written in Rust for Windows, macOS and Linux. The interface is in French.*

Bouture reprend la façon de travailler de CapCut : la bibliothèque à gauche, le lecteur au centre, les réglages à droite, la timeline en bas. Le montage, les effets, les sous-titres automatiques et le détourage tournent sur ton ordinateur. Tes vidéos n'en sortent pas.

![Extrait d'une vidéo montée et exportée avec Bouture](docs/demo.gif)

## Ce que ça fait mieux, chiffres à l'appui

Mesuré le 31 décembre 2026 sur un portable de 2018 : Core i5-8250U, carte graphique intégrée UHD 620, 7,6 Go de mémoire, Windows 11.

| Mémoire utilisée | Processus | Mémoire |
|---|---:|---:|
| CapCut 9.9.0, écran d'accueil, aucun projet, 45 s après l'ouverture | 10 | 1 023 Mo |
| Bouture, ouvert et vide | 1 | 112 Mo |
| Bouture, projet ouvert (deux vidéos 1080p, une 4K, une musique) | 1 | 116 Mo |
| Bouture, lecture de ce projet, ffmpeg compris | 3 | 204 Mo |
| Bouture, export en 1080p, ffmpeg compris | 3 | 392 Mo |

La mémoire est le *working set* donné par Windows, additionné sur tous les processus. CapCut a été mesuré sans projet, fenêtre réduite, avec une mise à jour proposée à l'écran ; ses chiffres peuvent changer d'une version ou d'une machine à l'autre.

- **Taille** : l'exécutable Windows pèse 17,7 Mo, contre 1 878 Mo pour le dossier d'installation de CapCut. Il faut y ajouter ffmpeg, installé à part.
- **Au repos** : en pause, Bouture ferme ses lecteurs vidéo et n'utilise presque plus le processeur (0,03 s de calcul en 6 s).
- **Export** : 12 s de montage avec une transition 3D et un titre sortent en 8,0 s en 1080p et en 5,0 s en 720p, sur cette même machine.
- **Vie privée** : pas de compte et pas de statistiques envoyées. Bouture va sur internet seulement si tu demandes le modèle vocal des sous-titres.
- **Ouvert** : code sous licence MIT, transitions modifiables, et une commande texte pour presque chaque action.

### Ce que CapCut a et que Bouture n'a pas

Tout ce qui dépend de ses serveurs : avatars, vidéos générées par IA, modèles de la communauté, catalogue musical, stockage en ligne, publication directe sur TikTok. Il n'y a pas non plus de version pour téléphone.

## Fonctions

**Montage.** Couper, rogner, déplacer, grouper, clips composés, pistes verrouillées ou masquées, repères, vitesse constante ou en courbe, marche arrière, arrêt sur image, multicaméra calée par le son, coupe aux changements de scène, retrait des silences et des « euh », reprise après un plantage.

**Images clés.** Presque chaque réglage s'anime. Éditeur de courbes, accélérations prêtes à l'emploi, trajectoire visible dans le lecteur, mouvements tout faits.

![L'éditeur de courbes des images clés](docs/images-cles.webp)

**499 transitions, 87 effets, 48 filtres.** Avec aperçu, recherche et favoris.

![Les transitions, avec l'une d'elles à mi-chemin dans le lecteur](docs/transitions.webp)

**Image.** Masques, modes de fusion, fond vert, détourage d'une personne sans fond vert, suivi d'objet, recadrage automatique, stabilisation, ralenti fluide, réduction du bruit. Couleurs par curseurs, HSL, courbes, roues et fichiers LUT `.cube`.

![Les filtres et les réglages de couleur](docs/filtres.webp)

**Visage.** Forme, peau, regard et maquillage, réglables et animables.

![Les réglages du visage, sur un personnage dessiné](docs/visage.webp)

**Texte et sous-titres.** 20 styles, 10 modèles, animations, texte courbé, emojis et drapeaux. Sous-titres automatiques calculés sur ton ordinateur, avec le mot prononcé mis en couleur. Import et export SRT, voix de synthèse.

![Les sous-titres automatiques](docs/legendes.webp)

**Son.** Nettoyage de la voix, fondus, musique baissée sous la voix, voix modifiées, détection du tempo, bruitages, enregistrement au micro.

**Export.** H.264, HEVC, ProRes, GIF, MP3, WAV, AAC, FLAC, image fixe ; du 480p au 8K, jusqu'à 60 images par seconde, avec file d'attente. L'encodeur de la carte graphique sert quand il marche.

![La fenêtre d'export](docs/export.webp)

## Installer

Bouture a besoin de [ffmpeg](https://ffmpeg.org) pour lire et écrire les vidéos. Si ffmpeg manque, l'appli le dit et donne la commande.

| | Fichier de la [dernière version](https://github.com/kenzoob/bouture/releases/latest) | ffmpeg |
|---|---|---|
| Windows 10 et 11 | `Bouture-windows-x64.zip` | `winget install Gyan.FFmpeg` |
| macOS 11 ou plus, Apple Silicon et Intel | `Bouture-mac.zip` | `brew install ffmpeg` |
| Linux x64 (glibc 2.35 ou plus) | `Bouture-linux-x64.tar.gz` | `sudo apt install ffmpeg` |

- Les fichiers ne sont pas signés. Windows peut afficher un avertissement au premier lancement. Sur Mac, autorise l'appli dans Réglages Système > Confidentialité et sécurité.
- Les sous-titres automatiques demandent ffmpeg 8 compilé avec whisper, et un modèle vocal de 148 ou 488 Mo que l'appli propose de télécharger. Sans eux, le reste marche.
- Carte graphique : OpenGL 3.3.

Windows est la plateforme utilisée au quotidien pour le développement. macOS et Linux passent les tests automatiques à chaque modification (montage, rendu, exports, réouverture d'un projet), mais n'ont pas encore été essayés à la main. Les retours sont [bienvenus](https://github.com/kenzoob/bouture/issues).

## Piloter avec Claude

Bouture contient un serveur [MCP](https://modelcontextprotocol.io) local. Claude peut monter pendant que tu regardes, et une pastille indique quand il est connecté.

```sh
claude mcp add bouture -- /chemin/vers/bouture mcp
```

Pour consommer peu de tokens, il y a quatre outils et des commandes courtes, à envoyer en un seul message :

```text
media C:/videos/plage.mp4
add plage.mp4
text "Cotonou, 18 h" at=0 dur=3
add plage.mp4
trans Cube all
export path=C:/videos/montage.mp4 res=1080 wait
```

| Outil | Rôle |
|---|---|
| `etat` | décrit le projet, une ligne par clip |
| `faire` | exécute une ou plusieurs commandes |
| `voir` | renvoie l'image du montage à un instant, ou l'écran de l'appli |
| `aide` | cherche une commande, un effet, une transition |

Le lien reste sur ton ordinateur (`127.0.0.1`), protégé par un jeton, et n'existe que pendant que l'appli est ouverte. Tout ce que Claude fait s'annule avec Ctrl+Z. Un clic sur la pastille donne la commande de branchement déjà remplie.

## Compiler

Avec Rust 1.95 ou plus récent :

```sh
git clone https://github.com/kenzoob/bouture
cd bouture
cargo build --release
```

Sous Linux, installe d'abord `libasound2-dev pkg-config libwayland-dev`.

Tests :

```sh
cargo test --release
python tests/essai.py target/release/bouture
```

Le second lance la vraie appli, monte un projet, l'exporte dans plusieurs formats, relit les fichiers et vérifie que l'image affichée est exactement celle demandée.

## Licence et crédits

Code sous [licence MIT](LICENSE). Tu peux l'utiliser, le modifier et le redistribuer, y compris dans un produit payant, en gardant la mention de licence.

Bouture s'appuie sur [ffmpeg](https://ffmpeg.org), [gl-transitions](https://github.com/gl-transitions/gl-transitions), [egui](https://github.com/emilk/egui), [Lucide](https://lucide.dev), [MediaPipe](https://github.com/google-ai-edge/mediapipe), [YuNet](https://github.com/opencv/opencv_zoo), [RNNoise](https://github.com/xiph/rnnoise) et [whisper.cpp](https://github.com/ggml-org/whisper.cpp). Auteurs et licences : [LICENCES-TIERCES.md](LICENCES-TIERCES.md).

Les images de démonstration sont dessinées pour ce projet. Le code a été écrit avec [Claude Code](https://claude.com/claude-code).

CapCut est une marque de ByteDance. Bouture est un projet indépendant, sans lien avec ByteDance, et ne contient ni code ni ressource de CapCut.
