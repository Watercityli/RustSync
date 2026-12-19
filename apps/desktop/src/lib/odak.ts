/**
 * Açılan pencereciğe (davet, sürüm geçmişi, bağlantı…) odağı verir. Yoksa odak sayfada kalıyor,
 * Escape pencereciğin kendi onkeydown'ına hiç ulaşmıyordu; Escape ile kapanmıyordu.
 * İçindeki bir kutu zaten odak aldıysa (autofocus) ona dokunmaz.
 */
export function odakla(node: HTMLElement) {
  queueMicrotask(() => {
    if (!node.contains(document.activeElement)) node.focus({ preventScroll: true });
  });
}
