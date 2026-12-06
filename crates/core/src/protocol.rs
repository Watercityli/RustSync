use git2::Oid;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

use crate::store::Store;
use crate::Result;
use anyhow::Context;

pub const ALPN: &[u8] = b"otonomsync/1";
/// Tek mesaj üst sınırı. Büyük veriler `PackChunk` parçalarıyla gider.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;
/// Pack parça boyutu.
pub const PACK_CHUNK: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Msg {
    Hello { folder: Uuid, head: Option<[u8; 20]>, wants_sync: bool, node: [u8; 32] },
    LockGranted,
    LockDenied,
    Have { commits: Vec<[u8; 20]> },
    PackChunk { data: Vec<u8>, last: bool },
    NewHead { head: [u8; 20] },
    /// Üye durumu: adı, katıldığı klasörler ve üzerinde çalıştığı (henüz gönderilmemiş) dosyalar.
    Presence { name: String, folders: Vec<Uuid>, working: Vec<(Uuid, Vec<String>)>, addrs: Vec<Vec<u8>>, voice: bool },
    Done,
    Error(String),
}

pub fn oid_bytes(o: Oid) -> [u8; 20] {
    o.as_bytes().try_into().expect("SHA-1 oid")
}

pub fn to_oid(b: &[u8; 20]) -> Oid {
    Oid::from_bytes(b).expect("20 bayt")
}

pub async fn send<W: AsyncWrite + Unpin>(w: &mut W, m: &Msg) -> Result<()> {
    let body = postcard::to_allocvec(m)?;
    if body.len() > MAX_FRAME {
        anyhow::bail!("mesaj çok büyük: {} bayt", body.len());
    }
    w.write_all(&(body.len() as u32).to_be_bytes()).await?;
    w.write_all(&body).await?;
    w.flush().await?;
    Ok(())
}

pub async fn recv<R: AsyncRead + Unpin>(r: &mut R) -> Result<Msg> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).await?;
    let len = u32::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        anyhow::bail!("çerçeve sınırı aşıldı: {len} bayt");
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).await?;
    Ok(postcard::from_bytes(&body)?)
}

/// `want`'a kadar olan ve karşıda olmayan nesneleri geçici dosyaya pack'ler, sonra parça parça gönderir.
/// Gönderilen parça sayısını döner.
pub async fn send_pack<W: AsyncWrite + Unpin>(w: &mut W, store: &mut Store, have: &[Oid], want: Option<Oid>) -> Result<usize> {
    let Some(want) = want else {
        send(w, &Msg::PackChunk { data: vec![], last: true }).await?;
        return Ok(0);
    };
    let dir = std::env::temp_dir().join(format!("otonomsync-pack-{:016x}", rand::random::<u64>()));
    std::fs::create_dir_all(&dir)?;
    // git nesneleri `await` boyunca tutulmaz: önce dosyaya yaz, sonra dosyayı akıt.
    let pack = store.write_pack_file(have, want, &dir);
    let res = async {
        let pack = pack?;
        let mut f = tokio::fs::File::open(&pack).await?;
        let len = f.metadata().await?.len() as usize;
        let mut sent = 0usize;
        let mut chunks = 0usize;
        loop {
            let n = (len - sent).min(PACK_CHUNK);
            let mut buf = vec![0u8; n];
            f.read_exact(&mut buf).await?;
            sent += n;
            chunks += 1;
            let last = sent >= len;
            send(w, &Msg::PackChunk { data: buf, last }).await?;
            if last {
                return Ok(chunks);
            }
        }
    }
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    res
}

pub async fn recv_pack<R: AsyncRead + Unpin>(r: &mut R, store: &mut Store) -> Result<()> {
    let first = recv(r).await?;
    recv_pack_from(r, store, first).await
}

/// İlk parçası zaten okunmuş bir pack akışını alır ve depoya yazar.
pub async fn recv_pack_from<R: AsyncRead + Unpin>(r: &mut R, store: &mut Store, first: Msg) -> Result<()> {
    // Parçalar önce geçici dosyaya; sonra tek seferde depoya (bellek sınırlı, git nesneleri await'te tutulmaz).
    let tmp = std::env::temp_dir().join(format!("otonomsync-in-{:016x}.pack", rand::random::<u64>()));
    let res = match chunks_to_file(r, &tmp, first).await {
        Ok(0) => Ok(()),
        Ok(_) => store.ingest_pack_file(&tmp),
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&tmp);
    res
}

async fn chunks_to_file<R: AsyncRead + Unpin>(r: &mut R, path: &std::path::Path, first: Msg) -> Result<usize> {
    let mut f = tokio::fs::File::create(path).await?;
    let mut total = 0usize;
    let mut msg = first;
    loop {
        let Msg::PackChunk { data, last } = msg else { anyhow::bail!("beklenmeyen mesaj: {msg:?}") };
        total += data.len();
        tokio::io::AsyncWriteExt::write_all(&mut f, &data).await?;
        if last {
            break;
        }
        msg = recv(r).await?;
    }
    tokio::io::AsyncWriteExt::flush(&mut f).await?;
    Ok(total)
}

impl Store {
    /// Pack'i `dir` içine yazar, `.pack` dosyasının yolunu döner.
    pub fn write_pack_file(&self, have: &[Oid], want: Oid, dir: &std::path::Path) -> Result<std::path::PathBuf> {
        let mut walk = self.repo.revwalk()?;
        walk.push(want)?;
        for h in have {
            if self.repo.find_commit(*h).is_ok() {
                walk.hide(*h)?;
            }
        }
        let mut pb = self.repo.packbuilder()?;
        pb.insert_walk(&mut walk).context("pack yürüyüşü")?;
        pb.write(dir, 0o644).context("pack dosyası yazma")?;
        std::fs::read_dir(dir)?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "pack"))
            .ok_or_else(|| anyhow::anyhow!("pack dosyası oluşmadı"))
    }

    /// `want`'a kadar olan, `have`'de (ve atalarında) olmayan nesnelerin pack'i.
    pub fn build_pack(&self, have: &[Oid], want: Oid) -> Result<Vec<u8>> {
        let mut walk = self.repo.revwalk()?;
        walk.push(want)?;
        for h in have {
            if self.repo.find_commit(*h).is_ok() {
                walk.hide(*h)?;
            }
        }
        let mut pb = self.repo.packbuilder()?;
        pb.insert_walk(&mut walk)?;
        let mut buf = git2::Buf::new();
        pb.write_buf(&mut buf)?;
        Ok(buf.to_vec())
    }

    pub fn ingest_pack_file(&self, path: &std::path::Path) -> Result<()> {
        // Pack dosyasının adı içeriğinin özeti (son 20 bayt). Aynı pack zaten varsa yeniden yazma:
        // Windows'ta var olan dosyanın üzerine yeniden adlandırma başarısız olur.
        let existing = self.pack_already_present(path);
        if existing {
            return Ok(());
        }
        let odb = self.repo.odb()?;
        let mut w = odb.packwriter().context("packwriter açma")?;
        let mut f = std::fs::File::open(path).context("gelen pack açma")?;
        std::io::copy(&mut f, &mut w).context("pack kopyalama")?;
        if let Err(e) = w.commit() {
            // Başka bir oturum aynı pack'i az önce yazmış olabilir.
            if self.pack_already_present(path) {
                return Ok(());
            }
            return Err(anyhow::Error::from(e).context("pack kaydetme"));
        }
        Ok(())
    }

    fn pack_already_present(&self, pack: &std::path::Path) -> bool {
        use std::io::{Read, Seek, SeekFrom};
        let Ok(mut f) = std::fs::File::open(pack) else { return false };
        let mut trailer = [0u8; 20];
        if f.seek(SeekFrom::End(-20)).is_err() || f.read_exact(&mut trailer).is_err() {
            return false;
        }
        let name = format!("pack-{}", data_encoding::HEXLOWER.encode(&trailer));
        let dir = self.repo.path().join("objects").join("pack");
        dir.join(format!("{name}.pack")).exists() && dir.join(format!("{name}.idx")).exists()
    }

    pub fn ingest_pack(&self, data: &[u8]) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let odb = self.repo.odb()?;
        let mut w = odb.packwriter()?;
        std::io::Write::write_all(&mut w, data)?;
        w.commit()?;
        Ok(())
    }

    /// `tip`'ten geriye en fazla `limit` commit.
    pub fn ancestry(&self, tip: Oid, limit: usize) -> Result<Vec<Oid>> {
        let mut walk = self.repo.revwalk()?;
        walk.set_sorting(git2::Sort::TOPOLOGICAL | git2::Sort::TIME)?;
        walk.push(tip)?;
        Ok(walk.take(limit).collect::<std::result::Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Msg> {
        vec![
            Msg::Hello { folder: uuid::Uuid::nil(), head: Some([1; 20]), wants_sync: true, node: [2; 32] },
            Msg::Hello { folder: uuid::Uuid::nil(), head: None, wants_sync: false, node: [0; 32] },
            Msg::LockGranted,
            Msg::LockDenied,
            Msg::Have { commits: vec![[3; 20], [4; 20]] },
            Msg::PackChunk { data: vec![9; 1000], last: false },
            Msg::NewHead { head: [5; 20] },
            Msg::Presence { name: "Toprak".into(), folders: vec![uuid::Uuid::nil()], working: vec![(uuid::Uuid::nil(), vec!["a.rs".into()])], addrs: vec![vec![1, 2]], voice: true },
            Msg::Done,
            Msg::Error("x".into()),
        ]
    }

    #[tokio::test]
    async fn roundtrip_all_variants() {
        let (mut a, mut b) = tokio::io::duplex(1 << 16);
        let msgs = all();
        let sent = msgs.clone();
        let w = tokio::spawn(async move {
            for m in &sent {
                send(&mut a, m).await.unwrap();
            }
        });
        for m in msgs {
            assert_eq!(recv(&mut b).await.unwrap(), m);
        }
        w.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_oversized_frame() {
        use tokio::io::AsyncWriteExt;
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&(MAX_FRAME as u32 + 1).to_be_bytes()).await.unwrap();
        assert!(recv(&mut b).await.is_err());
    }
}
