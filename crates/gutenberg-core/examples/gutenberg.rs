//! gutenberg drawing.sketch folder [name] [letters]: every font, without the window.
//! For a PDF or an SVG without names, `letters` says what its shapes are, in reading order.
use gutenberg_core::{font, sheet, sketch, Drawing, Family, Project, WEIGHTS};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, folder, rest @ ..] = &args[..] else { return Err("gutenberg drawing.sketch (or project.gutenberg) folder [name]".into()) };
    let bytes = std::fs::read(file)?;
    let mut p = Project { name: rest.first().cloned().unwrap_or("Untitled".into()), ..Default::default() };
    if file.ends_with(".gutenberg") { p = Project::open(&String::from_utf8(bytes)?)?; } else {
        let mut d = if file.ends_with(".pdf") { sheet::read_pdf(bytes)? } else if file.ends_with(".svg") { sheet::read_svg(&bytes)? } else { sketch::read(&bytes)? };
        if !d.loose.is_empty() { println!("{} shapes without a name", d.loose.len()); }
        let names = rest.get(1).cloned().unwrap_or_default();
        d.letters.extend(names.chars().zip(std::mem::take(&mut d.loose)).map(|(ch, path)| Drawing { ch, path, board: None }));
        p.take(&d);
        for n in &d.notes { println!("{n}"); }
    }
    let f = Family::build(&p).ok_or("nothing to build")?;
    for n in &f.notes { println!("{n}"); }
    println!("{} drawn, {} in all. {:?}", p.letters.len(), f.glyphs.len(), f.metrics);
    println!("missing: {}", sketch::join(&f.missing()));
    let info = font::Info { name: &p.name, designer: "" };
    std::fs::create_dir_all(folder)?;
    let ps = font::file_name(&p.name);
    for (style, w, _) in WEIGHTS.into_iter().filter(|w| f.weights.contains(&w.1)) { std::fs::write(format!("{folder}/{ps}-{style}.ttf"), font::fixed(&f, &info, w)?)?; }
    let v = font::variable(&f, &info)?;
    std::fs::write(format!("{folder}/{ps}-Variable.woff2"), font::woff2(&v)?)?;
    std::fs::write(format!("{folder}/{ps}-Variable.ttf"), v)?;
    std::fs::write(format!("{folder}/{ps}.gutenberg"), p.save())?;
    Ok(())
}
