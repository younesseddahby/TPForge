use printpdf::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Default, Clone)]
struct Config {
    name: Option<String>,
    massar: Option<String>,
    module: Option<String>,
    faculty: Option<String>,
    university: Option<String>,
    tp: Option<String>,
}

fn main() {
    #[cfg(unix)]
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL); }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" || args[0] == "help" {
        print_help();
        return;
    }
    if args[0] == "--version" || args[0] == "-V" {
        println!("tpforge {VERSION}");
        return;
    }
    match run(&args) {
        Ok(msg) => println!("{msg}"),
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!("Run 'tpforge --help' for usage.");
            std::process::exit(2);
        }
    }
}

fn print_help() {
    println!(r#"TPForge {VERSION} — turn TP screenshots into a clean compte rendu PDF

USAGE:
    tpforge --module "Module name" --tp 2 --name "Your Name" --massar CODE [OPTIONS] <images...|dir>

OPTIONS:
    --module <text>       Module name (cover page)
    --tp <n>              TP number
    --name <text>         Your full name
    --massar <code>       Massar code
    --faculty <text>      Faculty (default: Faculté des Sciences Économiques et de Gestion — Errachidia)
    --university <text>   University (default: Université Moulay Ismaïl)
    --titles <file>       Exercise titles, lines like:  1: Somme de deux nombres
    --answers <dir>       Written answers: EX1.txt, EX2.txt ... inserted after each exercise
    --per-exercise <n>    Screenshots per exercise when filenames have no EX number (default 1)
    --output <file>       Output PDF (default: TP<n>_Compte_Rendu.pdf)
    --help, -h            This help
    --version, -V         Version

CONFIG:
    Put name/massar/module/faculty/university/tp in tpforge.toml (current dir or
    ~/.config/tpforge/tpforge.toml) once; CLI options override it:
        name = "Youness Eddahby"
        massar = "CODE"
        module = "Initiation à l'algorithmique et à la programmation en C"

FILENAMES:
    Name screenshots TP2_EX1.png, TP2_EX2.png ... (EX10 sorts after EX2).
    Two per exercise: TP2_EX1a.png + TP2_EX1b.png, grouped automatically.

EXAMPLES:
    tpforge --tp 2 screenshots/
    tpforge --module "Algorithmique en C" --tp 2 --name "Youness Eddahby" --massar CODE TP2_EX*.png
    tpforge --tp 3 --titles titles.txt --answers answers/ --per-exercise 2 shots/
"#);
}

fn parse_config_file(path: &Path, cfg: &mut Config) {
    if let Ok(text) = std::fs::read_to_string(path) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue; }
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
                match k.trim() {
                    "name" => cfg.name = Some(v),
                    "massar" => cfg.massar = Some(v),
                    "module" => cfg.module = Some(v),
                    "faculty" => cfg.faculty = Some(v),
                    "university" => cfg.university = Some(v),
                    "tp" => cfg.tp = Some(v),
                    _ => {}
                }
            }
        }
    }
}

fn load_config() -> Config {
    let mut cfg = Config::default();
    if let Ok(home) = std::env::var("HOME") {
        parse_config_file(&Path::new(&home).join(".config/tpforge/tpforge.toml"), &mut cfg);
    }
    parse_config_file(Path::new("tpforge.toml"), &mut cfg);
    cfg
}

/// Natural sort key: split into digit / non-digit chunks, digits zero-padded.
pub fn natural_key(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut num = String::new();
            num.push(c);
            while let Some(&n) = chars.peek() {
                if n.is_ascii_digit() { num.push(n); chars.next(); } else { break; }
            }
            out.push_str(&format!("{:0>12}", num));
        } else {
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

/// Exercise number from filename: EX1, EX10, ex_2, Exercice 3, exercice-4.
pub fn exercise_number(filename: &str) -> Option<u32> {
    let lower = filename.to_lowercase();
    for pat in ["exercice", "ex"] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(pat) {
            let after = start + pos + pat.len();
            let rest = &lower[after..];
            let rest = rest.trim_start_matches(['_', '-', ' ', '.']);
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                // avoid matching e.g. "example" (ex followed by letters handled by digits check)
                return digits.parse().ok();
            }
            start = after;
        }
    }
    None
}

pub fn parse_titles(text: &str) -> BTreeMap<u32, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        if let Some((n, title)) = line.split_once(':') {
            if let Ok(n) = n.trim().parse::<u32>() {
                map.insert(n, title.trim().to_string());
            }
        }
    }
    map
}

/// Group sorted images into exercises.
pub fn group_images(images: Vec<PathBuf>, per_exercise: usize) -> BTreeMap<u32, Vec<PathBuf>> {
    let mut groups: BTreeMap<u32, Vec<PathBuf>> = BTreeMap::new();
    let any_numbered = images.iter().any(|p| {
        exercise_number(&p.file_name().unwrap_or_default().to_string_lossy()).is_some()
    });
    if any_numbered {
        let mut fallback = 1u32;
        for img in images {
            let name = img.file_name().unwrap_or_default().to_string_lossy().to_string();
            let n = exercise_number(&name).unwrap_or_else(|| {
                while groups.contains_key(&fallback) { fallback += 1; }
                fallback
            });
            groups.entry(n).or_default().push(img);
        }
    } else {
        let per = per_exercise.max(1);
        for (i, img) in images.into_iter().enumerate() {
            groups.entry((i / per + 1) as u32).or_default().push(img);
        }
    }
    groups
}

fn collect_images(inputs: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut images = Vec::new();
    for input in inputs {
        let p = Path::new(input);
        if p.is_dir() {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(p)
                .map_err(|e| format!("cannot read dir {input}: {e}"))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| is_image(p))
                .collect();
            entries.sort_by_key(|p| natural_key(&p.file_name().unwrap_or_default().to_string_lossy()));
            images.extend(entries);
        } else if p.is_file() {
            if !is_image(p) { return Err(format!("not a PNG/JPG image: {input}")); }
            images.push(p.to_path_buf());
        } else {
            return Err(format!("not found: {input}"));
        }
    }
    images.sort_by_key(|p| natural_key(&p.file_name().unwrap_or_default().to_string_lossy()));
    if images.is_empty() { return Err("no screenshots given".into()); }
    Ok(images)
}

fn is_image(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref(),
        Some("png") | Some("jpg") | Some("jpeg")
    )
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.lines() {
        if para.trim().is_empty() { lines.push(String::new()); continue; }
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if cur.len() + word.len() + 1 > width && !cur.is_empty() {
                lines.push(cur.clone());
                cur = word.to_string();
            } else {
                if !cur.is_empty() { cur.push(' '); }
                cur.push_str(word);
            }
        }
        if !cur.is_empty() { lines.push(cur); }
    }
    lines
}

struct Pdf {
    doc: PdfDocumentReference,
    font: IndirectFontRef,
    bold: IndirectFontRef,
    page_no: usize,
}

impl Pdf {
    fn new_page(&mut self) -> PdfLayerReference {
        let (page, layer) = self.doc.add_page(Mm(210.0), Mm(297.0), "Layer 1");
        self.page_no += 1;
        let layer = self.doc.get_page(page).get_layer(layer);
        if self.page_no > 1 {
            layer.use_text(format!("Page {}", self.page_no), 9.0, Mm(97.0), Mm(7.0), &self.font);
        }
        layer
    }
}

fn run(args: &[String]) -> Result<String, String> {
    let mut cfg = load_config();
    let mut titles_file: Option<String> = None;
    let mut answers_dir: Option<String> = None;
    let mut per_exercise = 1usize;
    let mut output: Option<String> = None;
    let mut inputs: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let val = |i: &mut usize| -> Result<String, String> {
            *i += 1;
            args.get(*i).cloned().ok_or_else(|| format!("missing value for {a}"))
        };
        match a.as_str() {
            "--module" => cfg.module = Some(val(&mut i)?),
            "--tp" => cfg.tp = Some(val(&mut i)?),
            "--name" => cfg.name = Some(val(&mut i)?),
            "--massar" => cfg.massar = Some(val(&mut i)?),
            "--faculty" => cfg.faculty = Some(val(&mut i)?),
            "--university" => cfg.university = Some(val(&mut i)?),
            "--titles" => titles_file = Some(val(&mut i)?),
            "--answers" => answers_dir = Some(val(&mut i)?),
            "--per-exercise" => per_exercise = val(&mut i)?.parse().map_err(|_| "--per-exercise needs a number".to_string())?,
            "--output" | "-o" => output = Some(val(&mut i)?),
            "--help" | "-h" => { print_help(); return Ok(String::new()); }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => inputs.push(s.to_string()),
        }
        i += 1;
    }

    let tp = cfg.tp.clone().unwrap_or_else(|| "1".into());
    let module = cfg.module.clone().ok_or("missing --module (or module in tpforge.toml)")?;
    let name = cfg.name.clone().ok_or("missing --name (or name in tpforge.toml)")?;
    let massar = cfg.massar.clone().unwrap_or_default();
    let university = cfg.university.clone().unwrap_or_else(|| "Université Moulay Ismaïl".into());
    let faculty = cfg.faculty.clone().unwrap_or_else(|| "Faculté des Sciences Économiques et de Gestion — Errachidia".into());
    let output = output.unwrap_or_else(|| format!("TP{tp}_Compte_Rendu.pdf"));

    let titles = match &titles_file {
        Some(f) => parse_titles(&std::fs::read_to_string(f).map_err(|e| format!("cannot read titles {f}: {e}"))?),
        None => BTreeMap::new(),
    };
    let images = collect_images(&inputs)?;
    let groups = group_images(images, per_exercise);
    let total_images: usize = groups.values().map(|v| v.len()).sum();

    let (doc, page1, layer1) = PdfDocument::new(format!("TP{tp} Compte Rendu"), Mm(210.0), Mm(297.0), "Layer 1");
    let font = doc.add_builtin_font(BuiltinFont::Helvetica).map_err(|e| e.to_string())?;
    let bold = doc.add_builtin_font(BuiltinFont::HelveticaBold).map_err(|e| e.to_string())?;
    let mut pdf = Pdf { doc, font, bold, page_no: 1 };

    // Cover
    {
        let layer = pdf.doc.get_page(page1).get_layer(layer1);
        let center = |layer: &PdfLayerReference, text: &str, size: f32, y: f32, f: &IndirectFontRef| {
            // rough centering: Helvetica avg char width ~0.5*size pt; 1pt = 0.3528mm
            let w_mm = text.chars().count() as f32 * size * 0.5 * 0.3528;
            layer.use_text(text, size, Mm(((210.0 - w_mm) / 2.0).max(5.0)), Mm(y), f);
        };
        center(&layer, &university, 16.0, 250.0, &pdf.bold);
        center(&layer, &faculty, 12.0, 240.0, &pdf.font);
        center(&layer, &format!("TP {tp}"), 28.0, 195.0, &pdf.bold);
        for (j, line) in wrap(&module, 55).iter().enumerate() {
            center(&layer, line, 14.0, 178.0 - j as f32 * 8.0, &pdf.font);
        }
        center(&layer, &name, 14.0, 120.0, &pdf.bold);
        if !massar.is_empty() {
            center(&layer, &format!("Massar : {massar}"), 12.0, 110.0, &pdf.font);
        }
    }

    // Exercises: portrait A4, 5mm margins, image width 200mm
    const MARGIN: f32 = 5.0;
    const WIDTH: f32 = 200.0;
    const TOP: f32 = 287.0;
    const BOTTOM: f32 = 14.0;

    for (n, imgs) in &groups {
        let mut layer = pdf.new_page();
        let mut y = TOP;
        let heading = match titles.get(n) {
            Some(t) => format!("Exercice {n} : {t}"),
            None => format!("Exercice {n}"),
        };
        layer.use_text(&heading, 15.0, Mm(MARGIN), Mm(y), &pdf.bold);
        y -= 4.0;
        layer.add_line(Line {
            points: vec![(Point::new(Mm(MARGIN), Mm(y)), false), (Point::new(Mm(205.0), Mm(y)), false)],
            is_closed: false,
        });
        y -= 6.0;

        for img_path in imgs {
            let dyn_img = ::image::io::Reader::open(img_path)
                .map_err(|e| format!("cannot open {}: {e}", img_path.display()))?
                .decode()
                .map_err(|e| format!("cannot decode {}: {e}", img_path.display()))?;
            let (iw, ih) = (dyn_img.width() as f32, dyn_img.height() as f32);
            let mut w = WIDTH;
            let mut h = WIDTH * ih / iw;
            let max_h = TOP - BOTTOM - 12.0;
            if h > max_h { h = max_h; w = h * iw / ih; }
            if y - h < BOTTOM {
                layer = pdf.new_page();
                y = TOP;
            }
            let pdf_img = Image::from_dynamic_image(&dyn_img);
            // printpdf places by lower-left with dpi scaling; compute scale so width = w mm
            // image width in mm at 300dpi = iw/300*25.4
            let base_w_mm = iw / 300.0 * 25.4;
            let scale = w / base_w_mm;
            pdf_img.add_to_layer(layer.clone(), ImageTransform {
                translate_x: Some(Mm(MARGIN + (WIDTH - w) / 2.0)),
                translate_y: Some(Mm(y - h)),
                rotate: None,
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(300.0),
            });
            y -= h + 6.0;
        }

        if let Some(dir) = &answers_dir {
            for cand in [format!("EX{n}.txt"), format!("ex{n}.txt"), format!("Exercice{n}.txt")] {
                let p = Path::new(dir).join(&cand);
                if let Ok(text) = std::fs::read_to_string(&p) {
                    for line in wrap(&text, 100) {
                        if y < BOTTOM + 6.0 { layer = pdf.new_page(); y = TOP; }
                        layer.use_text(&line, 11.0, Mm(MARGIN), Mm(y), &pdf.font);
                        y -= 5.5;
                    }
                    break;
                }
            }
        }
    }

    let pages = pdf.page_no;
    let file = std::fs::File::create(&output).map_err(|e| format!("cannot create {output}: {e}"))?;
    pdf.doc.save(&mut std::io::BufWriter::new(file)).map_err(|e| e.to_string())?;
    Ok(format!(
        "Wrote {output}: {pages} pages, {} exercises, {total_images} screenshots (200mm wide, 5mm margins).",
        groups.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_ex10_after_ex2() {
        let mut names = vec!["TP2_EX10.png", "TP2_EX2.png", "TP2_EX1.png"];
        names.sort_by_key(|n| natural_key(n));
        assert_eq!(names, vec!["TP2_EX1.png", "TP2_EX2.png", "TP2_EX10.png"]);
    }

    #[test]
    fn exercise_numbers() {
        assert_eq!(exercise_number("TP2_EX1.png"), Some(1));
        assert_eq!(exercise_number("TP2_EX10b.png"), Some(10));
        assert_eq!(exercise_number("exercice-3.png"), Some(3));
        assert_eq!(exercise_number("Exercice 4.png"), Some(4));
        assert_eq!(exercise_number("screenshot.png"), None);
        assert_eq!(exercise_number("example.png"), None);
    }

    #[test]
    fn titles_parsing() {
        let m = parse_titles("1: Somme\n2: Produit\n# comment\nbad line\n10: Boucles\n");
        assert_eq!(m.get(&1).map(|s| s.as_str()), Some("Somme"));
        assert_eq!(m.get(&10).map(|s| s.as_str()), Some("Boucles"));
        assert_eq!(m.len(), 3);
    }

    #[test]
    fn grouping_pairs_and_sequential() {
        let imgs = vec![
            PathBuf::from("TP2_EX1a.png"), PathBuf::from("TP2_EX1b.png"),
            PathBuf::from("TP2_EX2a.png"), PathBuf::from("TP2_EX2b.png"),
        ];
        let g = group_images(imgs, 1);
        assert_eq!(g.len(), 2);
        assert_eq!(g[&1].len(), 2);

        let imgs = vec![PathBuf::from("a.png"), PathBuf::from("b.png"), PathBuf::from("c.png"), PathBuf::from("d.png")];
        let g = group_images(imgs, 2);
        assert_eq!(g.len(), 2);
        assert_eq!(g[&2].len(), 2);
    }
}
