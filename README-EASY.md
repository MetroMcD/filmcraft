# FilmCraft Easy

Ein persönlicher Fork von [FilmCraft](https://github.com/storytold/filmcraft) (Videoeditor in Rust)
mit einem **Easy-Modus**: einfache Bedienung für die Grundarbeit, ohne die klassische Bedienung
zu verlieren. Aus (Schalter *Easy* in der Timeline-Leiste) ist alles wie im Original.

## Was der Easy-Modus ändert

- **Lückenlose Hauptspur.** Löschen, Trimmen, Verschieben und Schneiden lassen auf Video 1 keine
  Lücke; alles dahinter rückt nach.
- **Angehängte Clips.** Titel und B-Roll auf anderen Videospuren hängen an dem Hauptspur-Clip, über
  dem sie beginnen, und wandern mit ihm (ausgefüllter Punkt am Clip). Ein Clip ohne Anker bleibt,
  wo er ist (Ring). Audio auf eigenen Spuren bleibt immer stehen; der Originalton folgt seinem Bild.
- **Cmd+B** schneidet am Abspielkopf.
- **Skimming:** die Vorschau zeigt das Bild unter der Maus, wenn sie über die Timeline fährt.
- **Eigene Fensteranordnung „Easy“** (Medien, Vorschau, Clip-Einstellungen, Timeline); der Schalter
  wechselt dorthin und beim Ausschalten zurück.
- **Menü „Easy“** mit den Ein-Klick-Werkzeugen: Langsamer Zoom, Automatisch verbessern, Stille
  entfernen, Magnetische Maske, Musik unter Sprache absenken, Lautstärke angleichen, Kapitel,
  Bauchbinde, Überblendung, Alle Lücken schließen.

Alle Funktionen, Tasten und Grenzen: [FEATURES.md](FEATURES.md), [docs/easy/keys.md](docs/easy/keys.md).
Warum es so gebaut ist: [DECISIONS.md](DECISIONS.md), [ARCHITECTURE_NOTES.md](ARCHITECTURE_NOTES.md).
Begriffe: [GLOSSARY.md](GLOSSARY.md).

## Bauen und starten

```sh
brew install ffmpeg                       # nur für Tests und manche Importe nötig
cargo run --release -p filmcraft          # Desktop-App
cargo test -p filmcraft-edit -p filmcraft-engine -p filmcraft-ui-egui
```

Weitere Einzelheiten (Linux, Windows, Web): [docs/contributing.md](docs/contributing.md).

## Branches und Updates vom Original

| Remote | Wohin |
|---|---|
| `origin` | dein Fork `MetroMcD/filmcraft` |
| `upstream` | das Original `storytold/filmcraft` |

`main` ist eine unveränderte Kopie des Originals, die Arbeit liegt auf `feature/usability-magnetic`.
Neues vom Original holen:

```sh
git fetch upstream
git checkout main && git merge --ff-only upstream/main && git push origin main
git checkout feature/usability-magnetic && git rebase main
```

Konflikte sind nur an den wenigen Stellen zu erwarten, die in ARCHITECTURE_NOTES.md unter
„The hooks in upstream files“ stehen.
