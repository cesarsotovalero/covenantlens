use covenantlens::{definitions::Definitions, document::Document, formula};
fn main() {
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).unwrap();
        let document = if path.ends_with(".pdf") { Document::read(&data).unwrap() } else { Document::plain(String::from_utf8_lossy(&data).split("<fetched-web-content>").last().unwrap()) };
        let d = Definitions::read(&document);
        println!("\n######## {} {} terms", path.rsplit('/').next().unwrap(), d.all.len());
        for f in [formula::earnings(&document, &d), formula::net_debt(&document, &d)].into_iter().flatten() {
            println!("  == {}", f.term);
            for s in &f.steps {
                let q = document.quote(&s.part);
                println!("     {:?} {:?} {:?} | {}", s.effect, s.item, s.cap, q.chars().take(110).collect::<String>());
            }
        }
    }
}
