//! Durumu pencereye döküyor. Her çizim bütün özellikleri baştan yazıyor ama Slint aynı değeri
//! görünce yeniden çizmiyor; listelerde de sadece değişen satırlara dokunuyoruz, yani ucuz.

use rustsync_core::engine::{FolderState, MemberDto};
use rustsync_core::protocol::Transfer;
use rustsync_core::store::ChangeKind;
use rustsync_core::team::Role;
use slint::{Color, ComponentHandle, Model, SharedString, VecModel};
use uuid::Uuid;

use super::bicim::{self, bas_harfler, boyut, once};
use super::ceviri::{t, tv};
use super::durum::Durum;
use super::guncelleme::Durum as G;
use super::{AkranOge, Bildirim, DegisiklikOge, Kabuk, KilitOge, Klasor, KlasorOge, PaylasilanOge, ProfilOge, SesteOge, UyeOge, AtlananOge};

/// Listeyi yerinde günceller: aynı kalan satıra dokunmaz, fazlasını siler, eksiğini ekler.
fn esitle<T: Clone + PartialEq + 'static>(m: &VecModel<T>, yeni: Vec<T>) {
    let eski = m.row_count();
    for (i, s) in yeni.iter().enumerate() {
        if i < eski {
            if m.row_data(i).as_ref() != Some(s) {
                m.set_row_data(i, s.clone());
            }
        } else {
            m.push(s.clone());
        }
    }
    for i in (yeni.len()..eski).rev() {
        m.remove(i);
    }
}

fn renk(id: &str) -> Color {
    let (r, g, b) = bicim::renk(id);
    Color::from_rgb_u8(r, g, b)
}

fn s(x: impl AsRef<str>) -> SharedString {
    SharedString::from(x.as_ref())
}

/// Aktarımın ne kadarı bitti (0..1); toplam bilinmiyorsa None. api.ts transferProgress ile aynı.
pub fn aktarim_orani(tr: Option<&Transfer>) -> Option<f32> {
    let tr = tr?;
    let al = tr.to_receive;
    let toplam = tr.to_send + al;
    if toplam == 0 {
        return None;
    }
    let biten = tr.sent.min(tr.to_send) + tr.received.min(al);
    Some((biten as f64 / toplam as f64).clamp(0.0, 1.0) as f32)
}

/// Kenar çubuğundaki nokta: 0 kapalı, 1 tamam, 2 çalışıyor, 3 hata, 4 elle (içi boş)
fn nokta(s: Option<&FolderState>) -> i32 {
    match s {
        Some(FolderState::Synced { .. } | FolderState::Idle) => 1,
        Some(FolderState::Waiting { .. } | FolderState::Syncing | FolderState::Pending { .. }) => 2,
        Some(FolderState::Conflict { .. } | FolderState::PeerConflict | FolderState::Error { .. } | FolderState::DiskFull { .. }) => 3,
        Some(FolderState::Manual { pending } | FolderState::Paused { pending, .. }) => {
            if *pending {
                2
            } else {
                4
            }
        }
        _ => 0,
    }
}

/// Kadranın tonu: 0 kapalı, 1 tamam, 2 çalışıyor, 3 hata (Orb.svelte ile aynı)
fn ton(s: Option<&FolderState>) -> i32 {
    match s {
        Some(FolderState::Synced { .. } | FolderState::Idle | FolderState::Manual { .. } | FolderState::Paused { .. }) => 1,
        Some(FolderState::Conflict { .. } | FolderState::PeerConflict | FolderState::Error { .. } | FolderState::DiskFull { .. }) => 3,
        Some(FolderState::PeerOffline) | None => 0,
        _ => 2,
    }
}

fn rol(r: &Role) -> i32 {
    match r {
        Role::Owner => 2,
        Role::Admin => 1,
        _ => 0,
    }
}

/// Duraklatmanın bitişi: bugünse saat, yarınsa "yarın 08:00", değilse tarih + saat.
fn duraklat_saati(bitis: i64) -> String {
    let saat = bicim::saat(bitis);
    let bugun = bicim::simdi();
    if bicim::ayni_gun(bitis, bugun) {
        saat
    } else if bicim::ayni_gun(bitis, bugun + 86400) {
        tv("yarın {time}", &[("time", &saat)])
    } else {
        format!("{} {}", bicim::tarih(bitis, false), saat)
    }
}

impl Durum {
    /// Kenar çubuğundaki kısa durum satırı (App.svelte statusLine).
    fn durum_satiri(&self, id: Uuid) -> String {
        let tr = self.aktarimlar.get(&id);
        let atlanan = self.atlananlar.get(&id).map(|v| v.len()).unwrap_or(0);
        match self.durumlar.get(&id) {
            Some(FolderState::Syncing) => {
                if let Some(tr) = tr {
                    let al = tr.to_receive;
                    if tr.to_send > 0 && tr.sent < tr.to_send && al == 0 {
                        return tv("Gönderiliyor {p}%", &[("p", &(tr.sent * 100 / tr.to_send).to_string())]);
                    }
                    if al > 0 && tr.received < al && tr.to_send == 0 {
                        return tv("Alınıyor {p}%", &[("p", &(tr.received * 100 / al).to_string())]);
                    }
                    if let Some(o) = aktarim_orani(Some(tr)) {
                        return tv("Aktarılıyor {p}%", &[("p", &((o * 100.0) as u32).to_string())]);
                    }
                    if tr.received > 0 {
                        return tv("Alınıyor {size}", &[("size", &boyut(tr.received))]);
                    }
                }
                t("Aktarılıyor…")
            }
            Some(FolderState::Waiting { remaining_secs }) => {
                let n = self.kalan(id).unwrap_or(*remaining_secs);
                tv("{n} sn sonra gönderilecek", &[("n", &n.to_string())])
            }
            Some(FolderState::Synced { at }) => {
                if atlanan > 0 {
                    tv("{n} dosya bekliyor", &[("n", &atlanan.to_string())])
                } else {
                    tv("Senkron, {ago}", &[("ago", &once(*at))])
                }
            }
            Some(FolderState::Conflict { conflicts }) => tv("{n} çakışma", &[("n", &conflicts.len().to_string())]),
            Some(FolderState::PeerConflict) => t("Üye çakışma çözüyor"),
            Some(FolderState::PeerOffline) => t("Çevrim içi üye yok"),
            Some(FolderState::Manual { pending }) => t(if *pending { "Elle, gönderilmedi" } else { "Elle senkron" }),
            Some(FolderState::Paused { pending, .. }) => t(if *pending { "Duraklatıldı, gönderilmedi" } else { "Duraklatıldı" }),
            Some(FolderState::WaitingWifi { pending }) => t(if *pending { "Wi-Fi bekleniyor, gönderilmedi" } else { "Wi-Fi bekleniyor" }),
            Some(FolderState::Pending { paths }) => tv("{n} dosya kilitli", &[("n", &paths.len().to_string())]),
            Some(FolderState::DiskFull { .. }) => t("Diskte yer yok"),
            Some(FolderState::Error { .. }) => t("Hata"),
            Some(FolderState::Idle) => t("Hazır"),
            None => String::new(),
        }
    }

    /// Durum çubuğundaki aktarım yazısı (ilk aktaran klasör).
    fn aktarim_yazisi(&self) -> String {
        for k in &self.klasorler {
            if matches!(self.durumlar.get(&k.id), Some(FolderState::Syncing)) {
                let tr = self.aktarimlar.get(&k.id);
                if let Some(o) = aktarim_orani(tr) {
                    return tv("{name}: aktarılıyor %{p}", &[("name", &k.ad), ("p", &((o * 100.0) as u32).to_string())]);
                }
                if let Some(tr) = tr.filter(|t| t.received > 0) {
                    return tv("{name}: alınıyor {size}", &[("name", &k.ad), ("size", &boyut(tr.received))]);
                }
                return tv("{name}: aktarılıyor", &[("name", &k.ad)]);
            }
        }
        String::new()
    }

    /// Seçili klasördeki diğer üyeler (Pano ve üye paneli için).
    fn klasordeki_digerleri(&self, klasor: Option<Uuid>) -> Vec<&MemberDto> {
        let Some(ekip) = &self.ekip else { return vec![] };
        ekip.members.iter().filter(|m| !m.me && (klasor.is_none_or(|k| m.folders.contains(&k)) || m.online.is_none())).collect()
    }

    pub fn ciz(&mut self) {
        let Some(p) = &self.pencere else { return };
        let k = p.global::<Kabuk>();
        let secili = self.secili.filter(|s| self.klasorler.iter().any(|k| k.id == *s));

        k.set_hazir(self.hazir);
        k.set_ekipte(self.ekip.is_some());
        k.set_gorunum(self.gorunum);
        k.set_okunmamis(self.okunmamis);
        k.set_anilma(self.anilma);
        k.set_secili(s(secili.map(|s| s.to_string()).unwrap_or_default()));
        k.set_yeni_hata(self.yeni_hata);
        k.set_buyutulmus(p.window().is_maximized());

        // ---- ekip ----
        let (ekip_adi, ekip_alt) = match &self.ekip {
            Some(e) => {
                let digerleri = e.members.iter().filter(|m| !m.me).count();
                let acik = e.members.iter().filter(|m| !m.me && m.online == Some(true)).count() + 1;
                let alt = if digerleri == 0 {
                    t("Ekipte başka üye yok")
                } else {
                    tv("{online} / {total} üye çevrim içi", &[("online", &acik.to_string()), ("total", &(digerleri + 1).to_string())])
                };
                (e.name.clone(), alt)
            }
            None => (String::new(), String::new()),
        };
        k.set_ekip_adi(s(ekip_adi));
        k.set_ekip_alt(s(ekip_alt));
        k.set_davet_edebilir(self.ekip.as_ref().is_none_or(|e| e.can_invite));

        let profiller = self
            .profiller
            .iter()
            .map(|p| {
                let ad = p.team_name.clone().unwrap_or_else(|| t("Yeni ekip"));
                ProfilOge {
                    id: s(&p.id),
                    bas: s(bas_harfler(&ad)),
                    ad: s(&ad),
                    alt: s(if p.active { t("Şu an açık") } else { tv("En son {when}", &[("when", &once(p.last_opened))]) }),
                    aktif: p.active,
                }
            })
            .collect();
        esitle(&self.m.profiller, profiller);

        // ---- klasörler ----
        let klasorler = self
            .klasorler
            .iter()
            .map(|f| {
                let st = self.durumlar.get(&f.id);
                let oran = match st {
                    Some(FolderState::Syncing) => aktarim_orani(self.aktarimlar.get(&f.id)).unwrap_or(-1.0),
                    _ => -1.0,
                };
                let benim = self.ekip.as_ref().is_some_and(|e| e.folders.iter().any(|x| x.id == f.id && x.mine));
                KlasorOge {
                    id: s(f.id.to_string()),
                    ad: s(&f.ad),
                    alt: s(self.durum_satiri(f.id)),
                    yol: s(&f.yol),
                    durum: nokta(st),
                    cakisma: match st {
                        Some(FolderState::Conflict { conflicts }) => conflicts.len() as i32,
                        _ => 0,
                    },
                    uyari: self.atlananlar.get(&f.id).is_some_and(|v| !v.is_empty()),
                    oran,
                    otomatik: f.otomatik,
                    benim,
                }
            })
            .collect();
        esitle(&self.m.klasorler, klasorler);

        // ---- ekipte paylaşılanlar ----
        let mut paylasilan: Vec<PaylasilanOge> = vec![];
        if let Some(e) = &self.ekip {
            for f in e.folders.iter().filter(|f| !f.joined) {
                let n = f.synced_by.len();
                let alt = match (f.mine, n) {
                    (true, 0) => t("Sen paylaşmıştın"),
                    (true, 1) => tv("Sen paylaşmıştın, {name} senkronluyor", &[("name", &f.synced_by[0])]),
                    (true, _) => tv("Sen paylaşmıştın, {n} kişi senkronluyor", &[("n", &n.to_string())]),
                    (false, 0) => tv("{who} paylaştı", &[("who", &f.shared_by)]),
                    (false, 1) => tv("{who} paylaştı, {name} senkronluyor", &[("who", &f.shared_by), ("name", &f.synced_by[0])]),
                    (false, _) => tv("{who} paylaştı, {n} kişi senkronluyor", &[("who", &f.shared_by), ("n", &n.to_string())]),
                };
                paylasilan.push(PaylasilanOge { id: s(f.id.to_string()), ad: s(&f.name), alt: s(alt), benim: f.mine, teklif: false });
            }
        }
        for (id, ad) in &self.teklifler {
            if !paylasilan.iter().any(|p| p.id.as_str() == id.to_string()) {
                paylasilan.push(PaylasilanOge { id: s(id.to_string()), ad: s(ad), alt: s(t("Paylaşılmak isteniyor")), benim: false, teklif: true });
            }
        }
        k.set_paylasilan_goster(!paylasilan.is_empty());
        let bekleyen = !paylasilan.is_empty();
        esitle(&self.m.paylasilanlar, paylasilan);

        // ---- üyeler ----
        let klasor_gorunumu = if self.gorunum == 0 { secili } else { None };
        let mut uyeler: Vec<&MemberDto> = self.ekip.as_ref().map(|e| e.members.iter().collect()).unwrap_or_default();
        uyeler.sort_by(|a, b| {
            b.me.cmp(&a.me)
                .then((b.online == Some(true)).cmp(&(a.online == Some(true))))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        let mut biri_calisiyor = false;
        let uye_ogeleri: Vec<UyeOge> = uyeler
            .iter()
            .map(|m| {
                let dosyalar: Vec<&String> = m.working.iter().filter(|w| klasor_gorunumu.is_none_or(|k| w.folder == k)).flat_map(|w| w.paths.iter()).collect();
                if !m.me && !dosyalar.is_empty() && klasor_gorunumu.is_some() {
                    biri_calisiyor = true;
                }
                let klasorde = klasor_gorunumu.is_none_or(|k| m.me || m.folders.contains(&k) || m.online.is_none());
                let alt = if m.me {
                    t("Bu bilgisayar")
                } else if !klasorde {
                    t("Bu klasörde değil")
                } else {
                    match m.online {
                        Some(true) => t("Çevrim içi"),
                        Some(false) => t("Çevrim dışı"),
                        None => t("Bakılıyor"),
                    }
                };
                UyeOge {
                    id: s(&m.id),
                    ad: s(&m.name),
                    bas: s(bas_harfler(&m.name)),
                    renk: renk(&m.id),
                    nokta: if m.me || m.online == Some(true) { 1 } else { 0 },
                    alt: s(alt),
                    rol: rol(&m.role),
                    seste: m.in_voice,
                    yayinda: m.screen.is_some(),
                    dosya: s(dosyalar.first().map(|d| bicim::son_parca(d)).unwrap_or("")),
                    dosya_ek: s(if dosyalar.len() > 1 { format!("+{}", dosyalar.len() - 1) } else { String::new() }),
                    ipucu: s(dosyalar.iter().map(|d| d.as_str()).collect::<Vec<_>>().join("\n")),
                    soluk: !klasorde,
                    ben: m.me,
                    konusuyor: false,
                }
            })
            .collect();
        esitle(&self.m.uyeler, uye_ogeleri);
        k.set_calisma_ipucu(biri_calisiyor);

        // ---- ses ----
        let ben_seste = uyeler.iter().any(|m| m.me && m.in_voice);
        k.set_seste(ben_seste);
        k.set_mikrofon_kapali(ben_seste && super::MIK_KAPALI.load(std::sync::atomic::Ordering::SeqCst));
        k.set_sagir(ben_seste && super::SAGIR.load(std::sync::atomic::Ordering::SeqCst));
        k.set_ses_baglaniyor(false);
        k.set_ses_durum(s(if ben_seste { t("Ses kanalında") } else { String::new() }));
        let sestekiler = uyeler
            .iter()
            .filter(|m| m.in_voice)
            .map(|m| SesteOge { ad: s(&m.name), bas: s(bas_harfler(&m.name)), renk: renk(&m.id), ben: m.me, yayinda: m.screen.is_some() })
            .collect();
        esitle(&self.m.sestekiler, sestekiler);

        // ---- durum çubuğu ----
        k.set_aktarim(s(self.aktarim_yazisi()));
        match self.duraklat {
            Some(bitis) => {
                k.set_duraklatildi(true);
                k.set_duraklat_yazi(s(match bitis {
                    None => t("Senkron duraklatıldı"),
                    Some(b) => tv("Duraklatıldı · bitiş {time}", &[("time", &duraklat_saati(b))]),
                }));
            }
            None => {
                k.set_duraklatildi(false);
                k.set_duraklat_yazi(s(""));
            }
        }

        let notlar = self
            .notlar
            .iter()
            .map(|n| Bildirim { id: n.id, yazi: s(&n.yazi), ton: n.ton, eylem: s(n.eylem.as_ref().map(|e| e.0.as_str()).unwrap_or("")) })
            .collect();
        esitle(&self.m.bildirimler, notlar);

        k.set_geciyor(self.gecis.is_some());
        k.set_gecis_yazi(s(match &self.gecis {
            Some(ad) if !ad.is_empty() => tv("{name} ekibine geçiliyor…", &[("name", ad)]),
            Some(_) => t("Ekip değiştiriliyor…"),
            None => String::new(),
        }));

        let surum = env!("CARGO_PKG_VERSION");
        let (tur, yazi, ipucu, oran) = match &self.guncelleme {
            G::Yok => (6, format!("v{surum}"), t("Güncellemeleri denetle"), 0.0),
            G::Bakiyor => (3, format!("v{surum}"), t("Güncelleme aranıyor…"), 0.0),
            G::Hazir { surum: v } => (1, format!("v{surum} → {} · {}", tv("v{v} hazır", &[("v", v)]), t("Güncelle")), tv("RustSync {v} kurulmaya hazır", &[("v", v)]), 0.0),
            // Güncelleme sürerken de şu anki sürüm görünsün (Eren: sürüm üstte hep dursun).
            G::Indiriyor { oran, .. } => (2, format!("v{surum} · {}", tv("İndiriliyor %{p}", &[("p", &((oran * 100.0) as u32).to_string())])), String::new(), *oran),
            G::Kuruyor { .. } => (4, format!("v{surum} · {}", t("Kuruluyor…")), String::new(), 1.0),
            G::Hata { mesaj } => (5, format!("v{surum}"), mesaj.clone(), 0.0),
        };
        k.set_guncelleme_tur(tur);
        k.set_guncelleme_yazi(s(yazi));
        k.set_guncelleme_ipucu(s(ipucu));
        k.set_guncelleme_oran(oran);

        self.klasoru_ciz(secili, bekleyen);
    }

    /// Seçili klasörün başlığı, şeritleri ve Pano'su.
    fn klasoru_ciz(&self, secili: Option<Uuid>, bekleyen: bool) {
        let Some(p) = &self.pencere else { return };
        let kl = p.global::<Klasor>();
        let Some(f) = secili.and_then(|id| self.klasorler.iter().find(|k| k.id == id)) else {
            kl.set_var(false);
            kl.set_bekleyen(bekleyen);
            return;
        };
        let st = self.durumlar.get(&f.id);
        let tr = self.aktarimlar.get(&f.id);
        kl.set_var(true);
        kl.set_bekleyen(false);
        kl.set_ad(s(&f.ad));
        kl.set_yol(s(&f.yol));
        kl.set_otomatik(f.otomatik);
        kl.set_sekme(0);
        kl.set_cakisma(match st {
            Some(FolderState::Conflict { conflicts }) => conflicts.len() as i32,
            _ => 0,
        });

        // Şeritler: okunamayanlar, kopyalanmakta olanlar, açık veritabanları
        let atlanan = self.atlananlar.get(&f.id).map(|v| v.as_slice()).unwrap_or(&[]);
        let yaziliyor: Vec<_> = atlanan.iter().filter(|s| s.reason.contains("kopyalanıyor")).collect();
        let vt: Vec<_> = atlanan.iter().filter(|s| s.reason.contains("Veritabanı")).collect();
        let engel: Vec<_> = atlanan.iter().filter(|s| !s.reason.contains("kopyalanıyor") && !s.reason.contains("Veritabanı")).collect();
        kl.set_bulut(engel.iter().any(|s| s.reason.contains("OneDrive")));
        esitle(&self.m.atlananlar, engel.iter().map(|x| AtlananOge { yol: s(x.path.to_string_lossy().replace('\\', "/")), neden: s(&x.reason) }).collect());
        kl.set_yaziliyor(s(match yaziliyor.len() {
            0 => String::new(),
            1 => tv("{what} hâlâ kopyalanıyor; bitince kendiliğinden gönderilecek.", &[("what", &yaziliyor[0].path.to_string_lossy())]),
            n => tv("{what} hâlâ kopyalanıyor; bitince kendiliğinden gönderilecek.", &[("what", &tv("{n} büyük dosya", &[("n", &n.to_string())]))]),
        }));
        kl.set_veritabani(s(match vt.len() {
            0 => String::new(),
            1 => tv("{what} şu an bir program tarafından açık. Yarım hâli gönderilmiyor; program kapanınca son hâli gidecek.", &[("what", &vt[0].path.to_string_lossy())]),
            n => tv(
                "{what} şu an bir program tarafından açık. Yarım hâli gönderilmiyor; program kapanınca son hâli gidecek.",
                &[("what", &tv("{n} veritabanı", &[("n", &n.to_string())]))],
            ),
        }));

        // Kadran
        let digerleri = self.klasordeki_digerleri(Some(f.id));
        let cevrimici = digerleri.iter().filter(|m| m.online == Some(true)).count();
        let kalan = self.kalan(f.id);
        let ton_ = ton(st);
        let xfer = if matches!(st, Some(FolderState::Syncing)) { aktarim_orani(tr) } else { None };
        let ilerleme = xfer.or_else(|| {
            let (_, toplam) = self.bitisler.get(&f.id)?;
            Some(kalan? as f32 / (*toplam).max(1) as f32)
        });
        let oran = if ton_ == 1 {
            1.0
        } else {
            match ilerleme {
                Some(x) => x.clamp(0.0, 1.0),
                None if ton_ == 2 => 0.0,
                None => 1.0,
            }
        };
        kl.set_ton(ton_);
        kl.set_oran(oran);
        kl.set_donuyor(matches!(st, Some(FolderState::Syncing)));
        kl.set_halka_alt(s(match st {
            Some(FolderState::Waiting { remaining_secs }) => tv("{n} sn", &[("n", &kalan.unwrap_or(*remaining_secs).to_string())]),
            Some(FolderState::Synced { .. } | FolderState::Idle) => t("güncel"),
            Some(FolderState::Manual { pending }) => t(if *pending { "bekleyen var" } else { "elle" }),
            Some(FolderState::Paused { .. }) => t("duraklatıldı"),
            Some(FolderState::Conflict { .. }) => t("çakışma"),
            Some(FolderState::PeerOffline) => t("kimse yok"),
            Some(FolderState::Error { .. }) => t("hata"),
            Some(FolderState::DiskFull { .. }) => t("disk dolu"),
            _ => String::new(),
        }));
        kl.set_baslik(s(match st {
            Some(FolderState::Synced { .. }) => t("Her şey senkron"),
            Some(FolderState::Idle) => t("Hazır"),
            Some(FolderState::Waiting { .. }) => match kalan {
                Some(n) => tv("{n} sn sonra gönderilecek", &[("n", &n.to_string())]),
                None => t("Değişiklik bekleniyor"),
            },
            Some(FolderState::Syncing) => t(if tr.is_some_and(|t| t.to_send > 0 || t.received > 0) { "Dosyalar aktarılıyor" } else { "Değişiklikler aktarılıyor" }),
            Some(FolderState::Conflict { conflicts }) => tv("{n} çakışma seni bekliyor", &[("n", &conflicts.len().to_string())]),
            Some(FolderState::PeerConflict) => t("Bir üye çakışma çözüyor"),
            Some(FolderState::PeerOffline) => t(if digerleri.is_empty() { "Bu klasörde henüz başka üye yok" } else { "Ekipte çevrim içi kimse yok" }),
            Some(FolderState::Manual { pending }) => t(if *pending { "Gönderilmeyi bekleyen değişiklik var" } else { "Otomatik senkron kapalı" }),
            Some(FolderState::Paused { .. }) => t("Senkron duraklatıldı"),
            // Bilgisayarda olmaz (sadece telefonda mobil veride), yine de boş kalmasın.
            Some(FolderState::WaitingWifi { .. }) => t("Wi-Fi bekleniyor"),
            Some(FolderState::Pending { paths }) => tv("{n} dosya kilitli", &[("n", &paths.len().to_string())]),
            Some(FolderState::DiskFull { .. }) => t("Diskte yer kalmadı"),
            Some(FolderState::Error { .. }) => t("Senkron yapılamadı"),
            None => t("Durum alınıyor"),
        }));
        kl.set_ayrinti(s(match st {
            Some(FolderState::Syncing) => match tr {
                None => String::new(),
                Some(tr) => {
                    let mut parca = vec![];
                    if tr.to_send > 0 {
                        parca.push(tv("Gönderilen {sent} / {total}", &[("sent", &boyut(tr.sent)), ("total", &boyut(tr.to_send))]));
                    }
                    let al = tr.to_receive;
                    if al > 0 {
                        parca.push(tv("Alınan {got} / {total}", &[("got", &boyut(tr.received.min(al))), ("total", &boyut(al))]));
                    } else if tr.received > 0 {
                        parca.push(tv("Alınan {n}", &[("n", &boyut(tr.received))]));
                    }
                    parca.join(", ")
                }
            },
            Some(FolderState::Synced { at }) => tv("Son senkron {ago}.", &[("ago", &once(*at))]),
            Some(FolderState::Waiting { .. }) => t("Kaydetmeye devam ettikçe sayaç baştan başlar."),
            Some(FolderState::PeerOffline) => t(if digerleri.is_empty() {
                "Ekipten biri bu klasöre katılınca senkron başlar."
            } else {
                "Değişikliklerin burada saklanıyor, biri çevrim içi olunca kendiliğinden gidecek."
            }),
            Some(FolderState::PeerConflict) => t("O çözünce senkron kendiliğinden devam edecek."),
            Some(FolderState::Conflict { .. }) => t("Aynı satırlar değiştirildi. Hangisinin kalacağını sen seç."),
            Some(FolderState::Manual { .. }) => t("Hiçbir şey kendiliğinden gidip gelmez. Hazır olduğunda Senkronla'ya bas."),
            Some(FolderState::Paused { until, pending }) => {
                let ilk = match until {
                    None => t("Sen sürdürene kadar"),
                    Some(u) => tv("Bitiş: {time}", &[("time", &duraklat_saati(*u))]),
                };
                let ikinci = t(if *pending {
                    "Değişikliklerin burada sürüm olarak saklanıyor, süre dolunca gidecek."
                } else {
                    "Değişiklikler burada sürüm olarak saklanır, süre dolunca gider."
                });
                format!("{ilk}. {ikinci}")
            }
            Some(FolderState::Pending { paths }) => {
                let yollar = paths.iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect::<Vec<_>>().join(", ");
                tv("Bir program bu dosyaları açık tutuyor: {paths}", &[("paths", &yollar)])
            }
            // 64 MB çekirdekteki güvenlik payı, web tarafıyla aynı hesap.
            Some(FolderState::DiskFull { need, free }) => {
                if *need > 0 {
                    tv(
                        "Gelen değişiklikler için {need} gerekiyor, diskte {free} boş. Hiçbir dosyaya dokunulmadı; biraz yer açınca kendiliğinden devam eder.",
                        &[("need", &boyut(need + 64 * 1024 * 1024)), ("free", &boyut(*free))],
                    )
                } else {
                    t("Hiçbir dosya yarım kalmadı. Biraz yer açınca senkron kendiliğinden devam eder.")
                }
            }
            Some(FolderState::Error { message }) => message.clone(),
            _ => String::new(),
        }));
        kl.set_aktarim(xfer.unwrap_or(-1.0));
        kl.set_duraklatildi(matches!(st, Some(FolderState::Paused { .. })));

        // Akranlar
        esitle(
            &self.m.akranlar,
            digerleri.iter().take(4).map(|m| AkranOge { bas: s(bas_harfler(&m.name)), renk: renk(&m.id), soluk: m.online != Some(true) }).collect(),
        );
        kl.set_akran_baslik(s(match digerleri.len() {
            0 => t("Sadece sen"),
            1 => digerleri[0].name.clone(),
            n => tv("{n} üye", &[("n", &(n + 1).to_string())]),
        }));
        kl.set_akran_alt(s(match digerleri.len() {
            0 => t("Henüz kimse yok"),
            1 => t(if digerleri[0].online == Some(true) { "Çevrim içi" } else { "Çevrim dışı" }),
            _ => tv("{n} çevrim içi", &[("n", &(cevrimici + 1).to_string())]),
        }));
        kl.set_akran_soluk(!matches!(st, Some(FolderState::Syncing)) && cevrimici == 0);

        // Son değişiklikler
        let son: Vec<DegisiklikOge> = self
            .son
            .iter()
            .flat_map(|c| c.changed.iter().map(move |ch| (c, ch)))
            .take(7)
            .map(|(c, ch)| {
                let yol = ch.path.to_string_lossy().replace('\\', "/");
                let uzanti: String = bicim::son_parca(&yol).rsplit('.').next().unwrap_or("").chars().take(4).collect::<String>().to_lowercase();
                let uzanti = if bicim::son_parca(&yol).contains('.') { uzanti } else { String::new() };
                let (tur, kalip) = match ch.kind {
                    ChangeKind::Added => (0, "{who} ekledi"),
                    ChangeKind::Modified => (1, "{who} değiştirdi"),
                    ChangeKind::Deleted => (2, "{who} sildi"),
                    ChangeKind::Renamed { .. } => (3, "{who} taşıdı"),
                };
                DegisiklikOge {
                    uzanti: s(uzanti),
                    alt: s(format!("{}, {}", tv(kalip, &[("who", &c.author)]), once(c.time))),
                    artan: s(ch.additions.filter(|n| *n > 0).map(|n| format!("+{n}")).unwrap_or_default()),
                    azalan: s(ch.deletions.filter(|n| *n > 0).map(|n| format!("−{n}")).unwrap_or_default()),
                    tur,
                    yol: s(yol),
                }
            })
            .collect();
        esitle(&self.m.son, son);

        // Klasör bilgileri
        kl.set_bilgi_senkron(s(t(if f.otomatik { "Otomatik" } else { "Elle" })));
        match &self.boyut {
            Some(b) => {
                kl.set_bilgi_boyut(s(boyut(b.files_bytes)));
                kl.set_bilgi_sayi(s(bicim::sayi(b.files)));
                kl.set_bilgi_gecmis(s(boyut(b.history_bytes)));
                let toplam = b.files_bytes + b.history_bytes;
                kl.set_dosya_orani(if toplam > 0 { (b.files_bytes as f64 / toplam as f64) as f32 } else { -1.0 });
                kl.set_toplam(s(boyut(toplam)));
            }
            None => {
                for set in [Klasor::set_bilgi_boyut, Klasor::set_bilgi_sayi, Klasor::set_bilgi_gecmis] {
                    set(&kl, s("…"));
                }
                kl.set_dosya_orani(-1.0);
                kl.set_toplam(s(""));
            }
        }
        kl.set_bilgi_uye(s((digerleri.len() + 1).to_string()));

        // Kilitler
        let yonetici = self.ekip.as_ref().is_some_and(|e| e.can_manage);
        let kilitler = self
            .ekip
            .iter()
            .flat_map(|e| e.locks.iter())
            .filter(|l| l.folder == f.id)
            .map(|l| {
                let kim = if l.mine { t("Sen kilitledin") } else { tv("{name} kilitledi", &[("name", &l.owner_name)]) };
                KilitOge { yol: s(&l.path), alt: s(format!("{kim}, {}", once(l.at / 1000))), benim: l.mine, zorla: !l.mine && yonetici }
            })
            .collect();
        esitle(&self.m.kilitler, kilitler);
    }
}
