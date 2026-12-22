# Argus Nexus

**Un gestionnaire des tâches Windows rapide, moderne et riche en informations**

Projet indépendant basé sur Argus 0.8.0, maintenu par **worlt**.

[简体中文](../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [Español](README.es.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · **Français** · [Русский](README.ru.md)

[Fonctions Nexus](#fonctions-dargus-nexus) · [Argus upstream](https://github.com/Ray-lea/Argus) · [Téléchargements](#téléchargements) · [Documentation](#documentation) · [Site web](https://argus-nexus-silk.vercel.app)

## Fonctions d'Argus Nexus

### Mode d'arrière-plan ultraléger

La fenêtre principale masquée libère les ressources de l'interface tout en conservant les surveillances activées.

### Importation et instantanés de l'historique

Les réglages peuvent être prévisualisés avant l'importation. Les fichiers d'origine restent inchangés et l'importation peut être annulée.

### Moniteur de la barre des tâches

Le moniteur affiche la **puissance** et la **puissance de charge**. La charge est positive et la décharge négative.

### Recherche des verrous de fichiers améliorée

Argus 0.8.0 permettait déjà de déposer des fichiers et dossiers dans la fenêtre pour trouver les processus qui les utilisent. Nexus ajoute un bouton dans la barre des pages, Ctrl+L, la saisie de chemins dans des formats courants et l’arrêt groupé après confirmation.

### Formats de chemins

Le champ accepte les formats courants ci-dessous. Les variables d’environnement sont développées au préalable et le chemin obtenu doit être absolu.

| Format | Exemple |
| --- | --- |
| Chemin absolu Windows | `D:\Projects\demo.txt` |
| Chemin entre guillemets copié depuis l’Explorateur | `"D:\Projects\demo file.txt"` |
| URL `file:` | `file:///D:/Projects/My%20Files/demo.txt` |
| Variable d’environnement | `%USERPROFILE%\Downloads\demo.zip` |
| Barres obliques | `D:/Projects/demo.txt` |
| Barres obliques inverses doublées | `D:\\Projects\\demo.txt` |
| Chemin réseau UNC | `\\server\share\demo.txt` |

Les chemins relatifs sont refusés.

## Argus upstream

Les processus, performances, historiques, verrous de fichiers, services, démarrage, connexions et données matérielles viennent de [Ray-lea/Argus](https://github.com/Ray-lea/Argus).

## Téléchargements

Téléchargez l'installateur ou la version portable dans [GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest).

## Documentation

La documentation couvre le démarrage, le matériel, le développement, l'architecture et les problèmes connus.

## Configuration requise

Windows 10 22H2 ou version ultérieure, x64 ou ARM64, avec un appareil graphique et un pilote compatibles avec DirectX 11. Voir la [compatibilité matérielle et système](../docs/guide/hardware-data.md).

## Licence

Argus Nexus est distribué sous [AGPL-3.0-or-later](../LICENSE). Les informations de provenance figurent dans [NOTICE.md](../NOTICE.md).
