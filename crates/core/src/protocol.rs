use git2::Oid;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

use crate::store::Store;
use crate::Result;

pub const ALPN: &[u8] = b"otonomsync/1";
pub const MAX_FRAME: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Msg {
    Hello { folder: Uuid, head: Option<[u8; 20]>, wants_sync: bool, node: [u8; 32] },
    LockGranted,
    LockDenied,
    Have { commits: Vec<[u8; 20]> },
    Pack { data: Vec<u8> },
    NewHead { head: [u8; 20] },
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

impl Store {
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
            Msg::Pack { data: vec![9; 1000] },
            Msg::NewHead { head: [5; 20] },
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
