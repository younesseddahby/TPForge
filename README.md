# TPForge

Turn TP screenshots into a clean compte rendu PDF — cover, big captures,
page numbers, one command. Screenshots are 200mm wide with 5mm side margins
on portrait A4, one section per exercise.

## Quickstart (60 seconds)

```sh
# name screenshots TP2_EX1.png, TP2_EX2.png ... (two per exercise: TP2_EX1a.png, TP2_EX1b.png)
tpforge --module "Initiation à l'algorithmique et à la programmation en C" \
         --tp 2 --name "Youness Eddahby" --massar CODE screenshots/
# -> TP2_Compte_Rendu.pdf
```

Set your identity once in `tpforge.toml` (current dir or `~/.config/tpforge/tpforge.toml`):

```toml
name = "Youness Eddahby"
massar = "CODE"
module = "Initiation à l'algorithmique et à la programmation en C"
```

Then just:

```sh
tpforge --tp 2 screenshots/
```

## Options

- `--titles titles.txt` — exercise titles, lines like `1: Somme de deux nombres`
- `--answers answers/` — written answers `EX1.txt`, `EX2.txt`… inserted after each exercise
- `--per-exercise 2` — screenshots per exercise when filenames have no EX number
- `--output file.pdf` — output name (default `TP<n>_Compte_Rendu.pdf`)
- `--faculty`, `--university` — cover page overrides
- `tpforge --help` — full help with examples

Filenames sort naturally: EX2 before EX10. Exercises are grouped by the EX
number in the filename. No invented titles: headings are `Exercice N` unless
you provide titles.

## Build

```sh
cargo build --release
```

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
