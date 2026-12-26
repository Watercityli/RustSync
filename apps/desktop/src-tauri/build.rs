use std::path::Path;

fn main() {
    sozluk();
    // Slint dosyalarını macOS'ta da derliyoruz (ucuz), ama orada kullanılmıyor.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        let conf = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
        slint_build::compile_with_config("ui/ana.slint", conf).expect("Slint arayüzü derlenemedi");
    }
    tauri_build::build()
}

/// Web arayüzünün İngilizce sözlüklerini (src/lib/i18n/*.ts) Rust'a taşır: native pencere de aynı
/// çevirileri kullansın, iki yerde ayrı ayrı tutmayalım. Dosyalar basit: '…': '…', satırları.
fn sozluk() {
    let dir = Path::new("../src/lib/i18n");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut out = String::from("pub static SOZLUK: &[(&str, &str)] = &[\n");
    let mut files: Vec<_> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    for f in files {
        if f.extension().and_then(|e| e.to_str()) != Some("ts") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", f.display());
        let src = std::fs::read_to_string(&f).unwrap_or_default();
        let body = match (src.find('{'), src.rfind("};")) {
            (Some(a), Some(b)) if a < b => &src[a + 1..b],
            _ => continue,
        };
        let lits = literals(body);
        // Tek sayıda dizgi: bir anahtar ya da değer okunamamış, çiftler kayar. Sessizce yanlış çeviri
        // göstermektense derleme dursun.
        assert!(lits.len() % 2 == 0, "{}: sözlük okunamadı (tek sayıda metin, {} tane)", f.display(), lits.len());
        for pair in lits.chunks_exact(2) {
            out.push_str(&format!("    ({:?}, {:?}),\n", pair[0], pair[1]));
        }
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("sozluk.rs");
    std::fs::write(dest, out).unwrap();
}

/// '…' ya da "…" dizgilerini sırayla çıkarır; // yorumlarını atlar.
fn literals(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '/' if it.peek() == Some(&'/') => {
                for d in it.by_ref() {
                    if d == '\n' {
                        break;
                    }
                }
            }
            '\'' | '"' => {
                let mut cur = String::new();
                while let Some(d) = it.next() {
                    if d == '\\' {
                        match it.next() {
                            Some('n') => cur.push('\n'),
                            Some(x) => cur.push(x),
                            None => {}
                        }
                    } else if d == c {
                        break;
                    } else {
                        cur.push(d);
                    }
                }
                out.push(cur);
            }
            // Tırnaksız anahtar (`dinliyor: "listening"`): JS'de geçerli. Eskiden atlanıyordu, sadece değeri
            // alınınca o dosyadaki sonraki bütün çiftler bir kayıyordu ve yerel pencerede yanlış ya da
            // Türkçe metinler çıkıyordu (0.9.49'dan beri, n.ts'te).
            c if c.is_alphabetic() || c == '_' || c == '$' => {
                let mut id = String::from(c);
                while let Some(&d) = it.peek() {
                    if d.is_alphanumeric() || d == '_' || d == '$' {
                        id.push(d);
                        it.next();
                    } else {
                        break;
                    }
                }
                while it.peek().is_some_and(|d| *d == ' ' || *d == '\t') {
                    it.next();
                }
                if it.peek() == Some(&':') {
                    out.push(id);
                }
            }
            _ => {}
        }
    }
    out
}
