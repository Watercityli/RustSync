use std::collections::HashSet;
use std::path::PathBuf;

use git2::Oid;
use tokio::io::{AsyncRead, AsyncWrite};
use uuid::Uuid;

use crate::merge::{Conflict, MergeOutcome};
use crate::protocol::{oid_bytes, recv, recv_with_caps, send, send_pack, send_with_caps, to_oid, Msg, CAP_RESUME, CAP_WANT, MY_CAPS};
use crate::store::Store;
use crate::writer::{apply_tree, snapshot, ApplyResult, SelfWrites};
use crate::Result;
use anyhow::Context;

/// Karşı tarafa "sahip olduklarım" olarak gönderilen en fazla commit sayısı.
pub const HAVE_LIMIT: usize = 1000;

pub struct Side<'a> {
    pub store: &'a mut Store,
    pub folder: Uuid,
    pub node: [u8; 32],
    pub wants_sync: bool,
    pub author: String,
    pub self_writes: &'a SelfWrites,
    pub paused_for_conflict: bool,
    /// Bu klasörde otomatik senkron kapalı ve kullanıcı senkron istemedi: gelen değişiklik kabul edilmez.
    pub manual_paused: bool,
    /// Dosya değiştirme izni olmayan üyeler (izleyici gibi). Onlardan yeni değişiklik kabul edilmez,
    /// sadece bizdekini alırlar. Ekip alanında (sohbet, üyeler) boş: orada herkes kendi dosyasını yazar.
    pub readonly_peers: HashSet<[u8; 32]>,
    /// Bu cihazın kendisi değiştiremiyor: hep alan taraf olur, bir şey göndermez.
    pub me_readonly: bool,
}

#[derive(Debug, Clone)]
pub enum SessionOutcome {
    Synced { head: Oid },
    NothingToDo,
    /// Bu taraf yöneticiydi ve çakışma çıktı; `theirs` ile `Store::resolve` çağrılmalı.
    Conflicted { theirs: Oid, conflicts: Vec<Conflict> },
    /// Bu tarafta çözülmemiş çakışma var, ağ senkronu yapılmadı.
    Paused,
    PeerPaused,
    /// Karşı tarafta bu klasörün otomatik senkronu kapalı.
    PeerManual,
    /// Karşı taraf bizim değişikliklerimizi kabul etmedi: bu klasörde değiştirme iznimiz yok.
    ReadOnly,
    /// Kullanıcı bu dosyayı değiştirmiş (ya da commit'lenmemiş değişiklik var); hiçbir şey ezilmedi.
    Aborted { changed: PathBuf },
    Pending(Vec<PathBuf>),
}

/// Yönetici: tek isteyen taraf; ikisi de istiyorsa (ya da hiçbiri) node ID'si küçük olan.
fn is_leader(me: &[u8; 32], my_wants: bool, peer: &[u8; 32], peer_wants: bool) -> bool {
    match (my_wants, peer_wants) {
        (true, false) => true,
        (false, true) => false,
        _ => me < peer,
    }
}

/// Çalışma ağacını HEAD'den `to`'ya taşır. Dokunulacak her dosya önce diskte HEAD ile aynı olmalı;
/// yazma sırasındaki değişikliklere karşı snapshot da tutulur. HEAD sadece başarıyla ilerler.
pub fn checkout(store: &Store, to: Oid, sw: &SelfWrites) -> Result<ApplyResult> {
    let from = store.head();
    let new_tree = store.repo().find_commit(to)?.tree()?;
    let old_tree = from.map(|f| store.repo().find_commit(f).and_then(|c| c.tree())).transpose()?;
    let mut paths = Vec::new();
    for c in store.changes_between(old_tree.as_ref(), &new_tree)? {
        if let crate::store::ChangeKind::Renamed { from } = c.kind {
            paths.push(from);
        }
        paths.push(c.path);
    }
    for p in &paths {
        // Disk eski HEAD'le ya da hedefle aynıysa güvenli (yarım kalmış önceki uygulama hedefe zaten ulaşmış olabilir).
        let same = match &old_tree {
            Some(t) => store.disk_matches(t, p)?,
            None => !store.root().join(p).exists(),
        } || store.disk_matches(&new_tree, p)?;
        if !same {
            return Ok(ApplyResult::Aborted { changed: p.clone() });
        }
    }
    let snap = snapshot(store.root(), &paths)?;
    let r = apply_tree(store, from, to, &snap, sw).context("diske uygulama")?;
    if r == ApplyResult::Done {
        store.set_head(to).context("HEAD ilerletme")?;
    }
    Ok(r)
}

fn outcome_of(r: ApplyResult, head: Oid) -> SessionOutcome {
    match r {
        ApplyResult::Done => SessionOutcome::Synced { head },
        ApplyResult::Aborted { changed } => SessionOutcome::Aborted { changed },
        ApplyResult::Pending(p) => SessionOutcome::Pending(p),
    }
}

pub async fn run_session<S: AsyncRead + AsyncWrite + Unpin>(side: Side<'_>, stream: S) -> Result<SessionOutcome> {
    run_session_with(side, stream, None).await
}

/// `run_session`, aktarım ilerlemesini bildirerek.
pub async fn run_session_with<S: AsyncRead + AsyncWrite + Unpin>(
    side: Side<'_>,
    mut stream: S,
    progress: Option<crate::protocol::ProgressFn>,
) -> Result<SessionOutcome> {
    let Side { store, folder, node, wants_sync, author, self_writes, paused_for_conflict, manual_paused, readonly_peers, me_readonly } = side;
    let my_head = store.head();

    // 1) Tanışma
    send_with_caps(&mut stream, &Msg::Hello { folder, head: my_head.map(oid_bytes), wants_sync, node }, MY_CAPS).await?;
    let (hello, peer_caps) = recv_with_caps(&mut stream).await?;
    let (peer_folder, peer_head, peer_wants, peer_node) = match hello {
        Msg::Hello { folder, head, wants_sync, node } => (folder, head.map(|h| to_oid(&h)), wants_sync, node),
        Msg::Error(e) => anyhow::bail!("karşı taraf: {e}"),
        m => anyhow::bail!("beklenmeyen mesaj: {m:?}"),
    };
    if peer_folder != folder {
        anyhow::bail!("klasör eşleşmiyor");
    }
    // Hello'lar simetrik olduğu için iki taraf da aynı kararı verir; ek mesaj gerekmez.
    if paused_for_conflict || manual_paused {
        let reason = if paused_for_conflict { "paused" } else { "manual" };
        let _ = send(&mut stream, &Msg::Error(reason.into())).await;
        // Karşının bir sonraki mesajını bekle: hemen kapatırsak onun gönderimi "bağlantı koptu" ile biter
        // ve nedeni (Error) hiç okuyamaz.
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), recv(&mut stream)).await;
        return Ok(SessionOutcome::Paused);
    }
    if my_head == peer_head {
        return Ok(SessionOutcome::NothingToDo);
    }
    // İzinler. Değiştirme izni olmayan biriyle (izleyici) senkronda sadece biz veririz, ondan yeni bir şey almayız.
    // Kim ne yaparsa yapsın (eski sürüm, elle kurcalanmış uygulama) onun yaptığı değişiklik ekibe giremez.
    let peer_ro = readonly_peers.contains(&peer_node);
    if peer_ro && me_readonly {
        // İkimiz de değiştiremiyoruz: değişiklikler sadece yazabilenlerden gelsin, birbirimizden alıp vermeyelim.
        return Ok(SessionOutcome::NothingToDo);
    }
    if peer_ro {
        // Onun elindeki her şey bizde olmalı (bizim geçmişimizin bir parçası). Fazlası varsa o kendi
        // değişikliğidir; almıyoruz, nedenini de söylüyoruz.
        let ok = match (peer_head, my_head) {
            (None, _) => true,
            (Some(h), Some(mine)) => store.repo().find_commit(h).is_ok() && store.repo().graph_descendant_of(mine, h).unwrap_or(false),
            (Some(_), None) => false,
        };
        if !ok {
            let _ = send(&mut stream, &Msg::Error("readonly".into())).await;
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), recv(&mut stream)).await;
            return Ok(SessionOutcome::NothingToDo);
        }
    }

    // 2) Sahip olunanlar
    let have: Vec<[u8; 20]> = match my_head {
        Some(h) => store.ancestry(h, HAVE_LIMIT)?.into_iter().map(oid_bytes).collect(),
        None => vec![],
    };
    send(&mut stream, &Msg::Have { commits: have }).await?;
    let peer_have: Vec<Oid> = match recv(&mut stream).await? {
        Msg::Have { commits } => commits.iter().map(to_oid).collect(),
        Msg::Error(e) if e == "paused" => return Ok(SessionOutcome::PeerPaused),
        Msg::Error(e) if e == "manual" => return Ok(SessionOutcome::PeerManual),
        Msg::Error(e) if e == "readonly" => return Ok(SessionOutcome::ReadOnly),
        m => anyhow::bail!("beklenmeyen mesaj: {m:?}"),
    };

    // 3) Eksik nesneler (parça parça; bellek sınırlı kalır). İki taraf da biliyorsa kaldığı yerden devam
    //    eden yol; karşı eski sürümse eski yol (bağlantı koparsa baştan).
    if peer_caps & CAP_RESUME != 0 {
        crate::resume::exchange(&mut stream, store.repo().path().to_path_buf(), &peer_have, my_head, progress).await?;
    } else {
        crate::protocol::exchange_packs(&mut stream, store, &peer_have, my_head, progress).await?;
    }
    // Karşının HEAD'indeki içeriklerden eksik kalan varsa (eski sürüm temizliği) şimdi iste.
    if peer_caps & CAP_WANT != 0 {
        crate::protocol::exchange_wanted(&mut stream, store, my_head, peer_head).await.context("eksik içerik alışverişi")?;
    }

    // 4) Birleştirme yalnızca yöneticide. Değiştiremeyen taraf hep alan taraftır (iki taraf da aynı ekip
    //    listesine baktığı için aynı kararı verir).
    let leader = if peer_ro {
        true
    } else if me_readonly {
        false
    } else {
        is_leader(&node, wants_sync, &peer_node, peer_wants)
    };
    if leader {
        let Some(theirs) = peer_head else {
            // Karşı taraf boş: bizimkini alsın.
            let h = my_head.unwrap();
            send(&mut stream, &Msg::NewHead { head: oid_bytes(h) }).await?;
            return Ok(SessionOutcome::Synced { head: h });
        };
        let target = match crate::engine::blocking(|| store.merge_with(theirs, &author)).context("birleştirme")? {
            MergeOutcome::UpToDate => my_head.unwrap(),
            MergeOutcome::FastForward(t) | MergeOutcome::Clean(t) => {
                let r = crate::engine::blocking(|| checkout(store, t, self_writes)).context("yönetici checkout")?;
                if r != ApplyResult::Done {
                    send(&mut stream, &Msg::Done).await?;
                    return Ok(outcome_of(r, t));
                }
                t
            }
            MergeOutcome::Conflicted(conflicts) => {
                // Takipçi "senkron" sanmasın: karşıda çözülmemiş çakışma var.
                send(&mut stream, &Msg::Error("paused".into())).await?;
                return Ok(SessionOutcome::Conflicted { theirs, conflicts });
            }
        };
        // Birleştirme commit'i gibi karşıda olmayan yeni nesneler.
        let peer_has: Vec<Oid> = store.ancestry(theirs, HAVE_LIMIT)?;
        send_pack(&mut stream, store, &peer_has, Some(target)).await.context("birleştirme pack'i gönderme")?;
        send(&mut stream, &Msg::NewHead { head: oid_bytes(target) }).await?;
        Ok(SessionOutcome::Synced { head: target })
    } else {
        let mut msg = recv(&mut stream).await?;
        if let Msg::PackChunk { .. } = &msg {
            crate::protocol::recv_pack_from(&mut stream, store, msg).await.context("birleştirme pack'i alma")?;
            msg = recv(&mut stream).await?;
        }
        match msg {
            Msg::Error(e) if e == "paused" => Ok(SessionOutcome::PeerPaused),
            Msg::NewHead { head } => {
                let h = to_oid(&head);
                if let Some(mine) = my_head {
                    if mine != h && !store.repo().graph_descendant_of(h, mine)? {
                        anyhow::bail!("yöneticinin HEAD'i bizimkini içermiyor");
                    }
                }
                if Some(h) == my_head {
                    return Ok(SessionOutcome::Synced { head: h });
                }
                Ok(outcome_of(crate::engine::blocking(|| checkout(store, h, self_writes)).context("takipçi checkout")?, h))
            }
            Msg::Done => Ok(SessionOutcome::NothingToDo),
            m => anyhow::bail!("beklenmeyen mesaj: {m:?}"),
        }
    }
}
