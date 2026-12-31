# Ce que Bouture contient et qui vient d'ailleurs

Le code de Bouture est sous [licence MIT](LICENSE). Il embarque ou utilise :

| Élément | Auteurs | Licence |
|---|---|---|
| 497 transitions sur 499 (`assets/transitions`) | contributeurs de [gl-transitions](https://github.com/gl-transitions/gl-transitions), dont gre ; auteur en tête de chaque fichier | [MIT](licences/transitions-MIT.txt) |
| Transition `InvertedPageCurl` | Hewlett-Packard Development Company | BSD 3 clauses, texte en tête du fichier |
| Transition `StereoViewer` | Theodore K Schundler | BSD 2 clauses, texte en tête du fichier |
| Icônes (`assets/lucide.ttf`) | [Lucide](https://lucide.dev), dérivé en partie de Feather (Cole Bemis) | [ISC et MIT](licences/lucide-ISC.txt) |
| Détourage d'une personne (`assets/ia/personne.onnx`) | MediaPipe Selfie Segmenter, Google ; conversion ONNX : ONNX Community | [Apache 2.0](licences/Apache-2.0.txt) |
| Détection de visage (`assets/ia/visage.onnx`) | YuNet, Shiqi Yu et OpenCV Zoo | [MIT](licences/yunet-MIT.txt) |
| Nettoyage de la voix ([nnnoiseless](https://github.com/jneem/nnnoiseless), d'après RNNoise) | Joe Neeman, Mozilla, Jean-Marc Valin, Xiph.Org, Mark Borgerding | [BSD 3 clauses](licences/rnnoise-BSD-3.txt) |
| Interface ([egui](https://github.com/emilk/egui)) et ses polices de secours | Emil Ernerfeldt et contributeurs | MIT ou Apache 2.0 ; polices Hack, Noto Emoji, Ubuntu Light et emoji-icon-font, [textes des licences](licences/polices) |
| Texte ([cosmic-text](https://github.com/pop-os/cosmic-text)), son ([cpal](https://github.com/RustAudio/cpal)), fenêtres de fichiers ([rfd](https://github.com/PolyMeilex/rfd)) et leurs dépendances | leurs auteurs | MIT, Apache 2.0, Zlib, BSD, ISC, BSL 1.0, Unicode 3.0 : [liste et textes](licences/composants-rust.txt) |

Installés à part, non fournis avec Bouture :

- [ffmpeg](https://ffmpeg.org), LGPL ou GPL selon la version, lancé comme programme séparé.
- Les modèles vocaux [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (MIT, modèles d'OpenAI), téléchargés seulement si tu le demandes.

CapCut est une marque de ByteDance. Bouture n'a aucun lien avec ByteDance et ne contient aucune de ses ressources.
