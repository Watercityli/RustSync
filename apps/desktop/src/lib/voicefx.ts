// Klavye tıkırtısı ayıklayıcı. Tarayıcının gürültü bastırması fan ve uğultu gibi sabit sesleri iyi temizliyor
// ama tuş vuruşu çok kısa ve sert olduğu için çoğu zaman geçiyor ve ses eşiğini açıyordu.
// Burada 20 ms'lik parçayı 1 ms'lik dilimlere bölüp enerjinin nasıl dağıldığına bakıyoruz:
// konuşmada enerji parçaya yayılır, tuş vuruşunda birkaç milisaniyeye sıkışır.
// Ek paket yok, işlemci yükü ihmal edilebilir (parça başına ~1000 çarpma).

const SLICE = 48; // 1 ms @ 48 kHz

/** Bu parça tıkırtı gibi mi: enerji birkaç milisaniyede toplanmış ve geri kalan sessiz. */
export function isClick(pcm: Float32Array): boolean {
  const n = Math.floor(pcm.length / SLICE);
  if (n < 8) return false;
  const e = new Float64Array(n);
  let total = 0;
  let peak = 0;
  for (let i = 0; i < n; i++) {
    let s = 0;
    for (let j = i * SLICE; j < (i + 1) * SLICE; j++) s += pcm[j] * pcm[j];
    e[i] = s;
    total += s;
    if (s > peak) peak = s;
  }
  if (total <= 0) return false;
  // Enerjinin %80'i kaç dilimde? Tuş vuruşunda birkaç dilim yeter, konuşmada neredeyse hepsi gerekir.
  const sorted = Array.from(e).sort((a, b) => b - a);
  let acc = 0;
  let k = 0;
  while (k < n && acc < total * 0.8) acc += sorted[k++];
  // Ortanca dilim tepeye göre çok sessiz mi (≈ 20 dB fark).
  const median = sorted[Math.floor(n / 2)];
  // Konuşma tam parçanın sonunda başlarsa da böyle görünebilir; zararı yok, eşik bir sonraki parçada
  // açılır ve baştaki iki parça (ön kayıt) zaten gönderilir, hece kaybolmaz.
  return k <= Math.max(3, Math.round(n * 0.25)) && median * 100 < peak;
}
