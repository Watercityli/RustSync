//! Sohbete diskteki bir şeyi gönderme: dosya olduğu gibi, klasör .zip olarak gider.
//! Tür (resim, ses, dosya) ve MIME uzantıdan tahmin edilir; bilinmeyen her şey "dosya" olarak yine gider.

use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::team::MAX_ATTACHMENT_BYTES;

/// Sohbete gidecek hazır ek: ad, tür, MIME ve içerik.
pub struct Prepared {
    pub name: String,
    pub kind: &'static str,
    pub mime: &'static str,
    pub data: Vec<u8>,
}

/// Uzantıdan tür ve MIME. Bilinmeyen uzantı da sorun değil: "dosya" olarak gider.
pub fn guess(name: &str) -> (&'static str, &'static str) {
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => ("image", "image/png"),
        "jpg" | "jpeg" | "jfif" => ("image", "image/jpeg"),
        "gif" => ("image", "image/gif"),
        "webp" => ("image", "image/webp"),
        "bmp" => ("image", "image/bmp"),
        "avif" => ("image", "image/avif"),
        "mp3" => ("audio", "audio/mpeg"),
        "ogg" | "opus" | "oga" => ("audio", "audio/ogg"),
        "wav" => ("audio", "audio/wav"),
        "m4a" | "aac" => ("audio", "audio/mp4"),
        "flac" => ("audio", "audio/flac"),
        "webm" => ("audio", "audio/webm"),
        "pdf" => ("file", "application/pdf"),
        "zip" => ("file", "application/zip"),
        "mp4" | "m4v" => ("file", "video/mp4"),
        "mov" => ("file", "video/quicktime"),
        "txt" | "md" | "log" | "csv" => ("file", "text/plain"),
        "json" => ("file", "application/json"),
        _ => ("file", "application/octet-stream"),
    }
}

fn too_big() -> anyhow::Error {
    anyhow::anyhow!("{} MB'tan büyük; bunu sohbet yerine paylaşılan bir klasörle gönder.", MAX_ATTACHMENT_BYTES / (1024 * 1024))
}

/// `path` dosyaysa okur, klasörse içini .zip yapar. `name` verilirse ad o olur (telefondan gelen geçici dosya için).
pub fn prepare(path: &Path, name: Option<&str>) -> Result<Prepared> {
    let meta = std::fs::metadata(path).with_context(|| format!("açılamadı: {}", path.display()))?;
    let base = name
        .map(str::to_string)
        .or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| "dosya".into());
    if meta.is_dir() {
        let data = zip_dir(path, MAX_ATTACHMENT_BYTES)?;
        return Ok(Prepared { name: format!("{base}.zip"), kind: "file", mime: "application/zip", data });
    }
    if meta.len() > MAX_ATTACHMENT_BYTES {
        bail!("\"{base}\" {}", too_big());
    }
    let data = std::fs::read(path).with_context(|| format!("\"{base}\" okunamadı (başka bir program kilitlemiş ya da dosya henüz bilgisayara inmemiş olabilir)"))?;
    let (kind, mime) = guess(&base);
    Ok(Prepared { name: base, kind, mime, data })
}

/// Klasörü (alt klasörleriyle) bellekte .zip yapar. Kısayol/bağlantıların içine girilmez; boş klasörler de
/// korunur. Sıkıştırılmış hali `limit`i geçerse durur.
pub fn zip_dir(dir: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut files: Vec<(String, PathBuf, bool)> = vec![];
    walk(dir, dir, &mut files)?;
    if files.is_empty() {
        bail!("Klasör boş; gönderecek bir şey yok.");
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(false);
    let mut raw: u64 = 0;
    for (rel, abs, is_dir) in files {
        if is_dir {
            zw.add_directory(format!("{rel}/"), opts)?;
            continue;
        }
        let len = std::fs::metadata(&abs).map(|m| m.len()).unwrap_or(0);
        raw += len;
        // Sıkışmayan dosyalarla dolu klasörde boşuna uğraşmayalım: ham boyut çok büyükse baştan dur.
        if raw > limit.saturating_mul(4) {
            bail!("Klasör {}", too_big());
        }
        let data = std::fs::read(&abs).with_context(|| format!("\"{rel}\" okunamadı"))?;
        zw.start_file(rel, opts)?;
        zw.write_all(&data)?;
        if zw.get_ref().map(|c| c.get_ref().len()).unwrap_or(0) as u64 > limit {
            bail!("Klasör sıkıştırılınca da {}", too_big());
        }
    }
    let out = zw.finish()?.into_inner();
    if out.len() as u64 > limit {
        bail!("Klasör sıkıştırılınca da {}", too_big());
    }
    Ok(out)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf, bool)>) -> Result<()> {
    for e in std::fs::read_dir(dir).with_context(|| format!("klasör okunamadı: {}", dir.display()))? {
        let e = e?;
        let ft = e.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let p = e.path();
        let rel = p.strip_prefix(root)?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        if ft.is_dir() {
            if e.file_name() == ".git" {
                continue;
            }
            let before = out.len();
            walk(root, &p, out)?;
            if out.len() == before {
                out.push((rel, p, true));
            }
        } else if ft.is_file() {
            out.push((rel, p, false));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn unzip(data: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
        (0..z.len())
            .map(|i| {
                let mut f = z.by_index(i).unwrap();
                let mut v = vec![];
                f.read_to_end(&mut v).unwrap();
                (f.name().unwrap().to_string(), v)
            })
            .collect()
    }

    #[test]
    fn folder_zips_with_exact_contents() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Proje");
        std::fs::create_dir_all(d.join("alt/derin")).unwrap();
        std::fs::create_dir_all(d.join("boş")).unwrap();
        std::fs::create_dir_all(d.join(".git")).unwrap();
        std::fs::write(d.join(".git/HEAD"), "x").unwrap();
        std::fs::write(d.join("not.txt"), "merhaba").unwrap();
        let big: Vec<u8> = (0..300_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        std::fs::write(d.join("alt/derin/veri.bin"), &big).unwrap();
        std::fs::write(d.join("alt/şarkı.tuhafuzanti"), b"\x00\x01").unwrap();
        let p = prepare(&d, None).unwrap();
        assert_eq!(p.name, "Proje.zip");
        assert_eq!(p.mime, "application/zip");
        let got = unzip(&p.data);
        let names: Vec<&str> = got.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(names, ["alt/derin/veri.bin", "alt/şarkı.tuhafuzanti", "boş/", "not.txt"]);
        assert_eq!(got[0].1, big);
        assert_eq!(got[1].1, b"\x00\x01");
        assert_eq!(got[3].1, b"merhaba");
    }

    #[test]
    fn any_file_type_goes() {
        let t = tempfile::tempdir().unwrap();
        for (n, k) in [("a.xyz", "file"), ("adsiz", "file"), ("Foto.JPG", "image"), ("ses.m4a", "audio"), ("x.exe", "file")] {
            let f = t.path().join(n);
            std::fs::write(&f, b"1").unwrap();
            let p = prepare(&f, None).unwrap();
            assert_eq!((p.name.as_str(), p.kind), (n, k));
        }
        let p = prepare(&t.path().join("a.xyz"), Some("telefondan.pdf")).unwrap();
        assert_eq!((p.name.as_str(), p.mime), ("telefondan.pdf", "application/pdf"));
    }

    #[test]
    fn limits_are_clear() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("dev.bin");
        std::fs::File::create(&f).unwrap().set_len(MAX_ATTACHMENT_BYTES + 1).unwrap();
        assert!(prepare(&f, None).err().unwrap().to_string().contains("100 MB"));
        let e = t.path().join("bos");
        std::fs::create_dir(&e).unwrap();
        assert!(prepare(&e, None).err().unwrap().to_string().contains("boş"));
        // Sıkışmayan içerik sınırı aşınca durur.
        let d = t.path().join("k");
        std::fs::create_dir(&d).unwrap();
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let noise: Vec<u8> = (0..200_000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        std::fs::write(d.join("1"), &noise).unwrap();
        std::fs::write(d.join("2"), &noise[..100_000]).unwrap();
        assert!(zip_dir(&d, 150_000).is_err());
        assert!(zip_dir(&d, 10_000_000).is_ok());
    }
}
