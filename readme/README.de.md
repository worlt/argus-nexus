# Argus Nexus

**Ein schneller, moderner und informativer Task-Manager für Windows**

Eigenständiges Projekt auf Basis von Argus 0.8.0, gepflegt von **worlt**.

[简体中文](../README.md) · [繁體中文](README.zh-TW.md) · [English](README.en.md) · [Español](README.es.md) · **Deutsch** · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Русский](README.ru.md)

[Nexus-Funktionen](#argus-nexus-funktionen) · [Argus upstream](https://github.com/Ray-lea/Argus) · [Downloads](#downloads) · [Dokumentation](#dokumentation) · [Website](https://argus-nexus-silk.vercel.app)

## Argus Nexus Funktionen

### Ultraleichter Hintergrundmodus

Beim Ausblenden des Hauptfensters werden Oberflächenressourcen freigegeben, während aktivierte Hintergrundüberwachung erhalten bleibt.

### Datenimport und Verlaufsschnappschüsse

Einstellungen können vor dem Import ausgewählt und der Import kann rückgängig gemacht werden. Verlaufsschnappschüsse bleiben schreibgeschützt verwaltbar.

### Taskleistenmonitor

Der Taskleistenmonitor zeigt **Leistung** und **Ladeleistung**. Beim Laden ist der Wert positiv, beim Entladen negativ.

### Dateisperrensuche erweitert

Argus 0.8.0 konnte bereits Dateien und Ordner per Drag-and-drop auf verwendende Prozesse prüfen. Nexus ergänzt diese Suche um eine Schaltfläche in der Seitenleiste, Strg+L, Pfadeingaben in gängigen Formaten und das Beenden mehrerer geeigneter Prozesse nach Bestätigung.

### Pfadformate

Das Pfadfeld akzeptiert die folgenden gängigen Formate. Umgebungsvariablen werden zuerst aufgelöst. Der resultierende Pfad muss absolut sein.

| Format | Beispiel |
| --- | --- |
| Absoluter Windows-Pfad | `D:\Projects\demo.txt` |
| In Anführungszeichen kopierter Explorer-Pfad | `"D:\Projects\demo file.txt"` |
| `file:`-URL | `file:///D:/Projects/My%20Files/demo.txt` |
| Umgebungsvariable | `%USERPROFILE%\Downloads\demo.zip` |
| Schrägstriche | `D:/Projects/demo.txt` |
| Doppelte umgekehrte Schrägstriche | `D:\\Projects\\demo.txt` |
| UNC-Netzwerkpfad | `\\server\share\demo.txt` |

Relative Pfade werden abgelehnt.

## Argus upstream

Prozesse, Leistung, Verlauf, Dateisperren, Dienste, Autostart, Netzwerkverbindungen und Hardwaredaten stammen aus [Ray-lea/Argus](https://github.com/Ray-lea/Argus).

## Downloads

[GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest) bietet Installer und portable Versionen.

## Dokumentation

Die ausführliche Dokumentation behandelt Einstieg, Hardware, Entwicklung, Architektur und bekannte Probleme.

## Systemanforderungen

Windows 10 22H2 oder neuer auf x64 oder ARM64, mit einem DirectX-11-kompatiblen Grafikgerät und Treiber. Siehe [Hardware- und Systemunterstützung](../docs/guide/hardware-data.md).

## Lizenz

Argus Nexus steht unter [AGPL-3.0-or-later](../LICENSE). Herkunft und Copyright stehen in [NOTICE.md](../NOTICE.md).
